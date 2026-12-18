//! Sistema de arquivos para a árvore, a pré-visualização e o editor.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

const PREVIEW_LIMIT: u64 = 2 * 1024 * 1024;
/// Acima disso o arquivo só é pré-visualizado (o editor redesenha o texto todo).
pub const EDIT_LIMIT: u64 = 1024 * 1024;
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// Arquivo de texto aberto no editor. O texto fica sempre com `\n`; `crlf` e
/// `bom` guardam como ele estava no disco, para salvar do mesmo jeito.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextFile {
    pub text: String,
    pub crlf: bool,
    pub bom: bool,
    pub modified: Option<SystemTime>,
}

/// Lê para editar. Recusa binário, arquivo grande e texto que não é UTF-8
/// (salvar converteria a codificação sem você pedir).
pub fn read_text(path: &Path) -> Result<TextFile, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > EDIT_LIMIT {
        return Err(format!("arquivo grande demais para editar aqui ({:.1} MB)", meta.len() as f64 / 1_048_576.0));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut tf = decode(&bytes)?;
    tf.modified = meta.modified().ok();
    Ok(tf)
}

pub fn decode(bytes: &[u8]) -> Result<TextFile, String> {
    if looks_binary(bytes) {
        return Err("arquivo binário".into());
    }
    let bom = bytes.starts_with(BOM);
    let body = if bom { &bytes[BOM.len()..] } else { bytes };
    let raw = std::str::from_utf8(body).map_err(|_| "o arquivo não está em UTF-8".to_string())?;
    let crlf_count = raw.matches("\r\n").count();
    let lf_count = raw.matches('\n').count();
    // maioria decide: um arquivo CRLF com uma linha LF perdida continua CRLF
    let crlf = crlf_count > 0 && crlf_count * 2 >= lf_count;
    Ok(TextFile { text: raw.replace("\r\n", "\n"), crlf, bom, modified: None })
}

pub fn encode(text: &str, crlf: bool, bom: bool) -> Vec<u8> {
    let body = if crlf { text.replace("\r\n", "\n").replace('\n', "\r\n") } else { text.to_string() };
    let mut out = Vec::with_capacity(body.len() + 3);
    if bom {
        out.extend_from_slice(BOM);
    }
    out.extend_from_slice(body.as_bytes());
    out
}

/// Grava `text` com as quebras de linha e o BOM originais. Escreve num
/// temporário ao lado e troca, para nunca deixar o arquivo pela metade.
/// Devolve a nova data de modificação.
pub fn write_text(path: &Path, text: &str, crlf: bool, bom: bool) -> Result<Option<SystemTime>, String> {
    let bytes = encode(text, crlf, bom);
    let name = path.file_name().ok_or("caminho sem nome de arquivo")?.to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.devvo-tmp"));
    let swapped = std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, path).is_ok();
    if !swapped {
        // ex.: outro programa segura o arquivo e não deixa trocar
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(path, &bytes).map_err(|e| format!("não foi possível salvar: {e}"))?;
    }
    Ok(modified(path))
}

pub fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Nome aceito pelo Windows para arquivo/pasta (sem caminho).
pub fn valid_name(name: &str) -> Result<(), String> {
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
        "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let n = name.trim();
    if n.is_empty() {
        return Err("digite um nome".into());
    }
    if n == "." || n == ".." {
        return Err("nome inválido".into());
    }
    if let Some(c) = n.chars().find(|c| r#"<>:"/\|?*"#.contains(*c) || c.is_control()) {
        return Err(format!("o nome não pode ter `{c}`"));
    }
    if n.ends_with('.') {
        return Err("o nome não pode terminar com ponto".into());
    }
    let stem = n.split('.').next().unwrap_or(n).to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        return Err(format!("`{stem}` é um nome reservado do Windows"));
    }
    Ok(())
}

/// Cria um arquivo vazio ou uma pasta em `dir`. Nunca sobrescreve.
pub fn create(dir: &Path, name: &str, folder: bool) -> Result<PathBuf, String> {
    valid_name(name)?;
    let path = dir.join(name.trim());
    if path.exists() {
        return Err(format!("já existe `{}` aqui", name.trim()));
    }
    if folder {
        std::fs::create_dir(&path)
    } else {
        std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map(|_| ())
    }
    .map_err(|e| e.to_string())?;
    Ok(path)
}

/// Renomeia mantendo a pasta. Trocar só maiúsculas/minúsculas também vale.
pub fn rename(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    valid_name(new_name)?;
    let target = path.with_file_name(new_name.trim());
    let same = target.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
    if target.exists() && !same {
        return Err(format!("já existe `{}` aqui", new_name.trim()));
    }
    std::fs::rename(path, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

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
    fn keeps_line_endings_and_bom_on_round_trip() {
        let crlf = b"\xEF\xBB\xBFa\r\nb\r\n";
        let t = decode(crlf).unwrap();
        assert_eq!((t.text.as_str(), t.crlf, t.bom), ("a\nb\n", true, true));
        assert_eq!(encode(&t.text, t.crlf, t.bom), crlf);
        let lf = decode(b"a\nb").unwrap();
        assert!(!lf.crlf && !lf.bom);
        assert_eq!(encode("a\nb\nc", lf.crlf, lf.bom), b"a\nb\nc");
        // linha LF perdida num arquivo CRLF não muda o arquivo todo
        assert!(decode(b"a\r\nb\r\nc\nd\r\n").unwrap().crlf);
    }

    #[test]
    fn refuses_to_edit_binary_and_non_utf8() {
        assert!(decode(&[b'a', 0, b'b']).is_err());
        assert!(decode(&[b'a', 0xE9, b'b']).unwrap_err().contains("UTF-8"));
    }

    #[test]
    fn write_text_saves_as_found() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("x.txt");
        fs::write(&p, "um\r\ndois\r\n").unwrap();
        let f = read_text(&p).unwrap();
        assert!(f.modified.is_some());
        write_text(&p, &format!("{}tres\n", f.text), f.crlf, f.bom).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"um\r\ndois\r\ntres\r\n");
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1, "sem temporário sobrando");
    }

    #[test]
    fn names_follow_windows_rules() {
        assert!(valid_name("main.rs").is_ok());
        assert!(valid_name(".env.local").is_ok());
        for bad in ["", "  ", "a/b", "a:b", "x?", "con", "NUL.txt", "fim.", ".."] {
            assert!(valid_name(bad).is_err(), "{bad:?} deveria ser recusado");
        }
    }

    #[test]
    fn create_and_rename_never_overwrite() {
        let t = tempfile::tempdir().unwrap();
        let f = create(t.path(), "a.txt", false).unwrap();
        assert!(f.is_file());
        assert!(create(t.path(), "a.txt", false).is_err());
        assert!(create(t.path(), "pasta", true).unwrap().is_dir());
        assert!(rename(&f, "pasta").is_err(), "não troca por algo que já existe");
        let r = rename(&f, "b.txt").unwrap();
        assert!(r.is_file() && !f.exists());
        assert!(rename(&r, "B.txt").is_ok(), "só mudar maiúsculas é permitido");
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
