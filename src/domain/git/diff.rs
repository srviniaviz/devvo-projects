use std::path::Path;

use super::{Area, FileChange, git};

/// Diff de um arquivo conforme sua área. Conflitos mostram o arquivo com os
/// marcadores; arquivos não rastreados aparecem inteiros como adição.
pub fn diff(dir: &Path, f: &FileChange) -> Result<String, String> {
    match f.area {
        Area::Staged => git(dir, &["diff", "--cached", "--", &f.path]),
        Area::Unstaged => git(dir, &["diff", "--", &f.path]),
        Area::Conflict => {
            // o arquivo de trabalho contém os marcadores <<<<<<< ======= >>>>>>>
            std::fs::read_to_string(dir.join(&f.path)).map_err(|e| e.to_string())
        }
        Area::Untracked => {
            let p = dir.join(&f.path);
            let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
            if bytes.len() > 512 * 1024 || bytes.contains(&0) {
                return Ok("arquivo binário ou muito grande".into());
            }
            let text = String::from_utf8_lossy(&bytes);
            Ok(text.lines().map(|l| format!("+{l}\n")).collect())
        }
    }
}
