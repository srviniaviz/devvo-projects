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
