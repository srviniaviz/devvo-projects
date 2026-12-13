//! Troca de branch sem perder alterações, contra repositórios reais.

mod common;

use common::Repo;
use devvo::domain::git::{self, Area, CarryMode, Op};

fn read(r: &Repo, f: &str) -> String {
    std::fs::read_to_string(r.path.join(f)).unwrap()
}

/// main com a.txt; feature criada a partir dela com b.txt.
fn two_branches() -> Repo {
    let r = Repo::new();
    r.write("a.txt", "base\n");
    r.commit_all("inicial");
    r.git(&["switch", "-q", "-c", "feature"]);
    r.write("b.txt", "feature\n");
    r.commit_all("feature");
    r.git(&["switch", "-q", "main"]);
    r
}

fn switch(r: &Repo, target: &str, mode: CarryMode) -> Result<String, String> {
    Op::Switch { target: target.into(), track: false, mode }.run(&r.path)
}

#[test]
fn keep_saves_changes_and_restores_them_on_return() {
    let r = two_branches();
    r.write("a.txt", "editado em main\n");
    r.write("novo.txt", "arquivo novo\n");
    r.git(&["add", "novo.txt"]);
    r.write("solto.txt", "não rastreado\n");

    let msg = switch(&r, "feature", CarryMode::Keep).unwrap();
    assert!(msg.contains("agora em feature") && msg.contains("guardadas em main"), "{msg}");
    let st = git::status(&r.path).unwrap();
    assert_eq!(st.branch, "feature");
    assert!(st.files.is_empty(), "feature fica limpa: {:?}", st.files);
    assert_eq!(git::saved_changes(&r.path).unwrap().len(), 1);

    let msg = switch(&r, "main", CarryMode::Keep).unwrap();
    assert!(msg.contains("alterações de main restauradas"), "{msg}");
    assert_eq!(read(&r, "a.txt"), "editado em main\n");
    assert_eq!(read(&r, "solto.txt"), "não rastreado\n");
    let st = git::status(&r.path).unwrap();
    assert!(st.files.iter().any(|f| f.path == "novo.txt" && f.area == Area::Staged), "stage preservado");
    assert!(st.files.iter().any(|f| f.path == "solto.txt" && f.area == Area::Untracked));
    assert!(git::saved_changes(&r.path).unwrap().is_empty(), "stash consumida");
}

#[test]
fn each_branch_keeps_its_own_changes() {
    let r = two_branches();
    r.write("a.txt", "trabalho em main\n");
    switch(&r, "feature", CarryMode::Keep).unwrap();
    r.write("b.txt", "trabalho em feature\n");
    switch(&r, "main", CarryMode::Keep).unwrap();
    assert_eq!(read(&r, "a.txt"), "trabalho em main\n");
    switch(&r, "feature", CarryMode::Keep).unwrap();
    assert_eq!(read(&r, "b.txt"), "trabalho em feature\n");
    assert_eq!(read(&r, "a.txt"), "base\n");
}

#[test]
fn bring_carries_changes_along() {
    let r = two_branches();
    r.write("a.txt", "levar junto\n");
    let msg = switch(&r, "feature", CarryMode::Bring).unwrap();
    assert!(msg.contains("trazidas junto"), "{msg}");
    assert_eq!(git::status(&r.path).unwrap().branch, "feature");
    assert_eq!(read(&r, "a.txt"), "levar junto\n");
    assert!(git::saved_changes(&r.path).unwrap().is_empty());
}

#[test]
fn bring_refuses_on_conflict_and_loses_nothing() {
    let r = two_branches();
    r.git(&["switch", "-q", "feature"]);
    r.write("a.txt", "versão da feature\n");
    r.commit_all("muda a na feature");
    r.git(&["switch", "-q", "main"]);
    r.write("a.txt", "não commitado\n");

    let e = switch(&r, "feature", CarryMode::Bring).unwrap_err();
    assert!(e.contains("conflitam com feature"), "{e}");
    assert_eq!(git::status(&r.path).unwrap().branch, "main");
    assert_eq!(read(&r, "a.txt"), "não commitado\n");

    // e com "guardar" a mesma troca funciona
    switch(&r, "feature", CarryMode::Keep).unwrap();
    assert_eq!(read(&r, "a.txt"), "versão da feature\n");
    switch(&r, "main", CarryMode::Keep).unwrap();
    assert_eq!(read(&r, "a.txt"), "não commitado\n");
}

#[test]
fn failed_switch_puts_changes_back() {
    let r = two_branches();
    r.write("a.txt", "importante\n");
    r.write("novo.txt", "x\n");
    assert!(switch(&r, "nao-existe", CarryMode::Keep).is_err());
    assert_eq!(git::status(&r.path).unwrap().branch, "main");
    assert_eq!(read(&r, "a.txt"), "importante\n");
    assert_eq!(read(&r, "novo.txt"), "x\n");
    assert!(git::saved_changes(&r.path).unwrap().is_empty());
}

#[test]
fn user_stashes_are_left_alone() {
    let r = two_branches();
    r.write("a.txt", "stash manual\n");
    r.git(&["stash", "push", "-m", "minha stash"]);
    r.write("a.txt", "automática\n");
    switch(&r, "feature", CarryMode::Keep).unwrap();
    switch(&r, "main", CarryMode::Keep).unwrap();
    assert_eq!(read(&r, "a.txt"), "automática\n");
    assert!(r.git(&["stash", "list"]).contains("minha stash"));
}

#[test]
fn restore_and_drop_saved_changes() {
    let r = two_branches();
    r.write("a.txt", "guardado\n");
    switch(&r, "feature", CarryMode::Keep).unwrap();
    // volta trazendo alterações novas: as guardadas de main não são aplicadas por cima
    r.write("extra.txt", "outra coisa\n");
    let msg = switch(&r, "main", CarryMode::Bring).unwrap();
    assert!(msg.contains("restaure pela aba Branches"), "{msg}");
    assert_eq!(read(&r, "a.txt"), "base\n");

    std::fs::remove_file(r.path.join("extra.txt")).unwrap();
    Op::RestoreSaved("main".into()).run(&r.path).unwrap();
    assert_eq!(read(&r, "a.txt"), "guardado\n");

    r.git(&["checkout", "--", "."]);
    switch(&r, "feature", CarryMode::Keep).unwrap();
    assert!(git::saved_changes(&r.path).unwrap().is_empty(), "árvore limpa não cria stash");
    r.write("b.txt", "descartável\n");
    switch(&r, "main", CarryMode::Keep).unwrap();
    Op::DropSaved("feature".into()).run(&r.path).unwrap();
    assert!(git::saved_changes(&r.path).unwrap().is_empty());
}

#[test]
fn branch_list_reports_saved_changes() {
    let r = two_branches();
    r.write("a.txt", "x\n");
    switch(&r, "feature", CarryMode::Keep).unwrap();
    let list = git::branch_list(&r.path).unwrap();
    assert!(list.saved_for("main").is_some());
    assert!(list.saved_for("feature").is_none());
}
