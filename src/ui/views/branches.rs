//! Aba Branches: locais e remotas, trocar, criar, excluir.

use crate::ui::prelude::*;

impl App {
    pub(crate) fn branches_tab(&mut self, ui: &mut Ui, project: &Project) {
        let Some(res) = self.branches.get(&project.path).cloned() else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.add(egui::Spinner::new()));
            return;
        };
        let list = match res {
            Ok(l) => l,
            Err(e) => {
                ui.add_space(20.0);
                ui.label(RichText::new(e).color(DELETED));
                return;
            }
        };
        egui::Frame::new().inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.branch_filter)
                        .hint_text("Filtrar branches")
                        .desired_width(220.0)
                        .margin(Margin::symmetric(8, 5)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let name = self.new_branch.trim().to_string();
                    let ok = !name.is_empty() && !name.contains(' ');
                    let b = ui.add_enabled(ok, egui::Button::new("Criar e trocar"));
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.new_branch)
                            .hint_text("nova-branch")
                            .font(mono(12.5))
                            .desired_width(200.0)
                            .margin(Margin::symmetric(8, 5)),
                    );
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if ok && (b.clicked() || enter) {
                        self.new_branch.clear();
                        self.run_op(Op::NewBranch(name));
                    }
                });
            });
        });

        let filter = self.branch_filter.to_lowercase();
        let visible = |b: &&Branch| filter.is_empty() || b.name.to_lowercase().contains(&filter);
        let local: Vec<&Branch> = list.iter().filter(|b| !b.remote).filter(visible).collect();
        let remote: Vec<&Branch> = list.iter().filter(|b| b.remote).filter(visible).collect();
        let local_names: HashSet<&str> = list.iter().filter(|b| !b.remote).map(|b| b.name.as_str()).collect();

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin::symmetric(10, 0)).show(ui, |ui| {
                section_label(ui, &format!("LOCAIS  {}", local.len()), None);
                for b in &local {
                    let resp = branch_row(ui, b, false);
                    if resp.double_clicked() && !b.current {
                        self.run_op(Op::Switch(b.name.clone()));
                    }
                    resp.context_menu(|ui| {
                        if ui.add_enabled(!b.current, egui::Button::new("Trocar para esta branch")).clicked() {
                            self.run_op(Op::Switch(b.name.clone()));
                            ui.close();
                        }
                        if ui.button("Copiar nome").clicked() {
                            ui.ctx().copy_text(b.name.clone());
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(!b.current, egui::Button::new(RichText::new("Excluir…").color(DELETED)))
                            .clicked()
                        {
                            self.confirm = Some(Confirm {
                                title: format!("Excluir a branch {}?", b.name),
                                body: "Usa `git branch -d`: o git recusa se ela tiver commits que não foram mesclados."
                                    .into(),
                                yes: "Excluir".into(),
                                op: Op::DeleteBranch(b.name.clone()),
                            });
                            ui.close();
                        }
                    });
                }
                ui.add_space(12.0);
                section_label(ui, &format!("REMOTAS  {}", remote.len()), None);
                for b in &remote {
                    let short = b.name.split_once('/').map(|x| x.1).unwrap_or(&b.name);
                    let has_local = local_names.contains(short);
                    let resp = branch_row(ui, b, has_local);
                    if resp.double_clicked() {
                        if has_local {
                            self.run_op(Op::Switch(short.to_string()));
                        } else {
                            self.run_op(Op::Track(b.name.clone()));
                        }
                    }
                    resp.context_menu(|ui| {
                        let label = if has_local { "Trocar para a local" } else { "Criar local e trocar" };
                        if ui.button(label).clicked() {
                            if has_local {
                                self.run_op(Op::Switch(short.to_string()));
                            } else {
                                self.run_op(Op::Track(b.name.clone()));
                            }
                            ui.close();
                        }
                        if ui.button("Copiar nome").clicked() {
                            ui.ctx().copy_text(b.name.clone());
                            ui.close();
                        }
                    });
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new("duplo clique troca de branch · botão direito para mais opções").color(FAINT).small(),
                );
                ui.add_space(12.0);
            });
        });
    }
}

fn branch_row(ui: &mut Ui, b: &Branch, dim: bool) -> Response {
    let h = 40.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let p = ui.painter_at(rect);
    if b.current {
        p.rect_filled(rect, CornerRadius::same(4), SELECTED);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(4), HOVER);
    }
    let x = rect.left() + 12.0;
    if b.current {
        p.circle_filled(pos2(x + 3.0, rect.top() + 13.0), 3.5, ACCENT);
    }
    let name_color = if b.current {
        ACCENT
    } else if dim {
        MUTED
    } else {
        TEXT
    };
    let ng = p.layout_no_wrap(b.name.clone(), mono(12.5), name_color);
    let nw = ng.size().x;
    p.galley(pos2(x + 14.0, rect.top() + 6.0), ng, name_color);

    // ahead/behind
    let mut tx = x + 14.0 + nw + 10.0;
    if !b.track.is_empty() {
        let t =
            b.track.replace("ahead ", "↑").replace("behind ", "↓").replace(", ", " ").replace("gone", "remota apagada");
        let c = if b.track.contains("gone") { DELETED } else { MODIFIED };
        let g = p.layout_no_wrap(t, mono(11.0), c);
        let w = g.size().x;
        p.galley(pos2(tx, rect.top() + 7.0), g, c);
        tx += w + 10.0;
    }
    if !b.upstream.is_empty() {
        let g = p.layout_no_wrap(format!("→ {}", b.upstream), mono(11.0), FAINT);
        p.galley(pos2(tx, rect.top() + 7.0), g, FAINT);
    }

    let tg = p.layout_no_wrap(time::ago(b.time), ui_font(12.0), MUTED);
    let tw = tg.size().x;
    p.galley(pos2(rect.right() - tw - 12.0, rect.top() + 6.0), tg, MUTED);
    let sg = elided(&p, &b.subject, ui_font(12.0), FAINT, rect.width() - 50.0);
    p.galley(pos2(x + 14.0, rect.top() + 22.0), sg, FAINT);
    resp
}
