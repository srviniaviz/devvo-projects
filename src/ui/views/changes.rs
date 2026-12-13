//! Aba Alterações: arquivos modificados, stage, diff, conflitos e commit.

use crate::ui::prelude::*;

impl App {
    pub(crate) fn changes_tab(&mut self, ui: &mut Ui, project: &Project, st: Option<&Status>) {
        let Some(st) = st else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.add(egui::Spinner::new()));
            return;
        };
        let st = st.clone();
        if st.files.is_empty() {
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Nada pendente").font(strong(16.0)).color(TEXT));
                ui.add_space(2.0);
                let tail = match (st.ahead, st.behind) {
                    (0, 0) => "Árvore de trabalho limpa.".to_string(),
                    (a, 0) => format!("Árvore limpa, {a} commit(s) para enviar."),
                    (0, b) => format!("Árvore limpa, {b} commit(s) para baixar."),
                    (a, b) => format!("Árvore limpa · ↑{a} ↓{b}"),
                };
                ui.label(RichText::new(tail).color(MUTED));
            });
            return;
        }

        egui::Panel::left("changes_list")
            .resizable(true)
            .default_size(360.0)
            .min_size(240.0)
            .max_size(600.0)
            .frame(egui::Frame::new().inner_margin(Margin { left: 10, right: 6, top: 8, bottom: 0 }))
            .show(ui, |ui| {
                egui::Panel::bottom("commit_box")
                    .frame(egui::Frame::new().inner_margin(Margin { left: 4, right: 4, top: 10, bottom: 12 }))
                    .show(ui, |ui| self.commit_box(ui, &st));
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let groups = [
                        (Area::Conflict, "CONFLITOS"),
                        (Area::Staged, "PREPARADOS"),
                        (Area::Unstaged, "MODIFICADOS"),
                        (Area::Untracked, "NÃO RASTREADOS"),
                    ];
                    for (area, title) in groups {
                        let files: Vec<&FileChange> = st.files.iter().filter(|f| f.area == area).collect();
                        if files.is_empty() {
                            continue;
                        }
                        let action = match area {
                            Area::Staged => Some("remover todos"),
                            Area::Unstaged | Area::Untracked => Some("preparar todos"),
                            Area::Conflict => None,
                        };
                        if section_label(ui, &format!("{title}  {}", files.len()), action) {
                            match area {
                                Area::Staged => self.run_op(Op::UnstageAll),
                                _ => self.run_op(Op::StageAll),
                            }
                        }
                        for f in files {
                            let sel = self.sel_change.as_ref().is_some_and(|s| s.path == f.path && s.area == f.area);
                            let (resp, hit) = change_row(ui, f, sel);
                            if let Some(op) = hit {
                                self.run_op(op);
                            } else if resp.clicked() {
                                self.sel_change = Some(f.clone());
                                self.diff = None;
                                self.request_diff(f);
                            }
                            if resp.double_clicked() {
                                let r = process::open_editor(&self.cfg.editor, &project.path.join(&f.path));
                                self.sys(r);
                            }
                            let full = project.path.join(&f.path);
                            resp.context_menu(|ui| {
                                if ui.button("Abrir no editor").clicked() {
                                    let r = process::open_editor(&self.cfg.editor, &full);
                                    self.sys(r);
                                    ui.close();
                                }
                                if ui.button("Mostrar no Explorer").clicked() {
                                    let r = process::reveal(&full);
                                    self.sys(r);
                                    ui.close();
                                }
                                if ui.button("Copiar caminho").clicked() {
                                    ui.ctx().copy_text(f.path.clone());
                                    ui.close();
                                }
                            });
                        }
                        ui.add_space(8.0);
                    }
                });
            });

        // diff
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x07, 0x07, 0x07))).show(
            ui,
            |ui| {
                let Some(f) = self.sel_change.clone() else {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Selecione um arquivo para ver o diff").color(FAINT))
                    });
                    return;
                };
                egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let code = if f.area == Area::Conflict { "!" } else { &f.code };
                        ui.label(RichText::new(code).font(mono(12.5)).color(status_color(&f.code)));
                        ui.label(RichText::new(&f.path).font(mono(12.5)).color(TEXT));
                        if f.area == Area::Conflict {
                            ui.label(RichText::new(git::conflict_label(&f.code)).color(CONFLICT).small());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let full = project.path.join(&f.path);
                            if ui.small_button("Editor").clicked() {
                                let r = process::open_editor(&self.cfg.editor, &full);
                                self.sys(r);
                            }
                            match f.area {
                                Area::Conflict => {
                                    if ui.small_button("Marcar resolvido").on_hover_text("git add").clicked() {
                                        self.run_op(Op::Resolve(f.path.clone()));
                                    }
                                    if ui.small_button("Usar a deles").on_hover_text("git checkout --theirs").clicked()
                                    {
                                        self.run_op(Op::Theirs(f.path.clone()));
                                    }
                                    if ui.small_button("Usar a nossa").on_hover_text("git checkout --ours").clicked() {
                                        self.run_op(Op::Ours(f.path.clone()));
                                    }
                                }
                                Area::Staged => {
                                    if ui.small_button("Remover do stage").clicked() {
                                        self.run_op(Op::Unstage(f.path.clone()));
                                    }
                                }
                                _ => {
                                    if ui.small_button("Preparar").clicked() {
                                        self.run_op(Op::Stage(f.path.clone()));
                                    }
                                }
                            }
                        });
                    });
                });
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));
                match &self.diff {
                    None => {
                        ui.add_space(20.0);
                        ui.vertical_centered(|ui| ui.add(egui::Spinner::new()));
                    }
                    Some((_, Err(e))) => {
                        ui.add_space(20.0);
                        ui.label(RichText::new(e).color(DELETED));
                    }
                    Some((_, Ok(lines))) => {
                        let lines = lines.clone();
                        code_view(ui, &lines, false, f.area == Area::Conflict);
                    }
                }
            },
        );
    }

    pub(crate) fn commit_box(&mut self, ui: &mut Ui, st: &Status) {
        let staged = st.count(Area::Staged);
        ui.painter().hline(ui.max_rect().x_range(), ui.max_rect().top(), Stroke::new(1.0, LINE));
        let resp = ui.add(
            egui::TextEdit::multiline(&mut self.commit_msg)
                .hint_text("Mensagem do commit")
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(8, 6)),
        );
        let ctrl_enter = resp.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
        // gerar a mensagem com o agente de IA escolhido
        let agent = self.cfg.agent;
        let installed = self.tools.agents.contains(&agent);
        ui.horizontal(|ui| {
            let busy = self.tools.generating_commit;
            let can = staged > 0 && installed && !busy;
            let label = if busy { "gerando…".to_string() } else { format!("Gerar com {}", agent.label()) };
            let tip = if !installed {
                format!("`{}` não encontrado no PATH", agent.command())
            } else if staged == 0 {
                "Prepare (stage) arquivos primeiro".to_string()
            } else {
                "Lê o diff preparado e escreve a mensagem no estilo dos commits recentes".to_string()
            };
            let b = ui.add_enabled(can, egui::Button::new(RichText::new(label).small()).frame(false));
            let r = ui.painter().clone();
            paint_icon_scaled(
                &r,
                Icon::Spark,
                b.rect.left_center() - vec2(8.0, 0.0),
                if can { ACCENT } else { FAINT },
                0.7,
            );
            if b.on_hover_text(tip).on_disabled_hover_text("").clicked() {
                self.generate_commit_message();
            }
            if busy {
                ui.add(egui::Spinner::new().size(11.0));
            }
            if self.tools.agents.len() > 1 {
                let more = chevron_button(ui).on_hover_text("Escolher agente");
                egui::Popup::menu(&more).show(|ui| {
                    for a in self.tools.agents.clone() {
                        if ui.selectable_label(a == self.cfg.agent, a.label()).clicked() {
                            self.cfg.agent = a;
                            self.cfg.save();
                            ui.close();
                        }
                    }
                });
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let can = staged > 0 && !self.commit_msg.trim().is_empty() && st.count(Area::Conflict) == 0;
            let label = match staged {
                0 => "Nada preparado".to_string(),
                1 => "Commit de 1 arquivo".to_string(),
                n => format!("Commit de {n} arquivos"),
            };
            let b = ui.add_enabled(
                can,
                egui::Button::new(RichText::new(label).color(if can {
                    Color32::from_rgb(0x0b, 0x0b, 0x0b)
                } else {
                    MUTED
                }))
                .fill(if can { ACCENT } else { RAISED })
                .min_size(vec2(ui.available_width() * 0.6, 28.0)),
            );
            if can && (b.clicked() || ctrl_enter) {
                let msg = self.commit_msg.trim().to_string();
                self.commit_msg.clear();
                self.run_op(Op::Commit(msg));
            }
            ui.label(RichText::new("Ctrl+Enter").color(FAINT).small());
        });
    }
}

/// Linha de arquivo alterado. Retorna (resposta, operação do botão inline).
fn change_row(ui: &mut Ui, f: &FileChange, sel: bool) -> (Response, Option<Op>) {
    let h = 26.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let p = ui.painter_at(rect);
    if sel {
        p.rect_filled(rect, CornerRadius::same(4), SELECTED);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(4), HOVER);
    }
    let cy = rect.center().y;
    let (code, color) =
        if f.area == Area::Conflict { ("!".to_string(), CONFLICT) } else { (f.code.clone(), status_color(&f.code)) };
    p.text(pos2(rect.left() + 10.0, cy), Align2::LEFT_CENTER, code, mono(12.0), color);

    let (dir, name) = match f.path.rsplit_once('/') {
        Some((d, n)) => (d, n),
        None => ("", f.path.as_str()),
    };
    let btn_w = 26.0;
    let mut x = rect.left() + 28.0;
    let max = rect.right() - x - btn_w - 6.0;
    let ng = elided(&p, name, ui_font(13.0), TEXT, max);
    let nw = ng.size().x;
    p.galley(pos2(x, cy - ng.size().y / 2.0), ng, TEXT);
    x += nw + 8.0;
    if !dir.is_empty() && rect.right() - btn_w - x > 30.0 {
        let dg = elided(&p, dir, ui_font(12.0), FAINT, rect.right() - btn_w - x - 6.0);
        p.galley(pos2(x, cy - dg.size().y / 2.0), dg, FAINT);
    }

    // botão +/− visível no hover
    let mut op = None;
    if resp.hovered() || sel {
        let br = Rect::from_center_size(pos2(rect.right() - 15.0, cy), vec2(20.0, 20.0));
        let (sym, o) = match f.area {
            Area::Staged => ("−", Op::Unstage(f.path.clone())),
            Area::Conflict => ("✓", Op::Resolve(f.path.clone())),
            _ => ("+", Op::Stage(f.path.clone())),
        };
        let bresp = ui.interact(br, resp.id.with("btn"), Sense::click());
        let fill = if bresp.hovered() { ACCENT_DIM } else { RAISED };
        p.rect_filled(br, CornerRadius::same(4), fill);
        p.text(br.center(), Align2::CENTER_CENTER, sym, ui_font(14.0), if bresp.hovered() { ACCENT } else { MUTED });
        let tip = match f.area {
            Area::Staged => "Remover do stage",
            Area::Conflict => "Marcar como resolvido",
            _ => "Preparar (stage)",
        };
        if bresp.on_hover_text(tip).clicked() {
            op = Some(o);
        }
    }
    let resp = resp.on_hover_text_at_pointer(match &f.orig {
        Some(o) => format!("{o} → {}", f.path),
        None if f.area == Area::Conflict => format!("{} — {}", f.path, git::conflict_label(&f.code)),
        None => f.path.clone(),
    });
    (resp, op)
}
