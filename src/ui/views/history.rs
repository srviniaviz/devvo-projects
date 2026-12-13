//! Aba Histórico: últimos commits.

use crate::ui::prelude::*;

impl App {
    pub(crate) fn history_tab(&mut self, ui: &mut Ui, project: &Project) {
        let Some(res) = self.logs.get(&project.path).cloned() else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.add(egui::Spinner::new()));
            return;
        };
        let list = match res {
            Ok(l) => l,
            Err(e) => {
                ui.label(RichText::new(e).color(DELETED));
                return;
            }
        };
        if list.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| ui.label(RichText::new("Nenhum commit ainda").color(MUTED)));
            return;
        }
        let row_h = 30.0;
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, row_h, list.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for c in &list[range] {
                let w = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
                let rect = rect.shrink2(vec2(10.0, 0.0));
                let p = ui.painter_at(rect);
                if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(3), HOVER);
                }
                let cy = rect.center().y;
                let mut x = rect.left() + 10.0;
                // trilho
                p.line_segment([pos2(x + 3.0, rect.top()), pos2(x + 3.0, rect.bottom())], Stroke::new(1.0, LINE));
                let head = c.refs.contains("HEAD");
                p.circle_filled(pos2(x + 3.0, cy), if head { 4.5 } else { 3.0 }, if head { ACCENT } else { MUTED });
                x += 18.0;
                let g = p.layout_no_wrap(c.short.clone(), mono(12.0), ACCENT);
                p.galley(pos2(x, cy - g.size().y / 2.0), g, ACCENT);
                x += 70.0;
                for r in c.refs.split(", ").filter(|r| !r.is_empty()) {
                    let r = r.replace("HEAD -> ", "");
                    let tag = r.starts_with("tag: ");
                    let color = if tag {
                        MODIFIED
                    } else if r.contains('/') {
                        UNTRACKED
                    } else {
                        ADDED
                    };
                    let g = p.layout_no_wrap(r.replace("tag: ", "◆ "), mono(11.0), color);
                    let pr = Rect::from_min_size(pos2(x, cy - 9.0), vec2(g.size().x + 12.0, 18.0));
                    p.rect_stroke(
                        pr,
                        CornerRadius::same(3),
                        Stroke::new(1.0, color.gamma_multiply(0.5)),
                        StrokeKind::Inside,
                    );
                    p.galley(pos2(x + 6.0, cy - g.size().y / 2.0), g, color);
                    x += pr.width() + 6.0;
                }
                let meta = format!("{}  ·  {}", c.author, time::ago(c.time));
                let mg = p.layout_no_wrap(meta, ui_font(12.0), MUTED);
                let mx = rect.right() - mg.size().x - 10.0;
                let sg = elided(&p, &c.subject, ui_font(13.5), TEXT, (mx - x - 16.0).max(40.0));
                p.galley(pos2(x + 2.0, cy - sg.size().y / 2.0), sg, TEXT);
                p.galley(pos2(mx, cy - mg.size().y / 2.0), mg, MUTED);

                resp.context_menu(|ui| {
                    if ui.button("Copiar hash").clicked() {
                        ui.ctx().copy_text(c.short.clone());
                        ui.close();
                    }
                    if ui.button("Copiar mensagem").clicked() {
                        ui.ctx().copy_text(c.subject.clone());
                        ui.close();
                    }
                });
            }
        });
    }
}
