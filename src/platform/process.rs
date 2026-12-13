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
