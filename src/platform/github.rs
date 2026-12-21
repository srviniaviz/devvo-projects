//! Acesso à API do GitHub. O token vem do Gerenciador de Credenciais (salvo
//! pelo devvo) ou, se não houver, do login do GitHub CLI (`gh auth token`).

use std::path::Path;
use std::time::Duration;

use crate::domain::github::{self, Notification, PrList, Repo};
use crate::platform::{credentials, process};

const CRED: &str = "devvo/github";
const USER_AGENT: &str = concat!("devvo/", env!("CARGO_PKG_VERSION"));
const API: &str = "https://api.github.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Saved,
    GhCli,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Saved => "token salvo no devvo",
            Source::GhCli => "login do GitHub CLI",
        }
    }
}

fn gh_token() -> Option<String> {
    let gh = process::resolve("gh")?;
    let args = ["auth", "token", "--hostname", "github.com"].map(String::from);
    let out = process::run_capture(&gh, &args, None, Path::new(".")).ok()?;
    let t = out.trim();
    (!t.is_empty()).then(|| t.to_string())
}

pub fn token() -> Option<(String, Source)> {
    credentials::read(CRED).map(|t| (t, Source::Saved)).or_else(|| gh_token().map(|t| (t, Source::GhCli)))
}

/// Confere o token no GitHub e guarda. Devolve o login.
pub fn save_token(token: &str) -> Result<String, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("cole o token".into());
    }
    let login = viewer(token)?;
    credentials::write(CRED, token)?;
    Ok(login)
}

pub fn forget_token() {
    credentials::delete(CRED);
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .build()
        .into()
}

fn explain(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(401) => "token do GitHub inválido ou expirado".into(),
        ureq::Error::StatusCode(403) => "o GitHub recusou (limite de consultas ou token sem permissão)".into(),
        ureq::Error::StatusCode(404) => "não encontrado no GitHub (repositório privado sem acesso?)".into(),
        e => format!("sem conexão com o GitHub: {e}"),
    }
}

/// Login do dono do token.
pub fn viewer(token: &str) -> Result<String, String> {
    let body = agent()
        .get(format!("{API}/user"))
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .header("Authorization", format!("Bearer {token}"))
        .call()
        .map_err(explain)?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    v.get("login").and_then(|l| l.as_str()).map(String::from).ok_or_else(|| "resposta sem login".into())
}

pub fn pull_requests(token: &str, repo: &Repo) -> Result<PrList, String> {
    let body = agent()
        .post(format!("{API}/graphql"))
        .header("User-Agent", USER_AGENT)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send(github::prs_query(repo).to_string())
        .map_err(explain)?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    github::parse_prs(&body)
}

pub struct Poll {
    /// `None`: nada mudou desde a última consulta (304).
    pub list: Option<Vec<Notification>>,
    pub last_modified: Option<String>,
    /// Intervalo mínimo pedido pelo GitHub, em segundos.
    pub interval: u64,
}

/// Notificações não lidas. `last_modified` evita baixar de novo (e não gasta limite).
pub fn notifications(token: &str, last_modified: Option<&str>) -> Result<Poll, String> {
    let mut req = agent()
        .get(format!("{API}/notifications?per_page=50"))
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .header("Authorization", format!("Bearer {token}"));
    if let Some(lm) = last_modified {
        req = req.header("If-Modified-Since", lm);
    }
    let mut resp = req.call().map_err(explain)?;
    let header = |n: &str| resp.headers().get(n).and_then(|v| v.to_str().ok()).map(String::from);
    let interval = header("X-Poll-Interval").and_then(|s| s.parse().ok()).unwrap_or(60);
    let lm = header("Last-Modified").or_else(|| last_modified.map(String::from));
    if resp.status().as_u16() == 304 {
        return Ok(Poll { list: None, last_modified: lm, interval });
    }
    let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    Ok(Poll { list: Some(github::parse_notifications(&body)?), last_modified: lm, interval })
}

/// `owner/repo` do remote `origin` da pasta.
pub fn repo_of(dir: &Path) -> Result<Repo, String> {
    let git = process::resolve("git").ok_or("git não encontrado")?;
    let args = ["remote", "get-url", "origin"].map(String::from);
    let url =
        process::run_capture(&git, &args, None, dir).map_err(|_| "o projeto não tem remote `origin`".to_string())?;
    github::parse_remote(&url).ok_or_else(|| format!("o remote origin não é do GitHub ({})", url.trim()))
}
