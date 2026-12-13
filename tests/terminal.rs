//! Testes do terminal embutido com um shell de verdade (ConPTY).

use std::path::Path;
use std::time::{Duration, Instant};

use devvo::terminal::Session;

fn wait_for(s: &Session, needle: &str) -> bool {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if s.text().contains(needle) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn cmd(dir: &Path) -> Session {
    Session::spawn(1, dir, Path::new("cmd.exe"), &["/Q".into()], "cmd".into(), || {}).unwrap()
}

#[test]
fn runs_commands_and_renders_output() {
    let dir = tempfile::tempdir().unwrap();
    let s = cmd(dir.path());
    s.write(b"echo devvo-ok\r");
    assert!(wait_for(&s, "devvo-ok"), "tela:\n{}", s.text());
}

#[test]
fn starts_in_requested_directory() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("marcador-xyz.txt"), "").unwrap();
    let s = cmd(dir.path());
    s.write(b"dir /b\r");
    assert!(wait_for(&s, "marcador-xyz.txt"), "tela:\n{}", s.text());
}

#[test]
fn resize_changes_screen_size() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = cmd(dir.path());
    s.resize(30, 120);
    assert_eq!(s.size(), (30, 120));
    s.with_screen(|sc| {
        let (r, c) = sc.size();
        assert_eq!((r.get(), c.get()), (30, 120));
    });
}

#[test]
fn exit_is_detected() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = cmd(dir.path());
    s.write(b"exit\r");
    let deadline = Instant::now() + Duration::from_secs(15);
    while s.is_alive() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!s.is_alive());
}
