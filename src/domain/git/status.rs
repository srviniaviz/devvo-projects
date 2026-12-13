use std::path::{Path, PathBuf};

use super::git;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Area {
    Conflict,
    Staged,
    Unstaged,
    Untracked,
}

#[derive(Clone, Debug)]
pub struct FileChange {
    pub path: String,
    pub orig: Option<String>,
    /// Letra do status (M, A, D, R, C, T, ?, ou o par XY nos conflitos).
    pub code: String,
    pub area: Area,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub branch: String,
    pub detached: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<FileChange>,
    pub op: Option<&'static str>,
    /// Já existe pelo menos um commit (falso num repositório recém-criado).
    pub has_commits: bool,
    /// Quantas alterações guardadas pelo devvo (ao trocar de branch) existem.
    pub saved: usize,
}

impl Status {
    pub fn count(&self, a: Area) -> usize {
        self.files.iter().filter(|f| f.area == a).count()
    }
    pub fn changed(&self) -> usize {
        // arquivos distintos com alguma alteração
        let mut v: Vec<&str> = self.files.iter().map(|f| f.path.as_str()).collect();
        v.sort_unstable();
        v.dedup();
        v.len()
    }
}

pub fn status(dir: &Path) -> Result<Status, String> {
    let raw = git(dir, &["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"])?;
    let mut st = parse_status(&raw);
    st.op = repo_operation(dir);
    st.saved = super::switch::saved_changes(dir).map(|v| v.len()).unwrap_or(0);
    Ok(st)
}

pub fn parse_status(raw: &str) -> Status {
    let mut st = Status::default();
    let mut it = raw.split('\0').filter(|s| !s.is_empty());
    while let Some(line) = it.next() {
        if let Some(h) = line.strip_prefix("# ") {
            if let Some(oid) = h.strip_prefix("branch.oid ") {
                st.has_commits = oid != "(initial)";
            } else if let Some(b) = h.strip_prefix("branch.head ") {
                st.detached = b == "(detached)";
                st.branch = b.to_string();
            } else if let Some(u) = h.strip_prefix("branch.upstream ") {
                st.upstream = Some(u.to_string());
            } else if let Some(ab) = h.strip_prefix("branch.ab ") {
                for p in ab.split(' ') {
                    if let Some(n) = p.strip_prefix('+') {
                        st.ahead = n.parse().unwrap_or(0);
                    } else if let Some(n) = p.strip_prefix('-') {
                        st.behind = n.parse().unwrap_or(0);
                    }
                }
            }
            continue;
        }
        let kind = line.as_bytes()[0];
        match kind {
            b'1' | b'2' => {
                let n = if kind == b'1' { 9 } else { 10 };
                let parts: Vec<&str> = line.splitn(n, ' ').collect();
                if parts.len() < n {
                    continue;
                }
                let xy: Vec<char> = parts[1].chars().collect();
                let path = parts[n - 1].to_string();
                let orig = if kind == b'2' { it.next().map(|s| s.to_string()) } else { None };
                if xy[0] != '.' {
                    st.files.push(FileChange {
                        path: path.clone(),
                        orig: orig.clone(),
                        code: xy[0].to_string(),
                        area: Area::Staged,
                    });
                }
                if xy[1] != '.' {
                    st.files.push(FileChange { path, orig, code: xy[1].to_string(), area: Area::Unstaged });
                }
            }
            b'u' => {
                let parts: Vec<&str> = line.splitn(11, ' ').collect();
                if parts.len() == 11 {
                    st.files.push(FileChange {
                        path: parts[10].to_string(),
                        orig: None,
                        code: parts[1].to_string(),
                        area: Area::Conflict,
                    });
                }
            }
            b'?' => st.files.push(FileChange {
                path: line[2..].to_string(),
                orig: None,
                code: "?".into(),
                area: Area::Untracked,
            }),
            _ => {}
        }
    }
    st
}

fn git_dir(dir: &Path) -> Option<PathBuf> {
    let dot = dir.join(".git");
    if dot.is_dir() {
        return Some(dot);
    }
    let s = std::fs::read_to_string(&dot).ok()?;
    let p = PathBuf::from(s.trim().strip_prefix("gitdir:")?.trim());
    Some(if p.is_absolute() { p } else { dir.join(p) })
}

fn repo_operation(dir: &Path) -> Option<&'static str> {
    let g = git_dir(dir)?;
    if g.join("rebase-merge").exists() || g.join("rebase-apply").exists() {
        Some("REBASE")
    } else if g.join("MERGE_HEAD").exists() {
        Some("MERGE")
    } else if g.join("CHERRY_PICK_HEAD").exists() {
        Some("CHERRY-PICK")
    } else if g.join("REVERT_HEAD").exists() {
        Some("REVERT")
    } else {
        None
    }
}

pub fn is_repo(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// Descrição curta de um par XY de conflito.
pub fn conflict_label(xy: &str) -> &'static str {
    match xy {
        "UU" => "ambos modificaram",
        "AA" => "ambos adicionaram",
        "DD" => "ambos removeram",
        "AU" => "adicionado por nós",
        "UA" => "adicionado por eles",
        "DU" => "removido por nós",
        "UD" => "removido por eles",
        _ => "conflito",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branch_header_and_tracking() {
        let raw = "# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -3\0";
        let st = parse_status(raw);
        assert_eq!(st.branch, "main");
        assert_eq!(st.upstream.as_deref(), Some("origin/main"));
        assert_eq!((st.ahead, st.behind), (2, 3));
        assert!(!st.detached);
        assert!(st.files.is_empty());
    }

    #[test]
    fn detached_head() {
        let st = parse_status("# branch.head (detached)\0");
        assert!(st.detached);
        assert!(st.upstream.is_none());
    }

    #[test]
    fn file_in_both_index_and_worktree_appears_twice() {
        let raw = "1 MM N... 100644 100644 100644 aaa bbb src/main.rs\0";
        let st = parse_status(raw);
        assert_eq!(st.count(Area::Staged), 1);
        assert_eq!(st.count(Area::Unstaged), 1);
        assert_eq!(st.changed(), 1, "o mesmo arquivo conta uma vez");
        assert_eq!(st.files[0].path, "src/main.rs");
    }

    #[test]
    fn paths_with_spaces_are_kept_whole() {
        let raw = "1 .M N... 100644 100644 100644 aaa bbb docs/meu arquivo.md\0? pasta nova/x y.txt\0";
        let st = parse_status(raw);
        assert_eq!(st.files[0].path, "docs/meu arquivo.md");
        assert_eq!(st.files[1].path, "pasta nova/x y.txt");
        assert_eq!(st.files[1].area, Area::Untracked);
    }

    #[test]
    fn rename_consumes_original_path_token() {
        let raw = "2 R. N... 100644 100644 100644 aaa bbb R100 novo.rs\0velho.rs\0? solto.txt\0";
        let st = parse_status(raw);
        assert_eq!(st.files.len(), 2);
        assert_eq!(st.files[0].code, "R");
        assert_eq!(st.files[0].orig.as_deref(), Some("velho.rs"));
        assert_eq!(st.files[1].path, "solto.txt");
    }

    #[test]
    fn unmerged_entries_are_conflicts() {
        let raw =
            "u UU N... 100644 100644 100644 100644 a b c app.txt\0u AA N... 0 100644 100644 100644 a b c novo.txt\0";
        let st = parse_status(raw);
        assert_eq!(st.count(Area::Conflict), 2);
        assert_eq!(conflict_label(&st.files[0].code), "ambos modificaram");
        assert_eq!(conflict_label(&st.files[1].code), "ambos adicionaram");
    }

    #[test]
    fn ignores_garbage_lines() {
        let st = parse_status("1 curto\0! ignorado.log\0");
        assert!(st.files.is_empty());
    }
}
