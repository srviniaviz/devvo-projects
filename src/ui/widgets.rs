//! Widgets próprios desenhados com o painter (linhas, botões, ícones, visualizador de código).

use crate::ui::prelude::*;

pub(crate) fn ui_font(size: f32) -> FontId {
    crate::ui::theme::ui(size)
}

pub(crate) fn elided(p: &Painter, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap.max_width = max_w.max(10.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    p.layout_job(job)
}

/// Botão quadrado só com ícone desenhado; fundo no hover.
pub(crate) fn icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let hot = resp.hovered();
    if hot {
        ui.painter().rect_filled(rect, CornerRadius::same(5), HOVER);
    }
    paint_icon(ui.painter(), icon, rect.center(), if hot { TEXT } else { MUTED });
    resp.on_hover_text(tip)
}

/// Ícone pequeno (escala 0.75) para listas e abas.
pub(crate) fn small_icon_button(ui: &mut Ui, rect: Rect, id: egui::Id, icon: Icon, tip: &str) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let hot = resp.hovered();
    if hot {
        ui.painter().rect_filled(rect, CornerRadius::same(4), ACCENT_DIM);
    }
    paint_icon_scaled(ui.painter(), icon, rect.center(), if hot { TEXT } else { MUTED }, 0.8);
    resp.on_hover_text(tip)
}

pub(crate) fn accent_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::from_rgb(0x0b, 0x0b, 0x0b)).font(strong(13.0)))
            .fill(ACCENT),
    )
}

#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Terminal,
    Folder,
    Code,
    Fetch,
    Pull,
    Push,
    Plus,
    Close,
    Refresh,
    Gear,
    Collapse,
    Play,
    Stop,
    Spark,
    Search,
    Bell,
    Container,
    Android,
    ChevronRight,
    ChevronDown,
    Trash,
    Pencil,
}

/// Ícones desenhados com traços: nítidos em qualquer escala e sem depender de fonte.
pub(crate) fn paint_icon(p: &Painter, icon: Icon, c: egui::Pos2, color: Color32) {
    paint_icon_scaled(p, icon, c, color, 1.0)
}

pub(crate) fn paint_icon_scaled(p: &Painter, icon: Icon, c: egui::Pos2, color: Color32, k: f32) {
    let s = Stroke::new(1.4, color);
    let pt = |x: f32, y: f32| pos2(c.x + x * k, c.y + y * k);
    let line = |pts: &[(f32, f32)]| egui::Shape::line(pts.iter().map(|&(x, y)| pt(x, y)).collect(), s);
    let arc = |r: f32, a0: f32, a1: f32| -> Vec<egui::Pos2> {
        (0..=24).map(|i| a0 + (a1 - a0) * i as f32 / 24.0).map(|a| pt(r * a.cos(), r * a.sin())).collect()
    };
    match icon {
        Icon::Terminal => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(14.0, 12.0) * k),
                CornerRadius::same(2),
                s,
                StrokeKind::Middle,
            );
            p.line_segment([pt(-4.0, -2.5), pt(-1.5, 0.0)], s);
            p.line_segment([pt(-1.5, 0.0), pt(-4.0, 2.5)], s);
            p.line_segment([pt(0.5, 2.5), pt(4.0, 2.5)], s);
        }
        Icon::Folder => {
            let pts = vec![
                pt(-7.0, -5.0),
                pt(-2.5, -5.0),
                pt(-1.0, -3.0),
                pt(7.0, -3.0),
                pt(7.0, 5.0),
                pt(-7.0, 5.0),
                pt(-7.0, -5.0),
            ];
            p.add(egui::Shape::line(pts, s));
        }
        Icon::Code => {
            p.add(egui::Shape::line(vec![pt(-3.5, -4.0), pt(-7.0, 0.0), pt(-3.5, 4.0)], s));
            p.add(egui::Shape::line(vec![pt(3.5, -4.0), pt(7.0, 0.0), pt(3.5, 4.0)], s));
            p.line_segment([pt(1.2, -5.5), pt(-1.2, 5.5)], s);
        }
        Icon::Fetch => {
            // arco de ~300° com ponta de seta
            let r = 5.5;
            let pts: Vec<_> = (0..=20)
                .map(|i| {
                    let a = -1.2 + i as f32 / 20.0 * 5.2;
                    pt(r * a.cos(), r * a.sin())
                })
                .collect();
            let end = *pts.last().unwrap();
            p.add(egui::Shape::line(pts, s));
            p.line_segment([end, end + vec2(0.5, -3.5) * k], s);
            p.line_segment([end, end + vec2(3.3, 0.8) * k], s);
        }
        Icon::Pull => {
            p.line_segment([pt(0.0, -6.0), pt(0.0, 3.0)], s);
            p.add(egui::Shape::line(vec![pt(-3.5, -0.5), pt(0.0, 3.0), pt(3.5, -0.5)], s));
            p.line_segment([pt(-6.0, 6.0), pt(6.0, 6.0)], s);
        }
        Icon::Push => {
            p.line_segment([pt(0.0, 3.0), pt(0.0, -6.0)], s);
            p.add(egui::Shape::line(vec![pt(-3.5, -2.5), pt(0.0, -6.0), pt(3.5, -2.5)], s));
            p.line_segment([pt(-6.0, 6.0), pt(6.0, 6.0)], s);
        }
        Icon::Plus => {
            p.line_segment([pt(-5.0, 0.0), pt(5.0, 0.0)], s);
            p.line_segment([pt(0.0, -5.0), pt(0.0, 5.0)], s);
        }
        Icon::Close => {
            p.line_segment([pt(-4.0, -4.0), pt(4.0, 4.0)], s);
            p.line_segment([pt(4.0, -4.0), pt(-4.0, 4.0)], s);
        }
        Icon::Refresh => {
            let pts = arc(5.5, -0.9, 4.1);
            let end = *pts.last().unwrap();
            p.add(egui::Shape::line(pts, s));
            // ponta de seta tangente ao fim do arco
            p.add(egui::Shape::line(vec![end + vec2(-3.2, -0.6) * k, end, end + vec2(-0.2, -3.3) * k], s));
        }
        Icon::Gear => {
            p.circle_stroke(c, 2.2 * k, s);
            let teeth = 8;
            let pts: Vec<_> = (0..=teeth * 4)
                .map(|i| {
                    let a = i as f32 / (teeth * 4) as f32 * std::f32::consts::TAU;
                    let r = if (i % 4) < 2 { 6.2 } else { 4.6 };
                    pt(r * a.cos(), r * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, s));
        }
        Icon::Collapse => {
            p.add(line(&[(-4.5, -6.0), (0.0, -2.0), (4.5, -6.0)]));
            p.add(line(&[(-4.5, 6.0), (0.0, 2.0), (4.5, 6.0)]));
        }
        Icon::Play => {
            let pts = vec![pt(-3.5, -5.5), pt(5.5, 0.0), pt(-3.5, 5.5)];
            p.add(egui::Shape::convex_polygon(pts, color.gamma_multiply(0.18), s));
        }
        Icon::Stop => {
            p.rect(
                Rect::from_center_size(c, vec2(9.0, 9.0) * k),
                CornerRadius::same(2),
                color.gamma_multiply(0.18),
                s,
                StrokeKind::Middle,
            );
        }
        Icon::Spark => {
            // estrela de 4 pontas com lados côncavos + brilho pequeno
            let star = |cx: f32, cy: f32, r: f32| -> Vec<egui::Pos2> {
                let q = r * 0.28;
                vec![
                    pt(cx, cy - r),
                    pt(cx + q, cy - q),
                    pt(cx + r, cy),
                    pt(cx + q, cy + q),
                    pt(cx, cy + r),
                    pt(cx - q, cy + q),
                    pt(cx - r, cy),
                    pt(cx - q, cy - q),
                    pt(cx, cy - r),
                ]
            };
            p.add(egui::Shape::line(star(-1.0, 1.0, 6.0), s));
            p.add(egui::Shape::line(star(5.0, -5.0, 2.6), Stroke::new(1.2, color)));
        }
        Icon::Search => {
            p.circle_stroke(pt(-1.5, -1.5), 4.5 * k, s);
            p.line_segment([pt(1.8, 1.8), pt(6.0, 6.0)], Stroke::new(1.8, color));
        }
        Icon::Bell => {
            let mut pts = arc(4.5, std::f32::consts::PI, std::f32::consts::TAU);
            for v in &mut pts {
                v.y -= 1.5 * k;
            }
            let mut body = vec![pt(-6.0, 4.0), pt(-4.5, 2.5)];
            body.push(pt(-4.5, -1.5));
            body.extend(pts);
            body.extend([pt(4.5, 2.5), pt(6.0, 4.0), pt(-6.0, 4.0)]);
            p.add(egui::Shape::line(body, s));
            p.line_segment([pt(-1.6, 6.3), pt(1.6, 6.3)], s);
        }
        Icon::Container => {
            // caixa isométrica (container)
            p.add(line(&[(0.0, -6.5), (6.0, -3.2), (6.0, 3.2), (0.0, 6.5), (-6.0, 3.2), (-6.0, -3.2), (0.0, -6.5)]));
            p.add(line(&[(-6.0, -3.2), (0.0, 0.1), (6.0, -3.2)]));
            p.line_segment([pt(0.0, 0.1), pt(0.0, 6.5)], s);
        }
        Icon::Android => {
            // cabeça do robô: semicírculo, antenas e olhos
            let mut head = arc(6.0, std::f32::consts::PI, std::f32::consts::TAU);
            for v in &mut head {
                v.y += 3.0 * k;
            }
            head.push(head[0]);
            p.add(egui::Shape::line(head, s));
            p.line_segment([pt(-3.2, -2.0), pt(-5.0, -5.5)], s);
            p.line_segment([pt(3.2, -2.0), pt(5.0, -5.5)], s);
            p.circle_filled(pt(-2.3, 0.6), 0.9 * k, color);
            p.circle_filled(pt(2.3, 0.6), 0.9 * k, color);
        }
        Icon::ChevronRight => {
            p.add(line(&[(-1.5, -4.0), (2.5, 0.0), (-1.5, 4.0)]));
        }
        Icon::ChevronDown => {
            p.add(line(&[(-4.0, -1.5), (0.0, 2.5), (4.0, -1.5)]));
        }
        Icon::Trash => {
            p.line_segment([pt(-6.0, -4.0), pt(6.0, -4.0)], s);
            p.add(line(&[(-2.0, -4.0), (-2.0, -6.0), (2.0, -6.0), (2.0, -4.0)]));
            p.add(line(&[(-4.5, -4.0), (-3.6, 6.0), (3.6, 6.0), (4.5, -4.0)]));
            p.line_segment([pt(-1.2, -1.5), pt(-1.0, 3.5)], s);
            p.line_segment([pt(1.2, -1.5), pt(1.0, 3.5)], s);
        }
        Icon::Pencil => {
            p.add(line(&[(-5.5, 5.5), (-5.0, 2.5), (3.0, -5.5), (5.5, -3.0), (-2.5, 5.0), (-5.5, 5.5)]));
            p.line_segment([pt(1.0, -3.5), pt(3.5, -1.0)], s);
        }
    }
}

/// Botão sem moldura: ícone + rótulo, fundo só no hover. `badge` mostra um contador.
pub(crate) fn ghost_button(ui: &mut Ui, icon: Icon, text: &str, badge: Option<String>) -> Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), ui_font(13.0), TEXT);
    let bg = badge.map(|b| ui.painter().layout_no_wrap(b, strong(11.0), BG));
    let badge_w = bg.as_ref().map(|b| b.size().x + 14.0).unwrap_or(0.0);
    let (rect, resp) =
        ui.allocate_exact_size(vec2(10.0 + 16.0 + 7.0 + g.size().x + badge_w + 11.0, 30.0), Sense::click());
    let p = ui.painter();
    let hot = resp.hovered();
    if hot {
        p.rect_filled(rect, CornerRadius::same(6), HOVER);
    }
    let color = if hot { TEXT } else { Color32::from_rgb(0xa6, 0xa6, 0xa6) };
    let cy = rect.center().y;
    paint_icon(p, icon, pos2(rect.left() + 18.0, cy), color);
    let tx = rect.left() + 33.0;
    let tw = g.size().x;
    p.galley(pos2(tx, cy - g.size().y / 2.0), g, color);
    if let Some(b) = bg {
        let br = Rect::from_min_size(pos2(tx + tw + 7.0, cy - 8.0), vec2(b.size().x + 9.0, 16.0));
        p.rect_filled(br, CornerRadius::same(8), TEXT);
        p.galley(pos2(br.left() + 4.5, cy - b.size().y / 2.0), b, BG);
    }
    resp
}

pub(crate) fn chevron_button(ui: &mut Ui) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 30.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), HOVER);
    }
    let c = rect.center();
    let color = if resp.hovered() { TEXT } else { MUTED };
    p.add(egui::Shape::line(
        vec![c + vec2(-3.5, -1.5), c + vec2(0.0, 2.0), c + vec2(3.5, -1.5)],
        Stroke::new(1.4, color),
    ));
    resp
}

pub(crate) fn vsep(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(13.0, 30.0), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range().shrink(7.0), Stroke::new(1.0, LINE));
}

pub(crate) fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), mono(12.0), fg);
    let size = vec2(g.size().x + 14.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.hovered() { bg.gamma_multiply(1.4) } else { bg };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    ui.painter().galley(pos2(rect.left() + 7.0, rect.center().y - g.size().y / 2.0), g, fg);
    resp
}

pub(crate) fn tab_button(ui: &mut Ui, label: &str, count: Option<String>, active: bool) -> Response {
    let font = if active { strong(13.5) } else { ui_font(13.5) };
    let color = if active { TEXT } else { MUTED };
    let g = ui.painter().layout_no_wrap(label.to_string(), font, color);
    let cg = count.map(|c| ui.painter().layout_no_wrap(c, mono(11.0), if active { ACCENT } else { FAINT }));
    let extra = cg.as_ref().map(|c| c.size().x + 8.0).unwrap_or(0.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + extra + 24.0, 36.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() && !active {
        p.rect_filled(rect.shrink2(vec2(2.0, 5.0)), CornerRadius::same(4), HOVER);
    }
    let x = rect.left() + 12.0;
    p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g.clone(), color);
    if let Some(cg) = cg {
        p.galley(pos2(x + g.size().x + 7.0, rect.center().y - cg.size().y / 2.0 + 1.0), cg, ACCENT);
    }
    if active {
        p.rect_filled(
            Rect::from_min_max(pos2(rect.left() + 8.0, rect.bottom() - 2.0), pos2(rect.right() - 8.0, rect.bottom())),
            CornerRadius::same(1),
            ACCENT,
        );
    }
    resp
}

/// Cabeçalho de seção em versalete. Retorna true se a ação à direita foi clicada.
pub(crate) fn section_label(ui: &mut Ui, text: &str, action: Option<&str>) -> bool {
    let mut clicked = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new(text).font(strong(10.5)).color(FAINT).extra_letter_spacing(0.8));
        if let Some(a) = action {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                let r = ui.add(egui::Label::new(RichText::new(a).small().color(MUTED)).sense(Sense::click()));
                if r.hovered() {
                    ui.painter().hline(r.rect.x_range(), r.rect.bottom(), Stroke::new(1.0, MUTED));
                }
                clicked = r.clicked();
            });
        }
    });
    ui.add_space(2.0);
    clicked
}

/// Visualizador de código/diff virtualizado (só desenha as linhas visíveis).
pub(crate) fn code_view(ui: &mut Ui, lines: &[String], numbers: bool, conflict: bool) {
    let font = mono(12.5);
    let row_h = ui.fonts_mut(|f| f.row_height(&font)) + 3.0;
    let gutter = if numbers { (lines.len().max(1).ilog10() as f32 + 1.0) * 8.0 + 22.0 } else { 0.0 };

    // estado de conflito por linha (para colorir "nossa" x "deles")
    let mut zones = vec![0u8; if conflict { lines.len() } else { 0 }];
    if conflict {
        let mut z = 0u8;
        for (i, l) in lines.iter().enumerate() {
            if l.starts_with("<<<<<<<") {
                z = 1;
                zones[i] = 3;
                continue;
            } else if l.starts_with("=======") && z == 1 {
                z = 2;
                zones[i] = 3;
                continue;
            } else if l.starts_with(">>>>>>>") {
                z = 0;
                zones[i] = 3;
                continue;
            }
            zones[i] = z;
        }
    }

    egui::ScrollArea::both().auto_shrink(false).show_rows(ui, row_h, lines.len(), |ui, range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for i in range {
            let l = &lines[i];
            let (fg, bg) = if conflict {
                match zones[i] {
                    1 => (TEXT, Some(Color32::from_rgb(0x1d, 0x26, 0x1a))),
                    2 => (TEXT, Some(Color32::from_rgb(0x1a, 0x22, 0x2a))),
                    3 => (CONFLICT, Some(Color32::from_rgb(0x3a, 0x1c, 0x16))),
                    _ => (Color32::from_rgb(0xcc, 0xcc, 0xcc), None),
                }
            } else if numbers {
                (Color32::from_rgb(0xcc, 0xcc, 0xcc), None)
            } else if l.starts_with("+++") || l.starts_with("---") || l.starts_with("diff ") || l.starts_with("index ")
            {
                (FAINT, None)
            } else if l.starts_with('+') {
                (ADDED, Some(ADDED_BG))
            } else if l.starts_with('-') {
                (DELETED, Some(DELETED_BG))
            } else if l.starts_with("@@") {
                (UNTRACKED, Some(Color32::from_rgb(0x14, 0x17, 0x1b)))
            } else {
                (Color32::from_rgb(0xa8, 0xa8, 0xa8), None)
            };
            let g = ui.painter().layout_no_wrap(l.clone(), font.clone(), fg);
            let w = (g.size().x + gutter + 40.0).max(ui.available_width());
            let (rect, _) = ui.allocate_exact_size(vec2(w, row_h), Sense::hover());
            if let Some(bg) = bg {
                ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
            }
            if numbers {
                ui.painter().text(
                    pos2(rect.left() + gutter - 12.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    (i + 1).to_string(),
                    font.clone(),
                    FAINT,
                );
            }
            ui.painter().galley(pos2(rect.left() + gutter + 12.0, rect.center().y - g.size().y / 2.0), g, fg);
        }
    });
}

/// Ícone de arquivo: folha com canto dobrado e um traço colorido pelo tipo.
pub(crate) fn paint_file_icon(p: &Painter, name: &str, c: egui::Pos2, dim: bool) {
    let ext = name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    let tint = match ext.as_str() {
        "rs" => Color32::from_rgb(0xde, 0x8a, 0x5a),
        "ts" | "tsx" => Color32::from_rgb(0x4f, 0x9c, 0xe8),
        "js" | "jsx" | "mjs" | "cjs" => Color32::from_rgb(0xe8, 0xd0, 0x4f),
        "json" | "yaml" | "yml" | "toml" | "ini" | "env" => Color32::from_rgb(0xa8, 0x8c, 0xd8),
        "md" | "txt" => Color32::from_rgb(0x9a, 0xa4, 0xb0),
        "css" | "scss" | "html" => Color32::from_rgb(0xd8, 0x6a, 0x9a),
        "py" => Color32::from_rgb(0x5f, 0xa8, 0xd8),
        "go" => Color32::from_rgb(0x5a, 0xc8, 0xd8),
        "cs" | "java" | "kt" => Color32::from_rgb(0x8a, 0xc0, 0x6a),
        "lock" => FAINT,
        _ => MUTED,
    };
    let base = if dim { FAINT } else { Color32::from_rgb(0x8a, 0x8a, 0x8a) };
    let s = Stroke::new(1.1, base);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    p.add(egui::Shape::line(
        vec![pt(-3.8, -5.5), pt(1.5, -5.5), pt(4.0, -3.0), pt(4.0, 5.5), pt(-3.8, 5.5), pt(-3.8, -5.5)],
        s,
    ));
    p.add(egui::Shape::line(vec![pt(1.5, -5.5), pt(1.5, -3.0), pt(4.0, -3.0)], s));
    let t = if dim { tint.gamma_multiply(0.5) } else { tint };
    p.line_segment([pt(-2.0, 1.0), pt(2.2, 1.0)], Stroke::new(1.6, t));
    p.line_segment([pt(-2.0, 3.3), pt(0.8, 3.3)], Stroke::new(1.2, t.gamma_multiply(0.7)));
}
