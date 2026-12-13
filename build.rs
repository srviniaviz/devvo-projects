//! Gera o ícone do executável (.ico) a partir do mesmo desenho usado na janela.

mod icon_art {
    include!("src/platform/icon_art.rs");
}

fn main() {
    println!("cargo:rerun-if-changed=src/platform/icon_art.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("devvo.ico");
    std::fs::write(&out, icon_art::ico_bytes(&icon_art::ICO_SIZES)).unwrap();

    let mut res = winresource::WindowsResource::new();
    res.set_icon(out.to_str().unwrap());
    res.set("ProductName", "devvo");
    res.set("FileDescription", "devvo — gerenciador de projetos");
    if let Err(e) = res.compile() {
        // sem o Windows SDK (rc.exe) o app compila igual, só sem ícone no .exe
        println!("cargo:warning=ícone não embutido no .exe: {e}");
    }
}
