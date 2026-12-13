//! Diálogo de atualização: novidades da versão, download e instalação.

use std::sync::atomic::Ordering;

use crate::platform::update;
use crate::ui::prelude::*;

impl App {
    pub(crate) fn update_dialog(&mut self, ctx: &egui::Context) {
        if !self.tools.update.dialog {
            return;
        }
        let Some(rel) = self.tools.update.available.clone() else {
            self.tools.update.dialog = false;
            return;
        };
        let installed = update::installed();
        let mut close = false;
        let mut go = false;
        let modal = egui::Modal::new(egui::Id::unique("update")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                let tex = ui.ctx().load_texture(
                    "devvo-icon",
                    egui::ColorImage::from_rgba_unmultiplied([64, 64], &crate::platform::icon_art::icon_rgba(64)),
                    egui::TextureOptions::LINEAR,
                );
                ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("devvo {} disponível", rel.version)).font(strong(17.0)).color(TEXT));
                    ui.label(RichText::new(format!("você está na {}", update::CURRENT)).color(MUTED).small());
                });
            });
            ui.add_space(10.0);
            egui::Frame::new().fill(BG).corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(10)).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        let notes = if rel.notes.is_empty() { "Sem notas para esta versão." } else { &rel.notes };
                        for line in notes.lines() {
                            let t = line.trim_start_matches('#').trim();
                            let rt = if line.starts_with('#') {
                                RichText::new(t).font(strong(13.5)).color(TEXT)
                            } else {
                                RichText::new(line.replacen("- ", "•  ", 1)).color(MUTED)
                            };
                            ui.label(rt);
                        }
                    });
                },
            );
            ui.add_space(10.0);
            if let Some(e) = &self.tools.update.error {
                ui.label(RichText::new(e).color(DELETED));
                ui.add_space(6.0);
            }
            if let Some(p) = &self.tools.update.downloading {
                let done = p.load(Ordering::Relaxed) as f32;
                let total = rel.installer.as_ref().map_or(0, |a| a.size).max(1) as f32;
                ui.add(egui::ProgressBar::new((done / total).min(1.0)).text("baixando…").desired_height(8.0));
                ui.add_space(4.0);
                ui.label(RichText::new("O devvo vai fechar e abrir de novo na versão nova.").color(FAINT).small());
                return;
            }
            if !installed {
                ui.label(
                    RichText::new("Esta é uma cópia portátil: a atualização abre a página da release para baixar.")
                        .color(FAINT)
                        .small(),
                );
                ui.add_space(6.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if installed { "Atualizar e reiniciar" } else { "Abrir página da release" };
                if accent_button(ui, label).clicked() {
                    go = true;
                }
                if ui.button("Depois").clicked() {
                    close = true;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if ui.link(RichText::new("ver no GitHub").small()).clicked() {
                        let r = process::open_url(&rel.page);
                        self.sys(r);
                    }
                });
            });
        });
        let downloading = self.tools.update.downloading.is_some();
        if go {
            self.apply_update();
            if !installed {
                close = true;
            }
        }
        if (close || modal.should_close()) && !downloading {
            self.tools.update.dialog = false;
            self.tools.update.error = None;
        }
    }
}
