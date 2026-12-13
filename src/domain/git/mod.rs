//! Camada fina sobre o `git` de linha de comando.
//!
//! Usar o CLI (em vez de libgit2) garante o mesmo comportamento do terminal:
//! mesmas credenciais, hooks, config e mensagens de erro. Cada submódulo separa
//! a execução (I/O) do parsing (puro, testado com saídas reais do git).

mod branch;
mod diff;
mod log;
mod ops;
mod status;
mod switch;

use std::path::Path;
use std::process::Command;

use crate::platform::process;

pub use branch::{Branch, BranchList, branch_list, branches, parse_branches};
pub use diff::diff;
pub use log::{Commit, log, parse_log};
pub use ops::Op;
pub use status::{Area, FileChange, Status, conflict_label, is_repo, parse_status, status};
pub use switch::{CarryMode, Saved, local_name, saved_changes, saved_for};

/// Executa `git` em `dir` sem abrir janela de console e sem pedir credenciais no terminal.
pub fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("git");
    c.args(["-c", "core.quotepath=false", "-c", "color.ui=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0");
    process::no_window(&mut c);
    let out = c.output().map_err(|e| format!("não foi possível executar git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let mut e = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if e.is_empty() {
            e = String::from_utf8_lossy(&out.stdout).trim().to_string();
        }
        if e.is_empty() {
            e = format!("git {} falhou", args.join(" "));
        }
        Err(e)
    }
}
