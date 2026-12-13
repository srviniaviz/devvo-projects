//! Troca rápida de projeto (Ctrl+P): digite parte do nome, Enter abre.

use crate::domain::fuzzy;
use crate::ui::prelude::*;

#[derive(Default)]
pub(crate) struct Switcher {
    pub open: bool,
    pub query: String,
    pub cursor: usize,
}

impl App {
    pub(crate) fn open_switcher(&mut self) {
        self.switcher = Switcher { open: true, ..Default::default() };
    }

    pub(crate) fn switcher(&mut self, ctx: &egui::Context) {
        if !self.switcher.open {
            return;
        }
        let names: Vec<&str> = self.cfg.projects.iter().map(|p| p.name.as_str()).collect();
        let hits = fuzzy::rank(&self.switcher.query, names);
        let (up, down, enter, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, Key::Enter),
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
            )
        });
        let n = hits.len();
        if n > 0 {
            if down {
                self.switcher.cursor = (self.switcher.cursor + 1) % n;
            }
            if up {
                self.switcher.cursor = (self.switcher.cursor + n - 1) % n;
            }
        }
        self.switcher.cursor = self.switcher.cursor.min(n.saturating_sub(1));

        let mut pick = enter.then(|| hits.get(self.switcher.cursor).copied()).flatten();
        let mut close = esc;

        let screen = ctx.content_rect();
        let width = 520.0_f32.min(screen.width() - 40.0);
        let modal = egui::Modal::new(egui::Id::unique("switcher"))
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
                    egui::TextEdit::singleline(&mut self.switcher.query)
                        .hint_text("Ir para projeto…")
                        .font(ui_font(15.0))
                        .frame(egui::Frame::new().inner_margin(Margin::symmetric(10, 8)))
                        .desired_width(f32::INFINITY),
                );
                r.request_focus();
                if r.changed() {
                    self.switcher.cursor = 0;
                }
                ui.add_space(4.0);
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));
                ui.add_space(4.0);
                if hits.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("  nenhum projeto encontrado").color(FAINT));
                    ui.add_space(6.0);
                }
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for (row, &i) in hits.iter().enumerate() {
                        let p = &self.cfg.projects[i];
                        let st = self.statuses.get(&p.path);
                        let sel = row == self.switcher.cursor;
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                        if sel || resp.hovered() {
                            ui.painter().rect_filled(rect, CornerRadius::same(6), if sel { SELECTED } else { HOVER });
                        }
                        if sel {
                            ui.scroll_to_rect(rect, None);
                        }
                        let painter = ui.painter();
                        painter.text(
                            pos2(rect.left() + 12.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            &p.name,
                            strong(13.5),
                            TEXT,
                        );
                        let meta = match st {
                            Some(Ok(s)) if !s.files.is_empty() => format!("{}  ●{}", s.branch, s.changed()),
                            Some(Ok(s)) => s.branch.clone(),
                            _ => String::new(),
                        };
                        painter.text(
                            pos2(rect.right() - 12.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            meta,
                            mono(11.5),
                            MUTED,
                        );
                        if resp.clicked() {
                            pick = Some(i);
                        }
                    }
                });
                ui.add_space(2.0);
                ui.label(RichText::new("  ↑↓ navegar · Enter abrir · Esc fechar").color(FAINT).small());
            });
        if modal.should_close() {
            close = true;
        }
        if let Some(i) = pick {
            let path = self.cfg.projects[i].path.clone();
            self.switcher.open = false;
            self.select(path);
        } else if close {
            self.switcher.open = false;
        }
    }
}
