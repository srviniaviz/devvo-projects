//! Comandos da aplicação e seus atalhos — fonte única usada pelo teclado,
//! pelas dicas dos botões e pela lista de atalhos nas configurações.
//!
//! Atalhos que conflitam com o shell (Ctrl+E, Ctrl+W, Ctrl+T...) usam
//! Ctrl+Shift, para o terminal embutido continuar recebendo os originais.

use eframe::egui::{Context, Key, KeyboardShortcut, Modifiers};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    QuickSwitch,
    SwitchBranch,
    ToggleTerminal,
    NewTerminal,
    CloseTerminal,
    NextTerminal,
    PrevTerminal,
    ExternalTerminal,
    Explorer,
    Editor,
    Refresh,
    PrevProject,
    NextProject,
    Tab(usize),
    Settings,
    RunScript,
    FindFile,
    FindText,
    Attention,
    Agent,
    Docker,
    Android,
}

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };

/// (comando, atalho, descrição). Os com Shift vêm antes: o egui casa atalhos
/// "logicamente", e Ctrl+T também aceitaria Ctrl+Shift+T.
pub const BINDINGS: &[(Command, KeyboardShortcut, &str)] = &[
    // Ctrl+Shift+' abre um terminal novo a cada vez (como Ctrl+Shift+` no VS Code).
    // No ABNT2 essa tecla fica onde o ` do teclado americano fica e, com Shift,
    // vira `"`, que o egui reporta pela posição física (Backtick). Os dois
    // registros cobrem ABNT2, US e US-Internacional.
    (Command::NewTerminal, KeyboardShortcut::new(CTRL_SHIFT, Key::Quote), "Novo terminal"),
    (Command::NewTerminal, KeyboardShortcut::new(CTRL_SHIFT, Key::Backtick), "Novo terminal"),
    (Command::NewTerminal, KeyboardShortcut::new(CTRL_SHIFT, Key::T), "Novo terminal"),
    (Command::CloseTerminal, KeyboardShortcut::new(CTRL_SHIFT, Key::W), "Fechar terminal"),
    (Command::ExternalTerminal, KeyboardShortcut::new(CTRL_SHIFT, Key::X), "Terminal externo"),
    (Command::Explorer, KeyboardShortcut::new(CTRL_SHIFT, Key::E), "Abrir no Explorer"),
    (Command::Editor, KeyboardShortcut::new(CTRL_SHIFT, Key::O), "Abrir no editor"),
    (Command::SwitchBranch, KeyboardShortcut::new(CTRL_SHIFT, Key::B), "Trocar de branch"),
    (Command::RunScript, KeyboardShortcut::new(CTRL_SHIFT, Key::R), "Rodar script do projeto"),
    (Command::FindText, KeyboardShortcut::new(CTRL_SHIFT, Key::F), "Buscar texto no projeto"),
    (Command::Attention, KeyboardShortcut::new(CTRL_SHIFT, Key::A), "O que precisa de atenção"),
    (Command::Agent, KeyboardShortcut::new(CTRL_SHIFT, Key::I), "Abrir agente de IA"),
    (Command::Docker, KeyboardShortcut::new(CTRL_SHIFT, Key::D), "Docker"),
    (Command::Android, KeyboardShortcut::new(CTRL_SHIFT, Key::M), "Emuladores Android"),
    (Command::QuickSwitch, KeyboardShortcut::new(CTRL, Key::P), "Trocar de projeto"),
    (Command::FindFile, KeyboardShortcut::new(CTRL, Key::O), "Abrir arquivo (busca por nome)"),
    (Command::ToggleTerminal, KeyboardShortcut::new(CTRL, Key::Quote), "Mostrar/ocultar terminal"),
    (Command::ToggleTerminal, KeyboardShortcut::new(CTRL, Key::Backtick), "Mostrar/ocultar terminal"),
    (Command::ToggleTerminal, KeyboardShortcut::new(CTRL, Key::J), "Mostrar/ocultar terminal"),
    (Command::NextTerminal, KeyboardShortcut::new(CTRL, Key::PageDown), "Próximo terminal"),
    (Command::PrevTerminal, KeyboardShortcut::new(CTRL, Key::PageUp), "Terminal anterior"),
    (Command::PrevProject, KeyboardShortcut::new(Modifiers::ALT, Key::ArrowUp), "Projeto anterior"),
    (Command::NextProject, KeyboardShortcut::new(Modifiers::ALT, Key::ArrowDown), "Próximo projeto"),
    (Command::Tab(0), KeyboardShortcut::new(CTRL, Key::Num1), "Aba Arquivos"),
    (Command::Tab(1), KeyboardShortcut::new(CTRL, Key::Num2), "Aba Alterações"),
    (Command::Tab(2), KeyboardShortcut::new(CTRL, Key::Num3), "Aba Branches"),
    (Command::Tab(3), KeyboardShortcut::new(CTRL, Key::Num4), "Aba Histórico"),
    (Command::Tab(4), KeyboardShortcut::new(CTRL, Key::Num5), "Aba Pull requests"),
    (Command::Settings, KeyboardShortcut::new(CTRL, Key::Comma), "Configurações"),
    (Command::Refresh, KeyboardShortcut::new(Modifiers::NONE, Key::F5), "Atualizar projeto"),
];

/// Consome os atalhos pressionados neste quadro (assim eles não chegam ao terminal).
pub fn poll(ctx: &Context) -> Vec<Command> {
    ctx.input_mut(|i| BINDINGS.iter().filter(|(_, s, _)| i.consume_shortcut(s)).map(|(c, _, _)| *c).collect())
}

/// Texto do primeiro atalho de um comando, ex.: "Ctrl+Shift+T".
pub fn hint(cmd: Command) -> String {
    BINDINGS.iter().find(|(c, _, _)| *c == cmd).map(|(_, s, _)| format_shortcut(s)).unwrap_or_default()
}

/// Todos os atalhos de um comando, ex.: "Ctrl+Shift+' · Ctrl+Shift+T".
pub fn all_hints(cmd: Command) -> String {
    BINDINGS.iter().filter(|(c, _, _)| *c == cmd).map(|(_, s, _)| format_shortcut(s)).collect::<Vec<_>>().join("  ·  ")
}

pub fn format_shortcut(s: &KeyboardShortcut) -> String {
    let mut parts = vec![];
    if s.modifiers.ctrl || s.modifiers.command {
        parts.push("Ctrl");
    }
    if s.modifiers.shift {
        parts.push("Shift");
    }
    if s.modifiers.alt {
        parts.push("Alt");
    }
    let key = match s.logical_key {
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDn",
        Key::Backtick => "`",
        Key::Quote => "'",
        Key::Comma => ",",
        k => k.symbol_or_name(),
    };
    parts.push(key);
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_variants_come_before_plain_ones_with_same_key() {
        for (i, (_, a, _)) in BINDINGS.iter().enumerate() {
            for (_, b, _) in &BINDINGS[..i] {
                assert!(
                    !(a.logical_key == b.logical_key && a.modifiers.shift && !b.modifiers.shift),
                    "{} deve vir antes de {}",
                    format_shortcut(a),
                    format_shortcut(b)
                );
            }
        }
    }

    #[test]
    fn no_duplicate_shortcuts() {
        for (i, (_, a, _)) in BINDINGS.iter().enumerate() {
            for (_, b, _) in &BINDINGS[i + 1..] {
                assert!(a != b, "atalho repetido: {}", format_shortcut(a));
            }
        }
    }

    #[test]
    fn terminal_keys_work_on_abnt2_and_us_layouts() {
        let has =
            |cmd, m: Modifiers, k| BINDINGS.iter().any(|(c, s, _)| *c == cmd && s.modifiers == m && s.logical_key == k);
        for k in [Key::Quote, Key::Backtick] {
            assert!(has(Command::NewTerminal, CTRL_SHIFT, k));
            assert!(has(Command::ToggleTerminal, CTRL, k));
        }
    }

    #[test]
    fn formats() {
        assert_eq!(hint(Command::NewTerminal), "Ctrl+Shift+'");
        assert_eq!(hint(Command::ToggleTerminal), "Ctrl+'");
        assert_eq!(hint(Command::NextProject), "Alt+↓");
        assert_eq!(hint(Command::Refresh), "F5");
    }
}
