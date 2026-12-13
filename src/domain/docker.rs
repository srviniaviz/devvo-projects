//! Docker pela CLI: containers, projetos compose e uso de recursos.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::platform::process;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    /// running, exited, paused, created, restarting...
    pub state: String,
    /// Texto do docker: "Up 2 hours (healthy)".
    pub status: String,
    pub ports: String,
    /// Projeto compose (label `com.docker.compose.project`).
    pub project: Option<String>,
    pub service: Option<String>,
    pub workdir: Option<PathBuf>,
    pub stats: Option<Stats>,
}

impl Container {
    pub fn running(&self) -> bool {
        self.state == "running"
    }
    pub fn health(&self) -> Option<&'static str> {
        ["healthy", "unhealthy", "starting"].into_iter().find(|h| self.status.contains(&format!("({h})")))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub cpu: f32,
    pub mem_bytes: u64,
    pub mem_limit: u64,
}

/// Containers agrupados por projeto compose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComposeProject {
    pub name: String,
    pub workdir: Option<PathBuf>,
    pub containers: Vec<Container>,
}

impl ComposeProject {
    pub fn running(&self) -> usize {
        self.containers.iter().filter(|c| c.running()).count()
    }
    pub fn cpu(&self) -> f32 {
        self.containers.iter().filter_map(|c| c.stats.as_ref()).map(|s| s.cpu).sum()
    }
    pub fn mem(&self) -> u64 {
        self.containers.iter().filter_map(|c| c.stats.as_ref()).map(|s| s.mem_bytes).sum()
    }
    /// O projeto compose pertence à pasta `dir` (ou a uma subpasta dela)?
    pub fn belongs_to(&self, dir: &Path) -> bool {
        let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
        self.workdir.as_deref().is_some_and(|w| {
            let (w, d) = (norm(w), norm(dir));
            w == d || w.starts_with(&format!("{d}\\"))
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub projects: Vec<ComposeProject>,
    /// Containers fora de qualquer projeto compose.
    pub loose: Vec<Container>,
}

impl Snapshot {
    pub fn running(&self) -> usize {
        self.projects.iter().map(ComposeProject::running).sum::<usize>()
            + self.loose.iter().filter(|c| c.running()).count()
    }
    pub fn mem(&self) -> u64 {
        self.projects.iter().map(ComposeProject::mem).sum::<u64>()
            + self.loose.iter().filter_map(|c| c.stats.as_ref()).map(|s| s.mem_bytes).sum::<u64>()
    }
    pub fn cpu(&self) -> f32 {
        self.projects.iter().map(ComposeProject::cpu).sum::<f32>()
            + self.loose.iter().filter_map(|c| c.stats.as_ref()).map(|s| s.cpu).sum::<f32>()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PsLine {
    #[serde(rename = "ID")]
    id: String,
    names: String,
    image: String,
    state: String,
    status: String,
    #[serde(default)]
    ports: String,
    #[serde(default)]
    labels: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StatsLine {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "CPUPerc")]
    cpu_perc: String,
    mem_usage: String,
}

fn docker(args: &[&str]) -> Result<String, String> {
    let exe = process::resolve("docker").ok_or("Docker não encontrado no PATH")?;
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    process::run_capture(&exe, &args, None, Path::new(".")).map_err(|e| {
        if e.contains("dockerDesktopLinuxEngine") || e.contains("daemon") || e.contains("pipe") {
            "Docker não está rodando (abra o Docker Desktop)".to_string()
        } else {
            e
        }
    })
}

/// Lê containers (todos) e, se `with_stats`, o uso de CPU/RAM dos que rodam.
pub fn snapshot(with_stats: bool) -> Result<Snapshot, String> {
    let mut containers = parse_ps(&docker(&["ps", "-a", "--no-trunc", "--format", "{{json .}}"])?);
    if with_stats
        && containers.iter().any(Container::running)
        && let Ok(out) = docker(&["stats", "--no-stream", "--format", "{{json .}}"])
    {
        let stats = parse_stats(&out);
        for c in &mut containers {
            c.stats = stats.get(&c.id[..c.id.len().min(12)]).cloned();
        }
    }
    Ok(group(containers))
}

pub fn parse_ps(out: &str) -> Vec<Container> {
    out.lines()
        .filter_map(|l| serde_json::from_str::<PsLine>(l.trim()).ok())
        .map(|p| {
            let labels = parse_labels(&p.labels);
            Container {
                id: p.id,
                name: p.names,
                image: p.image,
                state: p.state,
                status: p.status,
                ports: p.ports,
                project: labels.get("com.docker.compose.project").cloned(),
                service: labels.get("com.docker.compose.service").cloned(),
                workdir: labels.get("com.docker.compose.project.working_dir").map(PathBuf::from),
                stats: None,
            }
        })
        .collect()
}

/// `a=1,b=2` → mapa. Valores de label podem conter vírgula em listas
/// (config_files), então só quebra em vírgula seguida de `chave=`.
fn parse_labels(s: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut cur = String::new();
    let parts: Vec<&str> = s.split(',').collect();
    for (i, part) in parts.iter().enumerate() {
        if !cur.is_empty() {
            cur.push(',');
        }
        cur.push_str(part);
        let next_is_key = parts
            .get(i + 1)
            .is_none_or(|n| n.split_once('=').is_some_and(|(k, _)| !k.is_empty() && !k.contains(['\\', '/', ' '])));
        if next_is_key {
            if let Some((k, v)) = cur.split_once('=') {
                map.insert(k.to_string(), v.to_string());
            }
            cur.clear();
        }
    }
    map
}

pub fn parse_stats(out: &str) -> HashMap<String, Stats> {
    out.lines()
        .filter_map(|l| serde_json::from_str::<StatsLine>(l.trim()).ok())
        .map(|s| {
            let (used, limit) = s.mem_usage.split_once('/').unwrap_or((&s.mem_usage, ""));
            let stats = Stats {
                cpu: s.cpu_perc.trim().trim_end_matches('%').parse().unwrap_or(0.0),
                mem_bytes: parse_size(used),
                mem_limit: parse_size(limit),
            };
            (s.id[..s.id.len().min(12)].to_string(), stats)
        })
        .collect()
}

/// "161.4MiB" → bytes. Aceita B, kB/KiB, MB/MiB, GB/GiB.
pub fn parse_size(s: &str) -> u64 {
    let s = s.trim();
    let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let n: f64 = s[..split].parse().unwrap_or(0.0);
    let mult = match s[split..].trim().to_lowercase().as_str() {
        "kib" => 1024.0,
        "kb" => 1000.0,
        "mib" => 1024.0 * 1024.0,
        "mb" => 1e6,
        "gib" => 1024.0 * 1024.0 * 1024.0,
        "gb" => 1e9,
        "tib" => 1024f64.powi(4),
        _ => 1.0,
    };
    (n * mult) as u64
}

pub fn group(containers: Vec<Container>) -> Snapshot {
    let mut projects: Vec<ComposeProject> = vec![];
    let mut loose = vec![];
    for c in containers {
        match c.project.clone() {
            Some(name) => match projects.iter_mut().find(|p| p.name == name) {
                Some(p) => p.containers.push(c),
                None => projects.push(ComposeProject { name, workdir: c.workdir.clone(), containers: vec![c] }),
            },
            None => loose.push(c),
        }
    }
    for p in &mut projects {
        p.containers.sort_by(|a, b| a.service.cmp(&b.service).then(a.name.cmp(&b.name)));
    }
    // os que estão rodando primeiro, depois por nome
    projects.sort_by(|a, b| (b.running() > 0).cmp(&(a.running() > 0)).then(a.name.cmp(&b.name)));
    loose.sort_by(|a, b| b.running().cmp(&a.running()).then(a.name.cmp(&b.name)));
    Snapshot { projects, loose }
}

/// Ações sobre containers e projetos compose.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Start(String),
    Stop(String),
    Restart(String),
    Remove(String),
    ComposeUp(PathBuf),
    ComposeStop(String),
    ComposeDown(String),
}

impl Action {
    pub fn label(&self) -> String {
        match self {
            Action::Start(n) => format!("iniciando {n}"),
            Action::Stop(n) => format!("parando {n}"),
            Action::Restart(n) => format!("reiniciando {n}"),
            Action::Remove(n) => format!("removendo {n}"),
            Action::ComposeUp(_) => "docker compose up -d".into(),
            Action::ComposeStop(p) => format!("parando {p}"),
            Action::ComposeDown(p) => format!("derrubando {p}"),
        }
    }

    pub fn args(&self) -> Vec<String> {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        match self {
            Action::Start(id) => v(&["start", id]),
            Action::Stop(id) => v(&["stop", id]),
            Action::Restart(id) => v(&["restart", id]),
            Action::Remove(id) => v(&["rm", "-f", id]),
            Action::ComposeUp(_) => v(&["compose", "up", "-d"]),
            Action::ComposeStop(p) => v(&["compose", "-p", p, "stop"]),
            Action::ComposeDown(p) => v(&["compose", "-p", p, "down"]),
        }
    }

    pub fn run(&self) -> Result<String, String> {
        let exe = process::resolve("docker").ok_or("Docker não encontrado no PATH")?;
        let cwd = match self {
            Action::ComposeUp(dir) => dir.clone(),
            _ => PathBuf::from("."),
        };
        process::run_capture(&exe, &self.args(), None, &cwd)
    }
}

pub fn human_bytes(b: u64) -> String {
    let b = b as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", b / (1024.0 * 1024.0 * 1024.0))
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.0} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB", b / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PS: &str = r#"{"ID":"d4a2c582e148aaaa","Image":"redis:7-alpine","Labels":"com.docker.compose.project.config_files=D:\\a\\compose.yaml,D:\\a\\extra.yaml,com.docker.compose.project.working_dir=D:\\my-repos\\devvo,com.docker.compose.project=devvo-local,com.docker.compose.service=cache","Names":"devvo-local-cache-1","Ports":"127.0.0.1:36379->6379/tcp","State":"running","Status":"Up 2 hours (healthy)"}
{"ID":"ffff00001111","Image":"postgres:16","Labels":"","Names":"pg-solto","Ports":"","State":"exited","Status":"Exited (0) 3 days ago"}
não é json
"#;

    #[test]
    fn parses_ps_and_compose_labels() {
        let c = parse_ps(PS);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].project.as_deref(), Some("devvo-local"));
        assert_eq!(c[0].service.as_deref(), Some("cache"));
        assert_eq!(c[0].workdir.as_deref(), Some(Path::new(r"D:\my-repos\devvo")));
        assert_eq!(c[0].health(), Some("healthy"));
        assert!(c[0].running() && !c[1].running());
        assert_eq!(c[1].project, None);
    }

    #[test]
    fn labels_with_commas_in_values() {
        let m = parse_labels(r"a=D:\x\c.yaml,D:\x\d.yaml,b=2");
        assert_eq!(m["a"], r"D:\x\c.yaml,D:\x\d.yaml");
        assert_eq!(m["b"], "2");
    }

    #[test]
    fn parses_stats_and_sizes() {
        let s = parse_stats(r#"{"CPUPerc":"12.5%","ID":"d4a2c582e148","MemUsage":"161.4MiB / 15.58GiB","Name":"x"}"#);
        let st = &s["d4a2c582e148"];
        assert_eq!(st.cpu, 12.5);
        assert_eq!(st.mem_bytes, (161.4 * 1024.0 * 1024.0) as u64);
        assert!(st.mem_limit > 15 * 1024 * 1024 * 1024);
        assert_eq!(parse_size("512B"), 512);
        assert_eq!(parse_size("1.5kB"), 1500);
    }

    #[test]
    fn groups_by_project_and_matches_folder() {
        let snap = group(parse_ps(PS));
        assert_eq!(snap.projects.len(), 1);
        assert_eq!(snap.loose.len(), 1);
        let p = &snap.projects[0];
        assert!(p.belongs_to(Path::new(r"D:\my-repos\devvo")));
        assert!(p.belongs_to(Path::new("D:/my-repos/devvo/")));
        assert!(p.belongs_to(Path::new(r"d:\MY-REPOS")));
        assert!(!p.belongs_to(Path::new(r"D:\my-repos\dev")));
        assert_eq!(snap.running(), 1);
    }

    #[test]
    fn compose_actions_target_the_project() {
        assert_eq!(Action::ComposeDown("x".into()).args(), ["compose", "-p", "x", "down"]);
        assert_eq!(Action::Remove("id".into()).args(), ["rm", "-f", "id"]);
    }
}
