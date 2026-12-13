//! Testes de integração da camada git contra repositórios reais.

mod common;

use common::Repo;
use devvo::domain::git::{self, Area, CarryMode, Op};

#[test]
fn clean_repo_after_first_commit() {
    let r = Repo::new();
    r.write("README.md", "# oi\n");
    r.commit_all("inicial");
    let st = git::status(&r.path).unwrap();
    assert_eq!(st.branch, "main");
    assert!(st.files.is_empty());
    assert!(st.upstream.is_none());
    assert!(st.op.is_none());
}

#[test]
fn classifies_staged_unstaged_and_untracked() {
    let r = Repo::new();
    r.write("a.txt", "1\n");
    r.write("b.txt", "1\n");
    r.commit_all("inicial");
    r.write("a.txt", "2\n");
    r.git(&["add", "a.txt"]);
    r.write("b.txt", "2\n");
    r.write("pasta com espaço/novo.txt", "x\n");

    let st = git::status(&r.path).unwrap();
    let find = |area| st.files.iter().filter(|f| f.area == area).map(|f| f.path.as_str()).collect::<Vec<_>>();
    assert_eq!(find(Area::Staged), ["a.txt"]);
    assert_eq!(find(Area::Unstaged), ["b.txt"]);
    assert_eq!(find(Area::Untracked), ["pasta com espaço/novo.txt"]);
}

#[test]
fn stage_unstage_and_commit_ops() {
    let r = Repo::new();
    r.write("a.txt", "1\n");
    r.commit_all("inicial");
    r.write("a.txt", "2\n");

    Op::Stage("a.txt".into()).run(&r.path).unwrap();
    assert_eq!(git::status(&r.path).unwrap().count(Area::Staged), 1);

    Op::Unstage("a.txt".into()).run(&r.path).unwrap();
    let st = git::status(&r.path).unwrap();
    assert_eq!((st.count(Area::Staged), st.count(Area::Unstaged)), (0, 1));

    Op::StageAll.run(&r.path).unwrap();
    Op::Commit("segundo".into()).run(&r.path).unwrap();
    assert!(git::status(&r.path).unwrap().files.is_empty());
    let log = git::log(&r.path).unwrap();
    assert_eq!(log.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["segundo", "inicial"]);
    assert!(log[0].refs.contains("HEAD -> main"));
}

#[test]
fn unstage_works_before_first_commit() {
    let r = Repo::new();
    r.write("a.txt", "1\n");
    Op::Stage("a.txt".into()).run(&r.path).unwrap();
    Op::Unstage("a.txt".into()).run(&r.path).unwrap();
    assert_eq!(git::status(&r.path).unwrap().count(Area::Untracked), 1);
}

#[test]
fn empty_repo_has_empty_log() {
    let r = Repo::new();
    assert!(git::log(&r.path).unwrap().is_empty());
}

#[test]
fn branches_create_switch_and_delete() {
    let r = Repo::new();
    r.write("a.txt", "1\n");
    r.commit_all("inicial");

    Op::NewBranch("feature/x".into()).run(&r.path).unwrap();
    assert_eq!(git::status(&r.path).unwrap().branch, "feature/x");

    let names: Vec<_> = git::branches(&r.path).unwrap().into_iter().map(|b| (b.name, b.current)).collect();
    assert!(names.contains(&("feature/x".into(), true)));
    assert!(names.contains(&("main".into(), false)));

    Op::Switch { target: "main".into(), track: false, mode: CarryMode::Keep }.run(&r.path).unwrap();
    Op::DeleteBranch("feature/x".into()).run(&r.path).unwrap();
    assert_eq!(git::branches(&r.path).unwrap().len(), 1);
}

#[test]
fn errors_come_back_as_git_messages() {
    let r = Repo::new();
    r.write("a.txt", "1\n");
    r.commit_all("inicial");
    let e = Op::Switch { target: "nao-existe".into(), track: false, mode: CarryMode::Keep }.run(&r.path).unwrap_err();
    assert!(!e.is_empty());
}

fn conflicted_repo() -> Repo {
    let r = Repo::new();
    r.write("app.txt", "valor = 1\n");
    r.commit_all("inicial");
    r.git(&["switch", "-q", "-c", "feature"]);
    r.write("app.txt", "valor = 2\n");
    r.commit_all("feature");
    r.git(&["switch", "-q", "main"]);
    r.write("app.txt", "valor = 3\n");
    r.commit_all("main");
    r.git(&["merge", "feature"]);
    r
}

#[test]
fn detects_merge_conflict_and_shows_markers() {
    let r = conflicted_repo();
    let st = git::status(&r.path).unwrap();
    assert_eq!(st.op, Some("MERGE"));
    assert_eq!(st.count(Area::Conflict), 1);
    let f = &st.files[0];
    assert_eq!(git::conflict_label(&f.code), "ambos modificaram");
    let content = git::diff(&r.path, f).unwrap();
    assert!(content.contains("<<<<<<<") && content.contains(">>>>>>>"));
}

#[test]
fn resolve_with_theirs_then_continue_merge() {
    let r = conflicted_repo();
    Op::Theirs("app.txt".into()).run(&r.path).unwrap();
    assert_eq!(std::fs::read_to_string(r.path.join("app.txt")).unwrap(), "valor = 2\n");
    let st = git::status(&r.path).unwrap();
    assert_eq!(st.count(Area::Conflict), 0);
    Op::Continue("MERGE").run(&r.path).unwrap();
    assert!(git::status(&r.path).unwrap().op.is_none());
}

#[test]
fn abort_merge_restores_state() {
    let r = conflicted_repo();
    Op::Abort("MERGE").run(&r.path).unwrap();
    let st = git::status(&r.path).unwrap();
    assert!(st.op.is_none());
    assert!(st.files.is_empty());
    assert_eq!(std::fs::read_to_string(r.path.join("app.txt")).unwrap(), "valor = 3\n");
}

#[test]
fn tracks_ahead_and_behind_against_upstream() {
    let remote = Repo::new();
    remote.write("a.txt", "1\n");
    remote.commit_all("inicial");

    let dir = tempfile::tempdir().unwrap();
    let clone = dir.path().join("clone");
    std::process::Command::new("git")
        .args(["clone", "-q", remote.path.to_str().unwrap(), clone.to_str().unwrap()])
        .status()
        .unwrap();
    for (k, v) in [("user.email", "t@t"), ("user.name", "t")] {
        std::process::Command::new("git").args(["config", k, v]).current_dir(&clone).status().unwrap();
    }

    remote.write("a.txt", "2\n");
    remote.commit_all("remoto");
    std::fs::write(clone.join("b.txt"), "local\n").unwrap();
    Op::StageAll.run(&clone).unwrap();
    Op::Commit("local".into()).run(&clone).unwrap();
    Op::Fetch.run(&clone).unwrap();

    let st = git::status(&clone).unwrap();
    assert_eq!(st.upstream.as_deref(), Some("origin/main"));
    assert_eq!((st.ahead, st.behind), (1, 1));
}

#[test]
fn untracked_diff_shows_whole_file_as_added() {
    let r = Repo::new();
    r.write("novo.rs", "fn main() {}\n");
    let st = git::status(&r.path).unwrap();
    assert_eq!(git::diff(&r.path, &st.files[0]).unwrap(), "+fn main() {}\n");
}
