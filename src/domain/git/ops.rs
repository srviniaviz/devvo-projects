//! Operações de escrita no repositório. Cada variante vira um ou mais comandos git.

use std::path::Path;

use super::git;
use super::switch::{self, CarryMode};
use crate::platform::process;

#[derive(Clone, Debug)]
pub enum Op {
    Stage(String),
    Unstage(String),
    StageAll,
    UnstageAll,
    Commit(String),
    /// Troca de branch guardando ou levando as alterações (ver `switch`).
    Switch {
        target: String,
        track: bool,
        mode: CarryMode,
    },
    RestoreSaved(String),
    DropSaved(String),
    NewBranch(String),
    DeleteBranch(String),
    Fetch,
    Pull,
    Push {
        set_upstream: bool,
    },
    Ours(String),
    Theirs(String),
    Resolve(String),
    Abort(&'static str),
    Continue(&'static str),
}

impl Op {
    pub fn label(&self) -> String {
        match self {
            Op::Stage(p) => format!("preparando {p}"),
            Op::Unstage(p) => format!("removendo {p} do stage"),
            Op::StageAll => "preparando tudo".into(),
            Op::UnstageAll => "limpando o stage".into(),
            Op::Commit(_) => "criando commit".into(),
            Op::Switch { target, track, .. } => {
                format!("trocando para {}", if *track { switch::local_name(target) } else { target })
            }
            Op::RestoreSaved(b) => format!("restaurando alterações de {b}"),
            Op::DropSaved(b) => format!("descartando alterações guardadas de {b}"),
            Op::NewBranch(b) => format!("criando branch {b}"),
            Op::DeleteBranch(b) => format!("excluindo {b}"),
            Op::Fetch => "buscando remotos".into(),
            Op::Pull => "pull".into(),
            Op::Push { .. } => "push".into(),
            Op::Ours(p) => format!("mantendo nossa versão de {p}"),
            Op::Theirs(p) => format!("mantendo a versão deles de {p}"),
            Op::Resolve(p) => format!("marcando {p} como resolvido"),
            Op::Abort(k) => format!("abortando {}", k.to_lowercase()),
            Op::Continue(k) => format!("continuando {}", k.to_lowercase()),
        }
    }

    pub fn run(&self, dir: &Path) -> Result<String, String> {
        let g = |a: &[&str]| git(dir, a);
        match self {
            Op::Stage(p) => g(&["add", "--", p]),
            Op::Unstage(p) => g(&["restore", "--staged", "--", p]).or_else(|_| g(&["rm", "--cached", "-q", "--", p])),
            Op::StageAll => g(&["add", "-A"]),
            Op::UnstageAll => g(&["reset", "-q"]),
            Op::Commit(m) => g(&["commit", "-m", m]),
            Op::Switch { target, track, mode } => switch::switch_branch(dir, target, *track, *mode),
            Op::RestoreSaved(b) => switch::restore_saved(dir, b),
            Op::DropSaved(b) => switch::drop_saved(dir, b),
            Op::NewBranch(b) => g(&["switch", "-c", b]),
            Op::DeleteBranch(b) => g(&["branch", "-d", b]),
            Op::Fetch => g(&["fetch", "--all", "--prune"]),
            Op::Pull => g(&["pull", "--ff-only"]),
            Op::Push { set_upstream: true } => g(&["push", "-u", "origin", "HEAD"]),
            Op::Push { set_upstream: false } => g(&["push"]),
            Op::Ours(p) => g(&["checkout", "--ours", "--", p]).and_then(|_| g(&["add", "--", p])),
            Op::Theirs(p) => g(&["checkout", "--theirs", "--", p]).and_then(|_| g(&["add", "--", p])),
            Op::Resolve(p) => g(&["add", "--", p]),
            Op::Abort(k) => g(&[op_cmd(k), "--abort"]),
            Op::Continue(k) => {
                let mut c = std::process::Command::new("git");
                c.args([op_cmd(k), "--continue"]).current_dir(dir).env("GIT_EDITOR", "true");
                process::no_window(&mut c);
                let o = c.output().map_err(|e| e.to_string())?;
                if o.status.success() {
                    Ok(String::new())
                } else {
                    Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
                }
            }
        }
    }

    pub fn touches_refs(&self) -> bool {
        !matches!(self, Op::Stage(_) | Op::Unstage(_) | Op::StageAll | Op::UnstageAll | Op::Resolve(_))
    }
}

fn op_cmd(kind: &str) -> &'static str {
    match kind {
        "REBASE" => "rebase",
        "CHERRY-PICK" => "cherry-pick",
        "REVERT" => "revert",
        _ => "merge",
    }
}
