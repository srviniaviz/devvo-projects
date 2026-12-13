//! Troca de branch sem perder alterações.
//!
//! Dois modos quando a árvore está suja:
//! - `Keep`: guarda as alterações (stash com tudo, inclusive arquivos novos)
//!   marcadas com o nome da branch de origem; ao voltar para ela, são
//!   restauradas automaticamente.
//! - `Bring`: leva as alterações junto (o `git switch` normal, que recusa se
//!   elas conflitarem com a outra branch — nada é perdido nesse caso).
//!
//! Se qualquer passo falha, o estado anterior é restaurado.

use std::path::Path;

use super::git;

/// Marca das stashes criadas pelo devvo. O resto da mensagem é a branch.
pub const AUTOSTASH_PREFIX: &str = "devvo:autostash:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarryMode {
    /// Guarda as alterações na branch atual.
    Keep,
    /// Leva as alterações para a branch de destino.
    Bring,
}

/// Alterações guardadas automaticamente para uma branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// Referência da stash no momento da leitura (`stash@{n}`).
    pub stash: String,
    pub branch: String,
    pub time: i64,
}

/// Lê `git stash list --format=%gd%x1f%gs%x1f%ct`, mantendo só as do devvo.
/// A lista vem da mais recente para a mais antiga.
pub fn parse_saved(raw: &str) -> Vec<Saved> {
    raw.lines()
        .filter_map(|l| {
            let mut p = l.split('\x1f');
            let (stash, subject, time) = (p.next()?, p.next()?, p.next()?);
            let branch = &subject[subject.find(AUTOSTASH_PREFIX)? + AUTOSTASH_PREFIX.len()..];
            Some(Saved { stash: stash.into(), branch: branch.trim().into(), time: time.trim().parse().unwrap_or(0) })
        })
        .collect()
}

pub fn saved_changes(dir: &Path) -> Result<Vec<Saved>, String> {
    git(dir, &["stash", "list", "--format=%gd%x1f%gs%x1f%ct"]).map(|r| parse_saved(&r))
}

/// A mais recente guardada para `branch`.
pub fn saved_for<'a>(list: &'a [Saved], branch: &str) -> Option<&'a Saved> {
    list.iter().find(|s| s.branch == branch)
}

/// Nome local de uma branch remota: `origin/feat/x` → `feat/x`.
pub fn local_name(remote_branch: &str) -> &str {
    remote_branch.split_once('/').map_or(remote_branch, |(_, rest)| rest)
}

pub fn current_branch(dir: &Path) -> Result<String, String> {
    git(dir, &["rev-parse", "--abbrev-ref", "HEAD"]).map(|s| s.trim().to_string())
}

pub fn is_dirty(dir: &Path) -> Result<bool, String> {
    git(dir, &["status", "--porcelain", "--untracked-files=all"]).map(|s| !s.trim().is_empty())
}

/// Troca para `target`. Com `track`, `target` é uma branch remota (`origin/x`)
/// e uma local com o mesmo nome é criada acompanhando-a.
/// Retorna um resumo do que aconteceu.
pub fn switch_branch(dir: &Path, target: &str, track: bool, mode: CarryMode) -> Result<String, String> {
    let g = |a: &[&str]| git(dir, a);
    let from = current_branch(dir)?;
    let dest = if track { local_name(target) } else { target };
    if dest == from {
        return Ok(format!("já está em {dest}"));
    }
    let dirty = is_dirty(dir)?;
    let mut notes = vec![];

    let stashed = dirty && mode == CarryMode::Keep;
    if stashed {
        let msg = format!("{AUTOSTASH_PREFIX}{from}");
        g(&["stash", "push", "--include-untracked", "-m", &msg])?;
        notes.push(format!("alterações guardadas em {from}"));
    }

    let switched = if track { g(&["switch", "--track", target]) } else { g(&["switch", target]) };
    if let Err(e) = switched {
        if stashed {
            // devolve tudo como estava antes de tentar
            restore(dir, "stash@{0}").map_err(|r| format!("{e}\n\nE falhou ao devolver as alterações: {r}"))?;
        }
        return Err(explain_switch_error(&e, dest));
    }
    notes.insert(0, format!("agora em {dest}"));
    if dirty && mode == CarryMode::Bring {
        notes.push("alterações trazidas junto".into());
    }

    // restaura o que tinha sido guardado na branch de destino
    let saved = saved_changes(dir)?;
    if let Some(s) = saved_for(&saved, dest) {
        if mode == CarryMode::Bring && dirty {
            notes.push(format!("{dest} tem alterações guardadas — restaure pela aba Branches"));
        } else {
            match restore(dir, &s.stash) {
                Ok(()) => notes.push(format!("alterações de {dest} restauradas")),
                Err(e) => {
                    return Err(format!(
                        "Trocou para {dest}, mas restaurar as alterações guardadas gerou conflito. \
                         Elas continuam guardadas (stash) — resolva os conflitos ou restaure depois.\n\n{e}"
                    ));
                }
            }
        }
    }
    Ok(notes.join(" · "))
}

/// Aplica uma stash (preservando o que estava no stage) e só então a remove.
pub fn restore(dir: &Path, stash: &str) -> Result<(), String> {
    git(dir, &["stash", "apply", "--index", stash])
        .or_else(|_| git(dir, &["stash", "apply", stash]))
        .and_then(|_| git(dir, &["stash", "drop", "-q", stash]).map(|_| ()))
}

/// Restaura as alterações guardadas de `branch` (que deve ser a atual).
pub fn restore_saved(dir: &Path, branch: &str) -> Result<String, String> {
    let saved = saved_changes(dir)?;
    let s = saved_for(&saved, branch).ok_or_else(|| format!("nada guardado para {branch}"))?;
    restore(dir, &s.stash).map(|_| format!("alterações de {branch} restauradas"))
}

/// Apaga definitivamente as alterações guardadas de `branch`.
pub fn drop_saved(dir: &Path, branch: &str) -> Result<String, String> {
    let saved = saved_changes(dir)?;
    let s = saved_for(&saved, branch).ok_or_else(|| format!("nada guardado para {branch}"))?;
    git(dir, &["stash", "drop", "-q", &s.stash]).map(|_| format!("alterações guardadas de {branch} descartadas"))
}

fn explain_switch_error(e: &str, dest: &str) -> String {
    if e.contains("would be overwritten") || e.contains("seriam sobrescritas") {
        format!(
            "Suas alterações conflitam com {dest}, então o git não trocou (nada foi perdido). \
             Use \"Guardar nesta branch\" para trocar mesmo assim.\n\n{e}"
        )
    } else {
        e.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_devvo_stashes_with_branch_names() {
        let raw = "stash@{0}\x1fOn main: wip manual\x1f1700000002\n\
                   stash@{1}\x1fOn feat/a: devvo:autostash:feat/a\x1f1700000001\n\
                   stash@{2}\x1fOn main: devvo:autostash:main\x1f1700000000\n";
        let s = parse_saved(raw);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], Saved { stash: "stash@{1}".into(), branch: "feat/a".into(), time: 1700000001 });
        assert_eq!(saved_for(&s, "main").unwrap().stash, "stash@{2}");
        assert!(saved_for(&s, "outra").is_none());
    }

    #[test]
    fn local_name_strips_remote() {
        assert_eq!(local_name("origin/feat/x"), "feat/x");
        assert_eq!(local_name("main"), "main");
    }

    #[test]
    fn explains_overwrite_error() {
        let e = explain_switch_error("error: Your local changes to the following files would be overwritten", "dev");
        assert!(e.starts_with("Suas alterações conflitam com dev"));
        assert_eq!(explain_switch_error("outro erro", "dev"), "outro erro");
    }
}
