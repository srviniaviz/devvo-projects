//! Descobre os comandos que o projeto já define (npm scripts, cargo, make,
//! docker compose, go, dotnet) para rodar com um clique no terminal.

use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    /// Nome curto mostrado no botão ("dev", "test").
    pub name: String,
    /// Linha de comando digitada no terminal.
    pub command: String,
    /// De onde veio ("package.json", "Cargo.toml"...).
    pub source: &'static str,
}

fn script(name: &str, command: String, source: &'static str) -> Script {
    Script { name: name.into(), command, source }
}

pub fn detect(dir: &Path) -> Vec<Script> {
    let mut out = vec![];
    if let Ok(s) = std::fs::read_to_string(dir.join("package.json")) {
        out.extend(npm_scripts(&s, node_runner(dir)));
    }
    if dir.join("Cargo.toml").is_file() {
        for (n, c) in [
            ("run", "cargo run"),
            ("test", "cargo test"),
            ("build", "cargo build --release"),
            ("clippy", "cargo clippy"),
        ] {
            out.push(script(n, c.into(), "Cargo.toml"));
        }
    }
    if dir.join("go.mod").is_file() {
        for (n, c) in [("run", "go run ."), ("test", "go test ./..."), ("build", "go build ./...")] {
            out.push(script(n, c.into(), "go.mod"));
        }
    }
    if has_ext(dir, &["sln", "csproj", "fsproj"]) {
        for (n, c) in [("run", "dotnet run"), ("test", "dotnet test"), ("build", "dotnet build")] {
            out.push(script(n, c.into(), "dotnet"));
        }
    }
    for name in ["Makefile", "makefile"] {
        if let Ok(s) = std::fs::read_to_string(dir.join(name)) {
            out.extend(make_targets(&s).into_iter().map(|t| script(&t, format!("make {t}"), "Makefile")));
            break;
        }
    }
    if ["docker-compose.yml", "docker-compose.yaml", "compose.yml", "compose.yaml"]
        .iter()
        .any(|f| dir.join(f).is_file())
    {
        out.push(script("compose up", "docker compose up".into(), "compose"));
        out.push(script("compose down", "docker compose down".into(), "compose"));
    }
    out
}

/// Gerenciador de pacotes pelo lockfile presente.
pub fn node_runner(dir: &Path) -> &'static str {
    if dir.join("pnpm-lock.yaml").is_file() {
        "pnpm"
    } else if dir.join("yarn.lock").is_file() {
        "yarn"
    } else if dir.join("bun.lockb").is_file() || dir.join("bun.lock").is_file() {
        "bun run"
    } else {
        "npm run"
    }
}

/// Scripts do package.json, na ordem em que aparecem no arquivo.
pub fn npm_scripts(package_json: &str, runner: &str) -> Vec<Script> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(package_json) else { return vec![] };
    let Some(map) = v.get("scripts").and_then(|s| s.as_object()) else { return vec![] };
    map.keys()
        // hooks do npm (predev, postbuild) rodam sozinhos; não viram botão
        .filter(|k| !is_hook(k, map))
        .map(|k| script(k, format!("{runner} {k}"), "package.json"))
        .collect()
}

/// "predev" é hook se existir "dev"; "preview" e "postcss" são nomes normais.
fn is_hook(k: &str, map: &serde_json::Map<String, serde_json::Value>) -> bool {
    k.strip_prefix("pre").or_else(|| k.strip_prefix("post")).is_some_and(|base| map.contains_key(base))
}

/// Alvos de um Makefile (ignora especiais, padrões e variáveis).
pub fn make_targets(makefile: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for line in makefile.lines() {
        if line.starts_with(['\t', ' ', '#', '.']) {
            continue;
        }
        let Some((name, rest)) = line.split_once(':') else { continue };
        if rest.starts_with('=') || name.contains(['%', '$', '=', ' ']) || name.is_empty() {
            continue;
        }
        if !v.iter().any(|x| x == name) {
            v.push(name.to_string());
        }
    }
    v
}

fn has_ext(dir: &Path, exts: &[&str]) -> bool {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten().any(|e| {
                e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| exts.contains(&x.to_lowercase().as_str()))
            })
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn npm_scripts_keep_file_order_and_skip_hooks() {
        let pj = r#"{"scripts": {"dev": "vite", "predev": "x", "build": "vite build", "preview": "vite preview", "postbuild": "y"}}"#;
        let names: Vec<_> = npm_scripts(pj, "npm run").into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["dev", "build", "preview"]);
        assert_eq!(npm_scripts(pj, "pnpm")[0].command, "pnpm dev");
        assert!(npm_scripts("{}", "npm run").is_empty());
        assert!(npm_scripts("não é json", "npm run").is_empty());
    }

    #[test]
    fn make_targets_skip_specials_patterns_and_variables() {
        let mk =
            "CC := gcc\nX = 1\n.PHONY: all\nall: build\n\techo\nbuild:\n%.o: %.c\n$(OUT): x\ntest: build\nall: again\n";
        assert_eq!(make_targets(mk), ["all", "build", "test"]);
    }

    #[test]
    fn detects_by_files_and_lockfile() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        fs::write(d.join("package.json"), r#"{"scripts":{"dev":"next dev"}}"#).unwrap();
        fs::write(d.join("pnpm-lock.yaml"), "").unwrap();
        fs::write(d.join("Cargo.toml"), "").unwrap();
        fs::write(d.join("compose.yaml"), "").unwrap();
        let all = detect(d);
        assert_eq!(all[0], Script { name: "dev".into(), command: "pnpm dev".into(), source: "package.json" });
        assert!(all.iter().any(|s| s.command == "cargo test"));
        assert!(all.iter().any(|s| s.command == "docker compose up"));
        assert!(detect(&d.join("nao-existe")).is_empty());
    }
}
