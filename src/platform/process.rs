//! Processos externos: Explorer, editor, programa padrão.

use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub fn no_window(c: &mut Command) {
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    #[cfg(not(windows))]
    let _ = c;
}

pub fn spawn(mut c: Command) -> Result<(), String> {
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn open_explorer(dir: &Path) -> Result<(), String> {
    let mut c = Command::new("explorer.exe");
    c.arg(dir);
    spawn(c)
}

pub fn reveal(file: &Path) -> Result<(), String> {
    let mut c = Command::new("explorer.exe");
    #[cfg(windows)]
    c.raw_arg(format!("/select,\"{}\"", file.display()));
    spawn(c)
}

/// Abre com o programa padrão do Windows.
pub fn open_default(file: &Path) -> Result<(), String> {
    let mut c = Command::new("cmd.exe");
    #[cfg(windows)]
    c.raw_arg(format!("/C start \"\" \"{}\"", file.display()));
    no_window(&mut c);
    spawn(c)
}

/// Abre no editor (`code` por padrão). O comando pode ser `code`, `cursor`, `zed`...
pub fn open_editor(editor: &str, path: &Path) -> Result<(), String> {
    let mut c = Command::new("cmd.exe");
    #[cfg(windows)]
    c.raw_arg(format!("/C {} \"{}\"", editor, path.display()));
    no_window(&mut c);
    spawn(c)
}

/// Procura um executável no PATH como o Windows faz (`.exe`, `.cmd`, `.bat`).
/// Shims do npm (`codex.cmd`, `gemini.cmd`) são encontrados assim.
pub fn resolve(name: &str) -> Option<std::path::PathBuf> {
    let has_ext = Path::new(name).extension().is_some();
    let exts: &[&str] = if has_ext { &[""] } else { &[".exe", ".cmd", ".bat", ".com"] };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .find_map(|dir| exts.iter().map(|e| dir.join(format!("{name}{e}"))).find(|p| p.is_file()))
}

/// Roda um programa sem janela, enviando `stdin` e devolvendo a saída padrão.
/// O Rust escapa os argumentos corretamente mesmo para `.cmd`/`.bat`.
pub fn run_capture(program: &Path, args: &[String], stdin: Option<&str>, cwd: &Path) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;

    let mut c = Command::new(program);
    c.args(args)
        .current_dir(cwd)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    no_window(&mut c);
    let mut child = c.spawn().map_err(|e| format!("não foi possível iniciar {}: {e}", program.display()))?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let text = text.to_owned();
        // escreve numa thread para não travar se o processo encher o stdout antes de ler tudo
        std::thread::spawn(move || {
            let _ = pipe.write_all(text.as_bytes());
        });
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let err = if err.is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_string() } else { err };
        Err(if err.is_empty() { format!("{} terminou com erro ({})", program.display(), out.status) } else { err })
    }
}

/// Abre um endereço no navegador padrão (sem passar pelo `cmd`, que quebra em `&`).
pub fn open_url(url: &str) -> Result<(), String> {
    let mut c = Command::new("rundll32.exe");
    c.args(["url.dll,FileProtocolHandler", url]);
    spawn(c)
}

/// Linha de comando para abrir `path` no editor já na linha/coluna, quando ele suporta.
pub fn editor_command(editor: &str, path: &Path, line: Option<usize>, col: Option<usize>) -> String {
    let p = path.display();
    let name = editor.trim().rsplit(['\\', '/']).next().unwrap_or(editor).trim_end_matches(".exe").to_lowercase();
    match (line, name.as_str()) {
        (Some(l), "code" | "code-insiders" | "cursor" | "windsurf" | "codium" | "antigravity") => {
            format!("{editor} -g \"{p}:{l}:{}\"", col.unwrap_or(1))
        }
        (Some(l), "zed" | "subl" | "sublime_text") => format!("{editor} \"{p}:{l}:{}\"", col.unwrap_or(1)),
        (Some(l), "notepad++") => format!("{editor} -n{l} \"{p}\""),
        (Some(l), "idea" | "idea64" | "rider" | "rider64" | "webstorm" | "pycharm") => {
            format!("{editor} --line {l} \"{p}\"")
        }
        _ => format!("{editor} \"{p}\""),
    }
}

/// Abre no editor configurado, na linha indicada se houver.
pub fn open_editor_at(editor: &str, path: &Path, line: Option<usize>, col: Option<usize>) -> Result<(), String> {
    let mut c = Command::new("cmd.exe");
    #[cfg(windows)]
    c.raw_arg(format!("/C {}", editor_command(editor, path, line, col)));
    no_window(&mut c);
    spawn(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_line_flags() {
        let p = Path::new(r"C:\p\a.rs");
        assert_eq!(editor_command("code", p, Some(3), Some(7)), r#"code -g "C:\p\a.rs:3:7""#);
        assert_eq!(editor_command("cursor", p, Some(3), None), r#"cursor -g "C:\p\a.rs:3:1""#);
        assert_eq!(editor_command("zed", p, Some(3), None), r#"zed "C:\p\a.rs:3:1""#);
        assert_eq!(editor_command("notepad", p, Some(3), None), r#"notepad "C:\p\a.rs""#);
        assert_eq!(editor_command("code", p, None, None), r#"code "C:\p\a.rs""#);
    }

    #[test]
    fn resolves_cmd_shims_and_exes() {
        assert!(resolve("cmd").is_some_and(|p| p.extension().unwrap() == "exe"));
        assert!(resolve("definitivamente-nao-existe-123").is_none());
    }

    #[test]
    fn captures_output_and_stdin() {
        let cmd = resolve("cmd").unwrap();
        let out =
            run_capture(&cmd, &["/C".into(), "more".into()], Some("linha via stdin\r\n"), Path::new(".")).unwrap();
        assert!(out.contains("linha via stdin"), "{out}");
        assert!(run_capture(&cmd, &["/C".into(), "exit 3".into()], None, Path::new(".")).is_err());
    }
}
