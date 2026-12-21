//! Testes contra ferramentas reais da máquina (Docker, Android SDK, CLIs de IA).
//! Ficam fora do `cargo test` normal: rode com `cargo test --test live -- --ignored --nocapture`.

use devvo::domain::{agents::Agent, android, docker};

#[test]
#[ignore]
fn docker_snapshot() {
    let s = docker::snapshot(true).unwrap();
    for p in &s.projects {
        println!(
            "{} {:?} rodando={} cpu={:.1}% mem={}",
            p.name,
            p.workdir,
            p.running(),
            p.cpu(),
            docker::human_bytes(p.mem())
        );
    }
    println!("soltos: {}", s.loose.len());
}

#[test]
#[ignore]
fn android_state() {
    let st = android::state().unwrap();
    for a in &st.avds {
        println!("{} {} {} {} {:?}", a.name, a.api(), a.device(), a.resolution(), a.serial);
    }
    for i in &st.images {
        println!("{}", i.label());
    }
    println!("perfis: {}", android::device_profiles().unwrap().len());
}

#[test]
#[ignore]
fn agents_installed() {
    for a in Agent::ALL {
        println!("{} {}", a.label(), a.installed());
    }
}

#[test]
#[ignore]
fn update_from_latest_release() {
    use devvo::platform::update;
    use std::sync::{Arc, atomic::AtomicU64};
    let r = update::latest().unwrap();
    println!("última: {} ({} bytes no instalador)", r.version, r.installer.as_ref().unwrap().size);
    let progress = Arc::new(AtomicU64::new(0));
    let path = update::download(&r, progress.clone()).unwrap();
    let size = std::fs::metadata(&path).unwrap().len();
    println!("baixado e conferido: {} ({size} bytes)", path.display());
    assert_eq!(size, r.installer.unwrap().size);
    // na mesma versão do app, check() não oferece atualização
    println!("check(): {:?}", update::check().unwrap().map(|r| r.version));
}

/// Manda um arquivo temporário para a Lixeira de verdade.
#[test]
#[ignore]
fn recycle_bin() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("devvo-lixeira-teste.txt");
    std::fs::write(&f, "pode apagar").unwrap();
    devvo::platform::trash::to_recycle_bin(&f).unwrap();
    assert!(!f.exists());
    assert!(devvo::platform::trash::to_recycle_bin(&f).is_err(), "o que não existe dá erro");
}

/// Usa o token do devvo ou do `gh` para ler PRs deste repositório e as notificações.
#[test]
#[ignore]
fn github_api() {
    use devvo::platform::github;
    let (token, source) = github::token().expect("sem token (gh auth login ou token salvo)");
    let login = github::viewer(&token).unwrap();
    let repo = github::repo_of(std::path::Path::new(".")).unwrap();
    let prs = github::pull_requests(&token, &repo).unwrap();
    assert_eq!(prs.viewer, login);
    let poll = github::notifications(&token, None).unwrap();
    let n = poll.list.as_ref().map_or(0, Vec::len);
    println!(
        "{login} via {source:?}: {} PRs abertas em {}, {n} notificações",
        prs.mine.len() + prs.to_review.len() + prs.others.len(),
        repo.full()
    );
    // com Last-Modified a segunda consulta pode voltar 304 (lista None); as duas formas valem
    if let Some(lm) = poll.last_modified.as_deref() {
        github::notifications(&token, Some(lm)).unwrap();
    }
}

/// Mostra uma notificação de teste na central do Windows.
#[test]
#[ignore]
fn windows_toast() {
    devvo::platform::toast::show(
        "devvo · teste",
        "Notificações do GitHub funcionando",
        "https://github.com/notifications",
    )
    .unwrap();
}
