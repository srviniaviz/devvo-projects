// Ícone do devvo desenhado por código (sem arquivos de imagem).
//
// Este arquivo não usa nada do crate: é incluído tanto pelo app (ícone da
// janela) quanto pelo `build.rs` (gera o .ico embutido no executável).

/// Tamanhos gravados no .ico (do executável e do instalador).
pub const ICO_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// Pixels RGBA (não pré-multiplicados), `size`×`size`, linha a linha de cima para baixo.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let n = size as f32;
    // mais amostras em tamanhos pequenos deixam as bordas suaves
    let ss: u32 = if size <= 48 { 6 } else { 4 };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..ss {
                for sx in 0..ss {
                    let x = (px as f32 + (sx as f32 + 0.5) / ss as f32) / n;
                    let y = (py as f32 + (sy as f32 + 0.5) / ss as f32) / n;
                    let c = shade(x, y, size);
                    // acumula pré-multiplicado para misturar bem as bordas
                    acc[0] += c[0] * c[3];
                    acc[1] += c[1] * c[3];
                    acc[2] += c[2] * c[3];
                    acc[3] += c[3];
                }
            }
            let k = (ss * ss) as f32;
            let a = acc[3] / k;
            let un = |v: f32| if a > 0.0 { (v / k / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            out.extend([un(acc[0]), un(acc[1]), un(acc[2]), (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Cor (r, g, b, a em 0..1) do ponto (x, y) em coordenadas 0..1.
fn shade(x: f32, y: f32, size: u32) -> [f32; 4] {
    // em 16 px o contorno fino vira ruído: ladrilho ocupa quase tudo, sem borda
    let small = size <= 24;
    let m = if small { 0.0 } else { 0.055 };
    let radius = if small { 0.20 } else { 0.215 };
    let tile = rounded_rect(x, y, m, m, 1.0 - m, 1.0 - m, radius);
    if tile > 0.0 {
        return [0.0; 4];
    }

    // fundo: preto neutro com um leve degradê vertical
    let t = ((y - m) / (1.0 - 2.0 * m)).clamp(0.0, 1.0);
    let bg = lerp3([0.105, 0.105, 0.105], [0.045, 0.045, 0.045], t);
    let mut col = [bg[0], bg[1], bg[2], 1.0];

    // contorno interno sutil, mais claro em cima (luz vindo de cima)
    if !small && tile > -0.012 {
        let edge = lerp3([0.24, 0.24, 0.24], [0.13, 0.13, 0.13], t);
        col = [edge[0], edge[1], edge[2], 1.0];
    }

    // monograma "d": anel + haste com ponta arredondada
    let w = if small { 0.105 } else { 0.088 };
    let (cx, cy, r) = (0.445, 0.585, 0.165);
    let ring = ((x - cx).hypot(y - cy) - r).abs() - w / 2.0;
    let stem_x = cx + r;
    let stem = capsule(x, y, stem_x, 0.235, stem_x, 0.75, w / 2.0);
    let d = ring.min(stem);
    if d < 0.0 {
        let ink = [0.95, 0.95, 0.95];
        col = [ink[0], ink[1], ink[2], 1.0];
    }

    // cursor de terminal: bloco à direita, na linha de base
    let cur = rounded_rect(x, y, 0.70, 0.665, 0.79, 0.75, 0.018);
    if cur < 0.0 {
        let a = [0.55, 0.55, 0.55];
        col = [a[0], a[1], a[2], 1.0];
    }
    col
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Distância com sinal até um retângulo arredondado (negativa dentro).
fn rounded_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
    let qx = (x - cx).abs() - hx;
    let qy = (y - cy).abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Distância com sinal até um segmento com espessura (cápsula).
fn capsule(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> f32 {
    let (px, py, vx, vy) = (x - ax, y - ay, bx - ax, by - ay);
    let h = ((px * vx + py * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    (px - vx * h).hypot(py - vy * h) - r
}

/// Arquivo .ico com as imagens em formato BMP de 32 bits (aceito em qualquer Windows).
pub fn ico_bytes(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| bmp_entry(s, &icon_rgba(s))).collect();
    let mut out = vec![];
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // tipo: ícone
    out.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&s, img) in sizes.iter().zip(&images) {
        let dim = if s >= 256 { 0u8 } else { s as u8 };
        out.extend([dim, dim, 0, 0]);
        out.extend(1u16.to_le_bytes()); // planos
        out.extend(32u16.to_le_bytes()); // bits por pixel
        out.extend((img.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend(img);
    }
    out
}

fn bmp_entry(s: u32, rgba: &[u8]) -> Vec<u8> {
    let mut v = vec![];
    v.extend(40u32.to_le_bytes()); // BITMAPINFOHEADER
    v.extend((s as i32).to_le_bytes());
    v.extend((s as i32 * 2).to_le_bytes()); // altura dobrada: cor + máscara
    v.extend(1u16.to_le_bytes());
    v.extend(32u16.to_le_bytes());
    v.extend([0u8; 24]); // sem compressão, resto zerado
    for y in (0..s).rev() {
        for x in 0..s {
            let i = ((y * s + x) * 4) as usize;
            v.extend([rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]); // BGRA
        }
    }
    // máscara AND de 1 bit (toda zero: a transparência vem do alfa), linhas de 4 bytes
    let row = s.div_ceil(32) * 4;
    v.extend(std::iter::repeat_n(0u8, (row * s) as usize));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_transparent_corners_and_opaque_center() {
        let s = 64;
        let px = icon_rgba(s);
        assert_eq!(px.len(), (s * s * 4) as usize);
        assert_eq!(px[3], 0, "canto transparente");
        let mid = ((s / 2 * s + s / 2) * 4 + 3) as usize;
        assert_eq!(px[mid], 255, "centro opaco");
    }

    /// O instalador usa `installer/devvo.ico`; ele tem de ser o mesmo desenho.
    /// Se o desenho mudar: `DEVVO_WRITE_ICON=1 cargo test --lib icon` regrava o arquivo.
    #[test]
    fn installer_icon_is_up_to_date() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/installer/devvo.ico");
        let fresh = ico_bytes(&ICO_SIZES);
        if std::env::var_os("DEVVO_WRITE_ICON").is_some() {
            std::fs::write(path, &fresh).unwrap();
        }
        let saved = std::fs::read(path).expect("installer/devvo.ico não existe");
        assert!(saved == fresh, "installer/devvo.ico desatualizado: rode DEVVO_WRITE_ICON=1 cargo test --lib icon");
    }

    #[test]
    fn ico_header_and_directory() {
        let ico = ico_bytes(&[16, 256]);
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(ico[6], 16);
        assert_eq!(ico[6 + 16], 0, "256 px é gravado como 0");
        let size16 = u32::from_le_bytes(ico[14..18].try_into().unwrap());
        assert_eq!(size16, 40 + 16 * 16 * 4 + 4 * 16);
    }
}
