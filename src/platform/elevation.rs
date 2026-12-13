//! O devvo não deve rodar como administrador: os terminais embutidos herdam a
//! elevação e passam a se comportar diferente do Windows Terminal (ex.: o Node
//! deixa de achar módulos instalados pelo pnpm). Se abrir elevado — pelo
//! instalador "para todos os usuários" ou por "Executar como administrador" —,
//! ele se reabre pelo Explorer, que inicia programas como o usuário normal.

use std::path::Path;
use std::time::{Duration, SystemTime};

/// `DEVVO_ALLOW_ADMIN=1` mantém o app elevado de propósito.
const ALLOW: &str = "DEVVO_ALLOW_ADMIN";

#[cfg(windows)]
pub fn is_elevated() -> bool {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn IsUserAnAdmin() -> i32;
    }
    // SAFETY: função sem parâmetros que só consulta o token do processo.
    unsafe { IsUserAnAdmin() != 0 }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

/// Tentou reabrir há pouco? Evita ficar em laço se o próprio Explorer estiver
/// elevado (aí o app segue como está).
fn recently_tried(marker: &Path, now: SystemTime) -> bool {
    std::fs::metadata(marker)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| now.duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(15))
}

/// Reabre o app sem elevação. `true` = outro processo foi iniciado e este
/// deve sair.
pub fn relaunch_unelevated() -> bool {
    if !is_elevated() || std::env::var_os(ALLOW).is_some_and(|v| v == "1") {
        return false;
    }
    let marker = std::env::temp_dir().join("devvo-unelevate");
    if recently_tried(&marker, SystemTime::now()) {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let _ = std::fs::write(&marker, b"");
    std::process::Command::new(r"C:\Windows\explorer.exe").arg(exe).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_retries_after_a_while() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("m");
        let now = SystemTime::now();
        assert!(!recently_tried(&marker, now), "sem marcador: pode tentar");
        std::fs::write(&marker, b"").unwrap();
        assert!(recently_tried(&marker, SystemTime::now()));
        assert!(!recently_tried(&marker, SystemTime::now() + Duration::from_secs(60)));
    }
}
