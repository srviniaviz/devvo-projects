//! Shells disponíveis e como iniciá-los (dentro do app ou numa janela externa).

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use super::process::{CREATE_NEW_CONSOLE, spawn};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize, Default)]
pub enum Shell {
    #[default]
    WindowsTerminal,
    PowerShell,
    Cmd,
    GitBash,
}

impl Shell {
    pub const ALL: [Shell; 4] = [Shell::WindowsTerminal, Shell::PowerShell, Shell::Cmd, Shell::GitBash];
    pub fn label(self) -> &'static str {
        match self {
            Shell::WindowsTerminal => "Windows Terminal",
            Shell::PowerShell => "PowerShell",
            Shell::Cmd => "Prompt de comando",
            Shell::GitBash => "Git Bash",
        }
    }
}

/// Programa + argumentos para rodar o shell dentro do terminal embutido.
/// (Windows Terminal é um app, não um shell: dentro do devvo vira PowerShell.)
pub fn embedded_command(shell: Shell) -> (PathBuf, Vec<String>) {
    match shell {
        Shell::WindowsTerminal | Shell::PowerShell => (PathBuf::from(powershell_exe()), vec!["-NoLogo".into()]),
        Shell::Cmd => (PathBuf::from("cmd.exe"), vec![]),
        Shell::GitBash => match git_bash(r"bin\bash.exe") {
            Some(p) => (p, vec!["--login".into(), "-i".into()]),
            None => (PathBuf::from(powershell_exe()), vec!["-NoLogo".into()]),
        },
    }
}

fn git_bash(rel: &str) -> Option<PathBuf> {
    [r"C:\Program Files\Git", r"C:\Program Files (x86)\Git"]
        .iter()
        .map(|d| Path::new(d).join(rel))
        .find(|p| p.is_file())
}

pub fn powershell_exe() -> &'static str {
    // prefere o PowerShell 7 quando instalado
    if which("pwsh.exe") { "pwsh.exe" } else { "powershell.exe" }
}

fn which(exe: &str) -> bool {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(exe).is_file())).unwrap_or(false)
}

/// Abre um terminal no diretório. `command` opcional roda logo ao abrir (ex.: `claude`).
pub fn open_external(shell: Shell, dir: &Path, command: Option<&str>) -> Result<(), String> {
    let dir_s = dir.to_string_lossy().to_string();
    match shell {
        Shell::WindowsTerminal => {
            let mut c = Command::new("wt.exe");
            c.args(["-d", &dir_s]);
            if let Some(cmd) = command {
                c.args([powershell_exe(), "-NoExit", "-Command", cmd]);
            }
            match spawn(c) {
                Ok(()) => Ok(()),
                // sem Windows Terminal: cai para o PowerShell clássico
                Err(_) => open_external(Shell::PowerShell, dir, command),
            }
        }
        Shell::PowerShell => {
            let mut c = Command::new(powershell_exe());
            c.arg("-NoExit");
            if let Some(cmd) = command {
                c.args(["-Command", cmd]);
            }
            c.current_dir(dir);
            #[cfg(windows)]
            c.creation_flags(CREATE_NEW_CONSOLE);
            spawn(c)
        }
        Shell::Cmd => {
            let mut c = Command::new("cmd.exe");
            if let Some(cmd) = command {
                c.args(["/K", cmd]);
            }
            c.current_dir(dir);
            #[cfg(windows)]
            c.creation_flags(CREATE_NEW_CONSOLE);
            spawn(c)
        }
        Shell::GitBash => {
            let exe = git_bash("git-bash.exe").ok_or("Git Bash não encontrado")?;
            let mut c = Command::new(exe);
            c.arg(format!("--cd={dir_s}"));
            spawn(c)
        }
    }
}
