//! Leitura do sistema de arquivos para a árvore e a pré-visualização.

use std::path::{Path, PathBuf};

const PREVIEW_LIMIT: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub dir: bool,
}

impl Entry {
    /// Pastas pesadas que ficam esmaecidas na árvore.
    pub fn is_heavy(&self) -> bool {
        self.dir && matches!(self.name.as_str(), "node_modules" | "target" | "dist" | "build" | ".next" | ".venv")
    }
}

/// Lista um diretório: pastas primeiro, depois arquivos, ordem alfabética sem
/// diferenciar maiúsculas. A pasta `.git` nunca aparece.
pub fn list_dir(dir: &Path) -> Vec<Entry> {
    let mut v: Vec<Entry> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    (name != ".git").then(|| Entry {
                        path: e.path(),
                        dir: e.file_type().map(|t| t.is_dir()).unwrap_or(false),
                        name,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

/// Linhas de texto do arquivo, ou o motivo de não pré-visualizar.
pub fn preview(path: &Path) -> Result<Vec<String>, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > PREVIEW_LIMIT {
        return Err(format!("arquivo grande demais para pré-visualizar ({:.1} MB)", meta.len() as f64 / 1_048_576.0));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if looks_binary(&bytes) {
        return Err("arquivo binário — duplo clique para abrir".into());
    }
    Ok(to_lines(&String::from_utf8_lossy(&bytes)))
}

pub fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8000).any(|b| *b == 0)
}

/// Quebra em linhas expandindo tabs (o painter não alinha `\t`).
pub fn to_lines(text: &str) -> Vec<String> {
    text.lines().map(|l| l.replace('\t', "    ")).collect()
}

/// Procura repositórios git em `root` até `depth` níveis, sem entrar em
/// repositórios encontrados nem em pastas ocultas/pesadas.
pub fn find_repos(root: &Path, depth: u8) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
        if dir.join(".git").exists() {
            out.push(dir.to_path_buf());
            return;
        }
        if depth == 0 {
            return;
        }
        for e in list_dir(dir) {
            if e.dir && !e.name.starts_with('.') && !e.is_heavy() {
                walk(&e.path, depth - 1, out);
            }
        }
    }
    let mut out = vec![];
    walk(root, depth, &mut out);
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn dirs_first_case_insensitive_and_hides_dot_git() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join(".git")).unwrap();
        fs::create_dir(t.path().join("src")).unwrap();
        fs::write(t.path().join("b.txt"), "").unwrap();
        fs::write(t.path().join("A.txt"), "").unwrap();
        let names: Vec<_> = list_dir(t.path()).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["src", "A.txt", "b.txt"]);
    }

    #[test]
    fn preview_rejects_binary_and_expands_tabs() {
        let t = tempfile::tempdir().unwrap();
        let bin = t.path().join("x.bin");
        fs::write(&bin, [1u8, 0, 2]).unwrap();
        assert!(preview(&bin).is_err());
        let txt = t.path().join("x.rs");
        fs::write(&txt, "a\n\tb\r\n").unwrap();
        assert_eq!(preview(&txt).unwrap(), ["a", "    b"]);
    }

    #[test]
    fn find_repos_stops_at_repo_and_respects_depth() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        for d in ["a/.git", "a/inner/.git", "grupo/b/.git", "x/y/z/.git", "node_modules/c/.git"] {
            fs::create_dir_all(r.join(d)).unwrap();
        }
        let found: Vec<_> = find_repos(r, 2).iter().map(|p| p.strip_prefix(r).unwrap().to_path_buf()).collect();
        assert_eq!(found, [PathBuf::from("a"), PathBuf::from("grupo").join("b")]);
    }
}
