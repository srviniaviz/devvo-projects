//! Tradução de teclas do egui para sequências de bytes de terminal (xterm).
//! Funções puras: o que é texto imprimível chega por `Event::Text` e é enviado
//! como está; aqui ficam só teclas especiais e combinações com Ctrl/Alt.

use eframe::egui::{Key, Modifiers};

/// Sequência para uma tecla pressionada, ou `None` se ela deve chegar como texto.
pub fn encode_key(key: Key, m: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    // AltGr no Windows chega como Ctrl+Alt: o caractere vem por Event::Text.
    if m.ctrl && m.alt {
        return None;
    }
    let mod_param = 1 + (m.shift as u8) + 2 * (m.alt as u8) + 4 * (m.ctrl as u8);

    let csi_letter = |c: char| -> Vec<u8> {
        if mod_param > 1 {
            format!("\x1b[1;{mod_param}{c}").into_bytes()
        } else if app_cursor {
            format!("\x1bO{c}").into_bytes()
        } else {
            format!("\x1b[{c}").into_bytes()
        }
    };
    let tilde = |n: u8| -> Vec<u8> {
        if mod_param > 1 { format!("\x1b[{n};{mod_param}~").into_bytes() } else { format!("\x1b[{n}~").into_bytes() }
    };

    let bytes = match key {
        Key::Enter => b"\r".to_vec(),
        Key::Tab if m.shift => b"\x1b[Z".to_vec(),
        Key::Tab => b"\t".to_vec(),
        Key::Backspace if m.ctrl => vec![0x08],
        Key::Backspace if m.alt => b"\x1b\x7f".to_vec(),
        Key::Backspace => vec![0x7f],
        Key::Escape => vec![0x1b],
        Key::ArrowUp => csi_letter('A'),
        Key::ArrowDown => csi_letter('B'),
        Key::ArrowRight => csi_letter('C'),
        Key::ArrowLeft => csi_letter('D'),
        Key::Home => csi_letter('H'),
        Key::End => csi_letter('F'),
        Key::Insert => tilde(2),
        Key::Delete => tilde(3),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::F1 => b"\x1bOP".to_vec(),
        Key::F2 => b"\x1bOQ".to_vec(),
        Key::F3 => b"\x1bOR".to_vec(),
        Key::F4 => b"\x1bOS".to_vec(),
        Key::F5 => tilde(15),
        Key::F6 => tilde(17),
        Key::F7 => tilde(18),
        Key::F8 => tilde(19),
        Key::F9 => tilde(20),
        Key::F10 => tilde(21),
        Key::F11 => tilde(23),
        Key::F12 => tilde(24),
        Key::Space if m.ctrl => vec![0],
        Key::OpenBracket if m.ctrl => vec![0x1b],
        Key::Backslash if m.ctrl => vec![0x1c],
        Key::CloseBracket if m.ctrl => vec![0x1d],
        k => {
            let letter = letter_of(k)?;
            if m.ctrl {
                vec![letter as u8 - b'a' + 1]
            } else if m.alt {
                vec![0x1b, letter as u8]
            } else {
                return None;
            }
        }
    };
    Some(bytes)
}

fn letter_of(k: Key) -> Option<char> {
    let name = k.name();
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => Some(c.to_ascii_lowercase()),
        _ => None,
    }
}

/// Texto colado: quebras viram `\r` (Enter), e com bracketed paste o shell
/// recebe tudo como um bloco em vez de executar linha a linha.
pub fn encode_paste(text: &str, bracketed: bool) -> Vec<u8> {
    let body = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed { format!("\x1b[200~{body}\x1b[201~").into_bytes() } else { body.into_bytes() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers::NONE;
    fn ctrl() -> Modifiers {
        Modifiers { ctrl: true, command: true, ..Default::default() }
    }

    #[test]
    fn printable_keys_are_left_to_text_events() {
        assert_eq!(encode_key(Key::A, NONE, false), None);
        assert_eq!(encode_key(Key::Space, NONE, false), None);
        assert_eq!(encode_key(Key::Num1, NONE, false), None);
    }

    #[test]
    fn control_letters() {
        assert_eq!(encode_key(Key::C, ctrl(), false), Some(vec![3]));
        assert_eq!(encode_key(Key::D, ctrl(), false), Some(vec![4]));
        assert_eq!(encode_key(Key::Z, ctrl(), false), Some(vec![26]));
        assert_eq!(encode_key(Key::Space, ctrl(), false), Some(vec![0]));
    }

    #[test]
    fn altgr_is_not_treated_as_ctrl() {
        let altgr = Modifiers { ctrl: true, alt: true, command: true, ..Default::default() };
        assert_eq!(encode_key(Key::Q, altgr, false), None);
    }

    #[test]
    fn arrows_respect_cursor_mode_and_modifiers() {
        assert_eq!(encode_key(Key::ArrowUp, NONE, false).unwrap(), b"\x1b[A");
        assert_eq!(encode_key(Key::ArrowUp, NONE, true).unwrap(), b"\x1bOA");
        assert_eq!(encode_key(Key::ArrowLeft, ctrl(), false).unwrap(), b"\x1b[1;5D");
        assert_eq!(encode_key(Key::Delete, NONE, false).unwrap(), b"\x1b[3~");
    }

    #[test]
    fn editing_keys() {
        assert_eq!(encode_key(Key::Enter, NONE, false).unwrap(), b"\r");
        assert_eq!(encode_key(Key::Backspace, NONE, false).unwrap(), [0x7f]);
        assert_eq!(encode_key(Key::Tab, Modifiers::SHIFT, false).unwrap(), b"\x1b[Z");
        assert_eq!(encode_key(Key::Escape, NONE, false).unwrap(), [0x1b]);
    }

    #[test]
    fn paste_normalizes_newlines_and_brackets() {
        assert_eq!(encode_paste("a\r\nb\nc", false), b"a\rb\rc");
        assert_eq!(encode_paste("ls", true), b"\x1b[200~ls\x1b[201~");
    }
}
