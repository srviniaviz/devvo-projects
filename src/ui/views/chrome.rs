//! Barra de status, diálogo de confirmação e configurações.

use crate::ui::prelude::*;

impl App {
    pub(crate) fn statusbar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            if let Some(b) = &self.busy {
                ui.add(egui::Spinner::new().size(12.0).color(ACCENT));
                ui.label(RichText::new(b).color(MUTED).small());
            } else if let Some(t) = &self.toast {
                let age = t.at.elapsed().as_secs_f32();
                let limit = if t.error { 12.0 } else { 5.0 };
                if age < limit {
                    let c = if t.error { DELETED } else { ADDED };
                    let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, c);
                    let text = t.text.lines().next().unwrap_or("").to_string();
                    ui.label(RichText::new(text).color(if t.error { c } else { MUTED }).small())
                        .on_hover_text(t.text.clone());
                } else {
                    self.toast = None;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(rel) = &self.tools.update.available {
                    let label = format!("v{} disponível", rel.version);
                    if pill(ui, &label, BG, ADDED).on_hover_text("Ver novidades e atualizar").clicked() {
                        self.tools.update.dialog = true;
                    }
                    ui.add_space(8.0);
                }
                let n = self.cfg.projects.len();
                let dirty = self.statuses.values().filter(|s| matches!(s, Ok(s) if !s.files.is_empty())).count();
                let t = self.terms.total();
                let terms = if t > 0 { format!(" · {t} terminal(is) ativo(s)") } else { String::new() };
                ui.label(RichText::new(format!("{n} projetos · {dirty} com alterações{terms}")).color(FAINT).small());
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Label::new(RichText::new("Ctrl+P trocar projeto").color(FAINT).small())
                            .sense(Sense::click()),
                    )
                    .clicked()
                {
                    self.open_switcher();
                }
            });
        });
    }

    pub(crate) fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.confirm else { return };
        let mut close = false;
        let mut go = None;
        let m = egui::Modal::new(egui::Id::unique("confirm")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(&c.title).font(strong(16.0)).color(TEXT));
            ui.add_space(6.0);
            ui.label(RichText::new(&c.body).color(MUTED));
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new(&c.yes).color(Color32::WHITE)).fill(DELETED)).clicked() {
                    go = Some(c.op.clone());
                }
                if ui.button("Cancelar").clicked() {
                    close = true;
                }
            });
        });
        if m.should_close() {
            close = true;
        }
        if let Some(op) = go {
            self.confirm = None;
            match op {
                Confirmed::Git(op) => self.run_op(op),
                Confirmed::Docker(a) => self.docker_action(a),
                Confirmed::Android(a) => self.android_action(a),
                Confirmed::Trash(p) => self.trash(p),
            }
        } else if close {
            self.confirm = None;
        }
    }

    pub(crate) fn settings(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        let mut changed = false;
        egui::Window::new("Configurações")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Grid::new("settings").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                    ui.label(RichText::new("Terminal").color(MUTED));
                    egui::ComboBox::from_id_salt("shell").selected_text(self.cfg.shell.label()).show_ui(ui, |ui| {
                        for s in Shell::ALL {
                            changed |= ui.selectable_value(&mut self.cfg.shell, s, s.label()).changed();
                        }
                    });
                    ui.end_row();
                    ui.label(RichText::new("Editor").color(MUTED));
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut self.cfg.editor).font(mono(12.5)).hint_text("code"))
                        .on_hover_text("Comando usado para abrir arquivos/pastas: code, cursor, zed, notepad…")
                        .changed();
                    ui.end_row();
                    ui.label(RichText::new("Agente de IA").color(MUTED));
                    egui::ComboBox::from_id_salt("agent")
                        .selected_text(self.cfg.agent.label())
                        .show_ui(ui, |ui| {
                            for a in crate::domain::agents::Agent::ALL {
                                let ok = self.tools.agents.contains(&a);
                                let label =
                                    if ok { a.label().to_string() } else { format!("{} (não instalado)", a.label()) };
                                changed |= ui.selectable_value(&mut self.cfg.agent, a, label).changed();
                            }
                        })
                        .response
                        .on_hover_text("Usado para gerar mensagens de commit e no atalho Ctrl+Shift+I");
                    ui.end_row();
                    ui.label(RichText::new("Comando rápido").color(MUTED));
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut self.cfg.quick_command)
                                .font(mono(12.5))
                                .hint_text("claude"),
                        )
                        .on_hover_text("Aparece no menu ▾ do terminal: abre um terminal já rodando esse comando")
                        .changed();
                    ui.end_row();
                });
                ui.add_space(12.0);
                ui.label(RichText::new("ATUALIZAÇÕES").font(strong(10.5)).color(FAINT).extra_letter_spacing(0.8));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("devvo {}", crate::platform::update::CURRENT)).font(mono(12.5)));
                    let u = &self.tools.update;
                    if u.checking {
                        ui.add(egui::Spinner::new().size(12.0));
                    } else if let Some(r) = &u.available {
                        if ui.button(format!("Atualizar para {}", r.version)).clicked() {
                            self.tools.update.dialog = true;
                        }
                    } else if ui.button("Verificar agora").clicked() {
                        self.check_update(true);
                    }
                });
                changed |= ui.checkbox(&mut self.cfg.auto_update, "Procurar novas versões automaticamente").changed();
                ui.add_space(12.0);
                ui.label(RichText::new("GITHUB").font(strong(10.5)).color(FAINT).extra_letter_spacing(0.8));
                ui.add_space(4.0);
                self.github_status_line(ui);
                self.token_form(ui);
                let mut notify = self.cfg.github_notify;
                if ui.checkbox(&mut notify, "Avisar no Windows quando chegar notificação do GitHub").changed() {
                    self.set_github_notify(notify);
                }
                ui.label(
                    RichText::new("Sem token salvo, o devvo usa o login do GitHub CLI (gh auth login).")
                        .color(FAINT)
                        .small(),
                );
                ui.add_space(12.0);
                ui.label(RichText::new("ATALHOS").font(strong(10.5)).color(FAINT).extra_letter_spacing(0.8));
                ui.add_space(4.0);
                egui::Grid::new("shortcuts").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                    let mut seen = Vec::new();
                    for (cmd, _, label) in crate::ui::commands::BINDINGS {
                        if seen.contains(cmd) {
                            continue;
                        }
                        seen.push(*cmd);
                        ui.label(RichText::new(*label).color(MUTED));
                        ui.label(RichText::new(crate::ui::commands::all_hints(*cmd)).font(mono(12.0)).color(TEXT));
                        ui.end_row();
                    }
                });
            });
        if changed {
            self.cfg.save();
        }
        self.settings_open = open;
    }
}
