//! CLIs de IA (Claude Code, Codex, Antigravity, Gemini): como abrir cada uma
//! no terminal e como pedir uma resposta sem interação (ex.: mensagem de commit).

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::git::git;
use crate::platform::process;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, Default)]
pub enum Agent {
    #[default]
    Claude,
    Codex,
    Antigravity,
    Gemini,
}

/// Como rodar um prompt sem interação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headless {
    pub args: Vec<String>,
    /// Texto enviado pela entrada padrão.
    pub stdin: Option<String>,
    /// A resposta é lida deste arquivo em vez da saída padrão (Codex).
    pub output_file: Option<std::path::PathBuf>,
}

/// Limite do prompt passado como argumento (a linha de comando do Windows
/// aceita ~32 mil caracteres; sobra folga para o resto).
const ARG_PROMPT_LIMIT: usize = 24_000;

impl Agent {
    pub const ALL: [Agent; 4] = [Agent::Claude, Agent::Codex, Agent::Antigravity, Agent::Gemini];

    pub fn label(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Antigravity => "Antigravity",
            Agent::Gemini => "Gemini",
        }
    }

    /// Executável no PATH (sem extensão).
    pub fn command(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Antigravity => "agy",
            Agent::Gemini => "gemini",
        }
    }

    /// Argumentos para responder `prompt` e sair. O prompt vai pela entrada
    /// padrão sempre que a CLI aceita: evita limites e problemas de aspas.
    pub fn headless(self, prompt: &str, scratch: &Path) -> Headless {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        const READ_STDIN: &str = "Siga as instruções recebidas na entrada.";
        match self {
            Agent::Claude => Headless { args: s(&["-p", READ_STDIN]), stdin: Some(prompt.into()), output_file: None },
            Agent::Gemini => Headless { args: s(&["-p", READ_STDIN]), stdin: Some(prompt.into()), output_file: None },
            Agent::Codex => {
                let out = scratch.join("devvo-codex-resposta.txt");
                let mut args =
                    s(&["exec", "-s", "read-only", "--skip-git-repo-check", "--ephemeral", "--color", "never"]);
                args.extend(["-o".into(), out.to_string_lossy().into_owned(), "-".into()]);
                Headless { args, stdin: Some(prompt.into()), output_file: Some(out) }
            }
            Agent::Antigravity => {
                Headless { args: vec!["-p".into(), truncate(prompt, ARG_PROMPT_LIMIT)], stdin: None, output_file: None }
            }
        }
    }
}

impl Agent {
    /// Está instalada (no PATH)?
    pub fn installed(self) -> bool {
        process::resolve(self.command()).is_some()
    }

    /// Roda `prompt` sem interação em `cwd` e devolve a resposta.
    pub fn ask(self, prompt: &str, cwd: &Path) -> Result<String, String> {
        let exe = process::resolve(self.command())
            .ok_or_else(|| format!("{} não encontrado no PATH (comando `{}`)", self.label(), self.command()))?;
        let h = self.headless(prompt, &std::env::temp_dir());
        let out = process::run_capture(&exe, &h.args, h.stdin.as_deref(), cwd)?;
        match h.output_file {
            Some(f) => {
                let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: sem resposta ({e})", self.label()));
                let _ = std::fs::remove_file(&f);
                text
            }
            None => Ok(out),
        }
    }
}

/// Gera a mensagem de commit para o que está preparado (staged) em `dir`.
pub fn generate_commit_message(dir: &Path, agent: Agent) -> Result<String, String> {
    let stat = git(dir, &["diff", "--cached", "--stat"])?;
    if stat.trim().is_empty() {
        return Err("nada preparado (stage) para descrever".into());
    }
    let diff = git(dir, &["diff", "--cached", "--no-color"])?;
    let recent: Vec<String> =
        git(dir, &["log", "-n", "8", "--format=%s"]).map(|s| s.lines().map(String::from).collect()).unwrap_or_default();
    let msg = clean_message(&agent.ask(&commit_prompt(&stat, &diff, &recent), dir)?);
    if msg.is_empty() { Err(format!("{} não devolveu uma mensagem", agent.label())) } else { Ok(msg) }
}

/// Monta o pedido de mensagem de commit a partir do diff preparado.
pub fn commit_prompt(stat: &str, diff: &str, recent_subjects: &[String]) -> String {
    let style = if recent_subjects.is_empty() {
        "O repositório ainda não tem commits: use português, resumo no imperativo.".to_string()
    } else {
        format!(
            "Siga o idioma e o estilo dos commits recentes deste repositório:\n{}",
            recent_subjects.iter().map(|s| format!("- {s}")).collect::<Vec<_>>().join("\n")
        )
    };
    format!(
        "Escreva a mensagem de commit para as alterações preparadas (staged) abaixo.\n\
         {style}\n\n\
         Regras: primeira linha com até 72 caracteres dizendo o que muda e por quê; \
         se precisar, uma linha em branco e um corpo curto. Não invente nada que não esteja no diff. \
         Responda APENAS com a mensagem, sem comentários, sem aspas e sem blocos de código.\n\n\
         Arquivos:\n{stat}\n\nDiff:\n{}",
        truncate(diff, 20_000)
    )
}

/// Limpa a resposta do modelo: tira cercas de código, aspas, rótulos e espaços.
pub fn clean_message(raw: &str) -> String {
    let mut lines: Vec<&str> = raw.trim().lines().collect();
    if lines.first().is_some_and(|l| l.trim_start().starts_with("```")) {
        lines.remove(0);
    }
    if lines.last().is_some_and(|l| l.trim() == "```") {
        lines.pop();
    }
    let mut text = lines.join("\n").trim().to_string();
    for label in ["Mensagem de commit:", "Commit message:", "Mensagem:"] {
        if let Some(rest) = text.strip_prefix(label) {
            text = rest.trim().to_string();
        }
    }
    let quoted = text.len() >= 2
        && ((text.starts_with('"') && text.ends_with('"')) || (text.starts_with('\'') && text.ends_with('\'')));
    if quoted {
        text = text[1..text.len() - 1].trim().to_string();
    }
    text
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n[... diff cortado: {} caracteres omitidos]", &s[..end], s.len() - end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_goes_through_stdin_except_antigravity() {
        let scratch = Path::new("C:/tmp");
        for a in [Agent::Claude, Agent::Codex, Agent::Gemini] {
            let h = a.headless("faça X", scratch);
            assert_eq!(h.stdin.as_deref(), Some("faça X"), "{a:?}");
            assert!(!h.args.iter().any(|x| x.contains("faça X")));
        }
        let h = Agent::Antigravity.headless("faça X", scratch);
        assert_eq!(h.args, ["-p", "faça X"]);
        assert!(h.stdin.is_none());
    }

    #[test]
    fn codex_reads_answer_from_file_and_is_read_only() {
        let h = Agent::Codex.headless("x", Path::new("C:/tmp"));
        assert_eq!(h.args[0], "exec");
        assert!(h.args.windows(2).any(|w| w == ["-s", "read-only"]));
        assert_eq!(h.args.last().unwrap(), "-");
        assert!(h.output_file.is_some());
    }

    #[test]
    fn long_arg_prompt_is_truncated_on_char_boundary() {
        let big = "é".repeat(20_000);
        let h = Agent::Antigravity.headless(&big, Path::new("."));
        assert!(h.args[1].len() < 25_000);
        assert!(h.args[1].contains("diff cortado"));
    }

    #[test]
    fn prompt_includes_style_examples() {
        let p = commit_prompt("a.rs | 2 +-", "+x", &["fix: corrige login".into()]);
        assert!(p.contains("- fix: corrige login"));
        assert!(p.contains("a.rs | 2 +-") && p.contains("+x"));
        assert!(commit_prompt("", "", &[]).contains("ainda não tem commits"));
    }

    #[test]
    fn cleans_model_noise() {
        assert_eq!(clean_message("```\nfeat: x\n\ncorpo\n```\n"), "feat: x\n\ncorpo");
        assert_eq!(clean_message("```text\nfeat: x\n```"), "feat: x");
        assert_eq!(clean_message("Commit message: \"Corrige bug\""), "Corrige bug");
        assert_eq!(clean_message("  Adiciona busca  \n"), "Adiciona busca");
    }
}
