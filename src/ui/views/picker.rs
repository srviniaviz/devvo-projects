//! Seletor com busca aproximada (estilo paleta de comandos), reaproveitado
//! pela troca de projeto (Ctrl+P) e pela troca de branch (Ctrl+Shift+B).

use crate::domain::fuzzy;
use crate::ui::prelude::*;

#[derive(Default)]
pub(crate) struct PickerState {
    pub open: bool,
    pub query: String,
    pub cursor: usize,
    /// Ranking da última consulta: (consulta, nº de itens, índices). Evita
    /// reordenar dezenas de milhares de arquivos a cada quadro.
    cache: Option<(String, usize, Arc<Vec<usize>>)>,
}

impl PickerState {
    pub fn open() -> Self {
        Self { open: true, ..Default::default() }
    }
}

pub(crate) struct PickItem {
    pub title: String,
    pub mono: bool,
    /// Destacado (ex.: projeto ou branch atual).
    pub current: bool,
    pub meta: String,
    pub badge: Option<(String, Color32)>,
}

/// Desenha o seletor se aberto. Retorna o índice escolhido em `items`.
pub(crate) fn picker(
    ctx: &egui::Context,
    id: &str,
    state: &mut PickerState,
    placeholder: &str,
    items: &[PickItem],
) -> Option<usize> {
    if !state.open {
        return None;
    }
    let hits = match &state.cache {
        Some((q, n, h)) if *q == state.query && *n == items.len() => h.clone(),
        _ => {
            let mut h = fuzzy::rank(&state.query, items.iter().map(|i| i.title.as_str()));
            h.truncate(300);
            let h = Arc::new(h);
            state.cache = Some((state.query.clone(), items.len(), h.clone()));
            h
        }
    };
    let (up, down, enter, esc) = ctx.input_mut(|i| {
        let none = egui::Modifiers::NONE;
        (
            i.consume_key(none, Key::ArrowUp),
            i.consume_key(none, Key::ArrowDown),
            i.consume_key(none, Key::Enter),
            i.consume_key(none, Key::Escape),
        )
    });
    let n = hits.len();
    if n > 0 {
        if down {
            state.cursor = (state.cursor + 1) % n;
        }
        if up {
            state.cursor = (state.cursor + n - 1) % n;
        }
    }
    state.cursor = state.cursor.min(n.saturating_sub(1));
    let mut pick = enter.then(|| hits.get(state.cursor).copied()).flatten();

    let width = 540.0_f32.min(ctx.content_rect().width() - 40.0);
    let modal = egui::Modal::new(egui::Id::unique(id))
        .frame(
            egui::Frame::new()
                .fill(RAISED)
                .stroke(Stroke::new(1.0, Color32::from_rgb(0x30, 0x30, 0x30)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(8)),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            let r = ui.add(
                egui::TextEdit::singleline(&mut state.query)
                    .hint_text(placeholder)
                    .font(ui_font(15.0))
                    .frame(egui::Frame::new().inner_margin(Margin::symmetric(10, 8)))
                    .desired_width(f32::INFINITY),
            );
            r.request_focus();
            if r.changed() {
                state.cursor = 0;
            }
            ui.add_space(4.0);
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));
            ui.add_space(4.0);
            if hits.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("  nada encontrado").color(FAINT));
                ui.add_space(6.0);
            }
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                for (row, &i) in hits.iter().enumerate() {
                    if picker_row(ui, &items[i], row == state.cursor).clicked() {
                        pick = Some(i);
                    }
                }
            });
            ui.add_space(2.0);
            ui.label(RichText::new("  ↑↓ navegar · Enter escolher · Esc fechar").color(FAINT).small());
        });
    if pick.is_some() || esc || modal.should_close() {
        state.open = false;
    }
    pick
}

fn picker_row(ui: &mut Ui, item: &PickItem, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    if selected || resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), if selected { SELECTED } else { HOVER });
    }
    if selected {
        ui.scroll_to_rect(rect, None);
    }
    let p = ui.painter();
    let cy = rect.center().y;
    let mut x = rect.left() + 12.0;
    if item.current {
        p.circle_filled(pos2(x + 3.0, cy), 3.5, ACCENT);
    }
    x += 14.0;
    let font = if item.mono { mono(13.0) } else { strong(13.5) };
    let tr = p.text(pos2(x, cy), Align2::LEFT_CENTER, &item.title, font, TEXT);
    if let Some((text, color)) = &item.badge {
        let g = p.layout_no_wrap(text.clone(), ui_font(11.0), *color);
        let br = Rect::from_min_size(pos2(tr.right() + 10.0, cy - 9.0), vec2(g.size().x + 12.0, 18.0));
        p.rect_stroke(br, CornerRadius::same(9), Stroke::new(1.0, color.gamma_multiply(0.6)), StrokeKind::Inside);
        p.galley(pos2(br.left() + 6.0, cy - g.size().y / 2.0), g, *color);
    }
    p.text(pos2(rect.right() - 12.0, cy), Align2::RIGHT_CENTER, &item.meta, mono(11.5), MUTED);
    resp
}
