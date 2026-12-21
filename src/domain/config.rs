use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::domain::agents::Agent;
use crate::platform::shell::Shell;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
    #[serde(default)]
    pub pinned: bool,
}

/// Um terminal embutido aberto, para reabrir na próxima vez.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedTerminal {
    pub cwd: PathBuf,
    pub shell: Shell,
    /// Comando que abriu a aba (ex.: `claude`); volta digitado, sem Enter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
}

/// Abas de terminal de um projeto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedTabs {
    pub project: PathBuf,
    pub tabs: Vec<SavedTerminal>,
    #[serde(default)]
    pub active: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub projects: Vec<Project>,
    pub selected: Option<PathBuf>,
    pub shell: Shell,
    pub editor: String,
    /// Comando extra disponível no botão de terminal (ex.: `claude`).
    pub quick_command: String,
    pub sidebar_width: f32,
    /// Agente usado para gerar mensagens de commit.
    pub agent: Agent,
    /// Procurar novas versões ao abrir e a cada 6 horas.
    pub auto_update: bool,
    /// Notificações do GitHub viram notificações do Windows.
    pub github_notify: bool,
    /// Terminais abertos ao fechar o app.
    pub terminals: Vec<SavedTabs>,
    /// Painel de terminal estava visível.
    pub terminal_open: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            projects: vec![],
            selected: None,
            shell: Shell::WindowsTerminal,
            editor: "code".into(),
            quick_command: "claude".into(),
            sidebar_width: 270.0,
            agent: Agent::Claude,
            auto_update: true,
            github_notify: true,
            terminals: vec![],
            terminal_open: false,
        }
    }
}

fn file() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("DEVVO_CONFIG") {
        return Some(PathBuf::from(p));
    }
    Some(dirs::config_dir()?.join("devvo").join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(f) = file() else { return };
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            // grava num temporário e renomeia, para nunca deixar o arquivo pela metade
            let tmp = f.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &f);
            }
        }
    }
}
