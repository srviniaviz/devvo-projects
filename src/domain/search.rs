//! Busca de arquivos (por nome) e de texto dentro de um projeto.
//! Em repositórios usa o próprio git, que já respeita o `.gitignore`.

use std::path::Path;

use super::files;
use super::git::{self, git};

const MAX_FILES: usize = 60_000;
pub const MAX_MATCHES: usize = 2_000;

/// Caminhos relativos (com `/`) de todos os arquivos do projeto.
pub fn list_files(dir: &Path) -> Vec<String> {
    if git::is_repo(dir)
        && let Ok(out) = git(dir, &["ls-files", "--cached", "--others", "--exclude-standard", "-z"])
    {
        let mut v: Vec<String> = out.split('\0').filter(|s| !s.is_empty()).map(String::from).collect();
        v.sort();
        v.dedup();
        v.truncate(MAX_FILES);
        return v;
    }
    let mut out = vec![];
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for e in files::list_dir(dir) {
        if out.len() >= MAX_FILES {
            return;
        }
        if e.dir {
            if !e.is_heavy() && !e.name.starts_with('.') {
                walk(root, &e.path, out);
            }
        } else if let Ok(rel) = e.path.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// Busca texto literal (sem diferenciar maiúsculas) nos arquivos do projeto.
pub fn grep(dir: &Path, query: &str) -> Result<Vec<Match>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(vec![]);
    }
    if git::is_repo(dir) {
        let out = match git(dir, &["grep", "-n", "-I", "-i", "-F", "--untracked", "--no-color", "-z", "-e", q]) {
            Ok(o) => o,
            // git grep sai com 1 quando não encontra nada
            Err(e) if e.is_empty() || e.starts_with("git grep") => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        return Ok(parse_grep(&out));
    }
    let lower = q.to_lowercase();
    let mut v = vec![];
    for rel in list_files(dir) {
        let Ok(bytes) = std::fs::read(dir.join(&rel)) else { continue };
        if bytes.len() > 2 * 1024 * 1024 || files::looks_binary(&bytes) {
            continue;
        }
        for (i, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            if line.to_lowercase().contains(&lower) {
                v.push(Match { path: rel.clone(), line: i + 1, text: line.trim().to_string() });
                if v.len() >= MAX_MATCHES {
                    return Ok(v);
                }
            }
        }
    }
    Ok(v)
}

/// Saída de `git grep -n -z`: `caminho\0linha\0texto\n`.
pub fn parse_grep(out: &str) -> Vec<Match> {
    out.lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '\0');
            let (path, line, text) = (p.next()?, p.next()?, p.next()?);
            Some(Match { path: path.into(), line: line.parse().ok()?, text: text.trim().chars().take(300).collect() })
        })
        .take(MAX_MATCHES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_git_grep_z_output() {
        let out = "src/a.rs\x0012\x00    let x = 1;\nREADME.md\x003\x00# Título: com dois pontos\n";
        let m = parse_grep(out);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0], Match { path: "src/a.rs".into(), line: 12, text: "let x = 1;".into() });
        assert_eq!(m[1].text, "# Título: com dois pontos");
    }

    #[test]
    fn plain_folder_search_and_listing() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("src")).unwrap();
        std::fs::create_dir_all(t.path().join("node_modules/x")).unwrap();
        std::fs::write(t.path().join("src/main.rs"), "fn main() {\n    println!(\"Olá\");\n}\n").unwrap();
        std::fs::write(t.path().join("node_modules/x/i.js"), "olá").unwrap();
        assert_eq!(list_files(t.path()), ["src/main.rs"]);
        let m = grep(t.path(), "OLÁ").unwrap();
        assert_eq!(m, [Match { path: "src/main.rs".into(), line: 2, text: "println!(\"Olá\");".into() }]);
        assert!(grep(t.path(), "  ").unwrap().is_empty());
    }
}
