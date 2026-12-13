//! Cores ANSI do terminal embutido, afinadas com o tema escuro neutro.

use eframe::egui::Color32;

const ANSI: [[u8; 3]; 16] = [
    [0x1c, 0x1c, 0x1c], // preto
    [0xe0, 0x6c, 0x5a], // vermelho
    [0x9c, 0xc2, 0x7a], // verde
    [0xe5, 0xc0, 0x7b], // amarelo
    [0x6e, 0xa8, 0xe0], // azul
    [0xc5, 0x8f, 0xd6], // magenta
    [0x5f, 0xc1, 0xc9], // ciano
    [0xc8, 0xc8, 0xc8], // branco
    [0x5c, 0x5c, 0x5c],
    [0xff, 0x7b, 0x69],
    [0xb5, 0xdc, 0x8f],
    [0xf0, 0xd4, 0x8a],
    [0x8c, 0xc0, 0xf2],
    [0xd9, 0xa6, 0xea],
    [0x7f, 0xd8, 0xdf],
    [0xf2, 0xf2, 0xf2],
];

pub const DEFAULT_FG: Color32 = Color32::from_rgb(0xd4, 0xd4, 0xd4);
pub const DEFAULT_BG: Color32 = Color32::from_rgb(0x07, 0x07, 0x07);

/// Cor de um índice da paleta xterm de 256 cores.
pub fn indexed(i: u8) -> Color32 {
    match i {
        0..16 => {
            let [r, g, b] = ANSI[i as usize];
            Color32::from_rgb(r, g, b)
        }
        16..232 => {
            let i = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color32::from_rgb(level(i / 36), level((i / 6) % 6), level(i % 6))
        }
        _ => {
            let v = 8 + (i - 232) * 10;
            Color32::from_rgb(v, v, v)
        }
    }
}

/// Resolve uma cor do vt100. `bold` clareia as 8 cores básicas, como os terminais clássicos.
pub fn resolve(c: vt100::Color, default: Color32, bold: bool) -> Color32 {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) if bold && i < 8 => indexed(i + 8),
        vt100::Color::Idx(i) => indexed(i),
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_and_grayscale() {
        assert_eq!(indexed(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(indexed(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(indexed(196), Color32::from_rgb(255, 0, 0));
        assert_eq!(indexed(232), Color32::from_rgb(8, 8, 8));
        assert_eq!(indexed(255), Color32::from_rgb(238, 238, 238));
    }

    #[test]
    fn resolve_default_rgb_and_bold() {
        assert_eq!(resolve(vt100::Color::Default, DEFAULT_FG, false), DEFAULT_FG);
        assert_eq!(resolve(vt100::Color::Rgb(1, 2, 3), DEFAULT_FG, false), Color32::from_rgb(1, 2, 3));
        assert_eq!(resolve(vt100::Color::Idx(1), DEFAULT_FG, true), indexed(9));
        assert_eq!(resolve(vt100::Color::Idx(100), DEFAULT_FG, true), indexed(100));
    }
}
