//! Auto-atualização pelas GitHub Releases do repositório.
//!
//! Fluxo: consulta a última release → se a versão for maior que a atual, baixa
//! o instalador e o `SHA256SUMS.txt`, confere o hash e roda o instalador em
//! modo silencioso. O instalador (Inno Setup, por usuário, sem admin) fecha o
//! app, troca os arquivos e o abre de novo.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const REPO: &str = "srviniaviz/devvo-projects";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const USER_AGENT: &str = concat!("devvo-updater/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    /// "v1.2.3", "1.2.3", "1.2" → versão. Sufixos de pré-release são ignorados
    /// na comparação ("1.2.3-beta" conta como 1.2.3).
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches(['v', 'V']);
        let core = s.split(['-', '+']).next()?;
        let mut it = core.split('.').map(|p| p.parse::<u64>());
        let major = it.next()?.ok()?;
        let minor = it.next().unwrap_or(Ok(0)).ok()?;
        let patch = it.next().unwrap_or(Ok(0)).ok()?;
        Some(Self(major, minor, patch))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: String,
    pub page: String,
    pub installer: Option<Asset>,
    pub checksums: Option<Asset>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Lê o JSON de `GET /repos/{repo}/releases/latest`.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let r: GhRelease = serde_json::from_str(json).map_err(|e| format!("resposta inesperada do GitHub: {e}"))?;
    if r.draft || r.prerelease {
        return Err("a última release é rascunho ou pré-release".into());
    }
    let version = Version::parse(&r.tag_name).ok_or_else(|| format!("tag sem versão: {}", r.tag_name))?;
    let asset = |pred: &dyn Fn(&str) -> bool| {
        r.assets.iter().find(|a| pred(&a.name.to_lowercase())).map(|a| Asset {
            name: a.name.clone(),
            url: a.browser_download_url.clone(),
            size: a.size,
        })
    };
    Ok(Release {
        installer: asset(&|n| n.starts_with("devvo-setup") && n.ends_with(".exe")),
        checksums: asset(&|n| n.starts_with("sha256sums")),
        version,
        notes: r.body.unwrap_or_default().trim().to_string(),
        page: r.html_url,
    })
}

/// Hash esperado de `file` num arquivo no formato do `sha256sum`
/// (`<hash>  <nome>` ou `<hash> *<nome>`).
pub fn expected_hash(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, name) = l.trim().split_once(char::is_whitespace)?;
        let name = name.trim().trim_start_matches('*');
        (name.eq_ignore_ascii_case(file) && hash.len() == 64).then(|| hash.to_lowercase())
    })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(600)))
        .timeout_connect(Some(std::time::Duration::from_secs(15)))
        .build()
        .into()
}

fn get_text(url: &str) -> Result<String, String> {
    agent()
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => "nenhuma release publicada ainda".to_string(),
            ureq::Error::StatusCode(403) => "limite de consultas do GitHub atingido, tente mais tarde".to_string(),
            e => format!("sem conexão com o GitHub: {e}"),
        })?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}

/// A última release publicada (sem comparar versões).
pub fn latest() -> Result<Release, String> {
    parse_release(&get_text(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?)
}

/// Consulta o GitHub. `Ok(None)` quando já está na versão mais nova.
pub fn check() -> Result<Option<Release>, String> {
    let r = latest()?;
    let current = Version::parse(CURRENT).expect("versão do Cargo.toml");
    Ok((r.version > current).then_some(r))
}

/// Baixa o instalador para a pasta temporária e confere o SHA-256.
/// `progress` recebe os bytes baixados (para a barra de progresso).
pub fn download(release: &Release, progress: Arc<AtomicU64>) -> Result<PathBuf, String> {
    let inst = release.installer.as_ref().ok_or("a release não tem instalador")?;
    let sums = release.checksums.as_ref().ok_or("a release não tem SHA256SUMS.txt")?;
    let expected = expected_hash(&get_text(&sums.url)?, &inst.name)
        .ok_or_else(|| format!("{} não está no SHA256SUMS.txt", inst.name))?;

    let mut resp = agent()
        .get(&inst.url)
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("falha no download: {e}"))?;
    let mut reader = resp.body_mut().as_reader();
    let mut data = Vec::with_capacity(inst.size as usize);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("falha no download: {e}"))?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        progress.store(data.len() as u64, Ordering::Relaxed);
    }
    let got = sha256_hex(&data);
    if got != expected {
        return Err("o arquivo baixado não confere com o SHA-256 publicado; atualização cancelada".into());
    }
    let dir = std::env::temp_dir().join("devvo-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&inst.name);
    let mut f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    f.write_all(&data).map_err(|e| e.to_string())?;
    Ok(path)
}

/// O app foi instalado pelo instalador (tem desinstalador ao lado)? Cópias
/// portáteis não se atualizam sozinhas: abrem a página da release.
pub fn installed() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
        .is_some_and(|d| d.join("unins000.exe").is_file())
}

/// Roda o instalador em silêncio; ele fecha o app e o abre de novo no fim.
pub fn run_installer(path: &Path) -> Result<(), String> {
    let mut c = std::process::Command::new(path);
    c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS", "/RELAUNCH=1"]);
    c.spawn().map(|_| ()).map_err(|e| format!("não foi possível iniciar o instalador: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(Version::parse("v1.2.3"), Some(Version(1, 2, 3)));
        assert_eq!(Version::parse("0.10"), Some(Version(0, 10, 0)));
        assert_eq!(Version::parse("2.0.0-beta.1"), Some(Version(2, 0, 0)));
        assert_eq!(Version::parse("abc"), None);
        assert!(Version(0, 10, 0) > Version(0, 9, 9));
        assert!(Version::parse(CURRENT).is_some());
    }

    const JSON: &str = r###"{
        "tag_name": "v0.2.0", "html_url": "https://github.com/x/y/releases/tag/v0.2.0",
        "body": "## Novidades\n- algo\n", "draft": false, "prerelease": false,
        "assets": [
            {"name": "devvo-0.2.0-x64.zip", "browser_download_url": "https://e/zip", "size": 10},
            {"name": "devvo-setup-0.2.0.exe", "browser_download_url": "https://e/setup", "size": 20},
            {"name": "SHA256SUMS.txt", "browser_download_url": "https://e/sums", "size": 1}
        ]
    }"###;

    #[test]
    fn parses_github_release() {
        let r = parse_release(JSON).unwrap();
        assert_eq!(r.version, Version(0, 2, 0));
        assert_eq!(r.installer.unwrap().url, "https://e/setup");
        assert_eq!(r.checksums.unwrap().name, "SHA256SUMS.txt");
        assert_eq!(r.notes, "## Novidades\n- algo");
    }

    #[test]
    fn skips_prereleases() {
        assert!(parse_release(&JSON.replace(r#""prerelease": false"#, r#""prerelease": true"#)).is_err());
    }

    #[test]
    fn finds_hash_in_sha256sums() {
        let h = "a".repeat(64);
        let sums = format!("{h}  devvo-setup-0.2.0.exe\n{}  *devvo-0.2.0-x64.zip\n", "b".repeat(64));
        assert_eq!(expected_hash(&sums, "devvo-setup-0.2.0.exe"), Some(h));
        assert_eq!(expected_hash(&sums, "devvo-0.2.0-x64.zip"), Some("b".repeat(64)));
        assert_eq!(expected_hash(&sums, "outro.exe"), None);
        assert_eq!(expected_hash("curto  devvo-setup-0.2.0.exe", "devvo-setup-0.2.0.exe"), None);
    }

    #[test]
    fn hashes() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
