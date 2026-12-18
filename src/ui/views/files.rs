//! Aba Arquivos: árvore do projeto e pré-visualização.

use crate::ui::editor::NameKind;
use crate::ui::prelude::*;

impl App {
    pub(crate) fn read_dir(&mut self, dir: &Path) -> Arc<Vec<Entry>> {
        if let Some(c) = self.tree.cache.get(dir) {
            return c.clone();
        }
        let v = files::list_dir(dir);
        let v = Arc::new(v);
        self.tree.cache.insert(dir.to_path_buf(), v.clone());
        v
    }

    pub(crate) fn flatten(&mut self, dir: &Path, depth: usize, out: &mut Vec<(usize, Entry)>) {
        for e in self.read_dir(dir).iter() {
            out.push((depth, e.clone()));
            if e.dir && self.tree.expanded.contains(&e.path) {
                self.flatten(&e.path.clone(), depth + 1, out);
            }
        }
    }

    pub(crate) fn files_tab(&mut self, ui: &mut Ui, project: &Project, st: Option<&Status>) {
        // mapa caminho relativo -> cor do status, e pastas que contêm alterações
        let mut marks: HashMap<PathBuf, Color32> = HashMap::new();
        let mut dirty_dirs: HashSet<PathBuf> = HashSet::new();
        if let Some(st) = st {
            for f in &st.files {
                let p = project.path.join(f.path.replace('/', "\\"));
                let c = if f.area == Area::Conflict { CONFLICT } else { status_color(&f.code) };
                marks
                    .entry(p.clone())
                    .and_modify(|e| {
                        if c == CONFLICT {
                            *e = c
                        }
                    })
                    .or_insert(c);
                let mut d = p.parent();
                while let Some(x) = d {
                    if x == project.path || !dirty_dirs.insert(x.to_path_buf()) {
                        break;
                    }
                    d = x.parent();
                }
            }
        }

        let mut rows = Vec::new();
        self.flatten(&project.path.clone(), 0, &mut rows);

        egui::Panel::left("file_tree")
            .resizable(true)
            .default_size(320.0)
            .min_size(200.0)
            .max_size(640.0)
            .frame(egui::Frame::new().inner_margin(Margin { left: 8, right: 4, top: 8, bottom: 4 }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} itens visíveis", rows.len())).color(FAINT).small());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Refresh, "Recarregar").clicked() {
                            self.tree.cache.clear();
                        }
                        let add = icon_button(ui, Icon::Plus, "Novo arquivo ou pasta na raiz");
                        egui::Popup::menu(&add).show(|ui| {
                            if ui.button("Novo arquivo…").clicked() {
                                self.ask_name(NameKind::File, project.path.clone());
                                ui.close();
                            }
                            if ui.button("Nova pasta…").clicked() {
                                self.ask_name(NameKind::Folder, project.path.clone());
                                ui.close();
                            }
                        });
                        if icon_button(
                            ui,
                            Icon::Search,
                            &format!("Buscar arquivo ({})", crate::ui::commands::hint(Command::FindFile)),
                        )
                        .clicked()
                        {
                            self.run_command(Command::FindFile);
                        }
                        if icon_button(ui, Icon::Collapse, "Recolher tudo").clicked() {
                            self.tree.expanded.clear();
                        }
                    });
                });
                let row_h = 24.0;
                let mut area = egui::ScrollArea::vertical().auto_shrink(false);
                if std::mem::take(&mut self.tree.scroll_to_selected)
                    && let Some(i) = rows.iter().position(|(_, e)| Some(&e.path) == self.tree.selected.as_ref())
                {
                    area = area.vertical_scroll_offset((i as f32 * row_h - 120.0).max(0.0));
                }
                area.show_rows(ui, row_h, rows.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (depth, e) in &rows[range] {
                        let sel = self.tree.selected.as_ref() == Some(&e.path);
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                        let painter = ui.painter_at(rect);
                        if sel {
                            painter.rect_filled(rect, CornerRadius::same(3), SELECTED);
                        } else if resp.hovered() {
                            painter.rect_filled(rect, CornerRadius::same(3), HOVER);
                        }
                        let x = rect.left() + 8.0 + *depth as f32 * 14.0;
                        let cy = rect.center().y;
                        let heavy = e.is_heavy();
                        let dim = heavy || e.name.starts_with('.');
                        if e.dir {
                            let open = self.tree.expanded.contains(&e.path);
                            let chev = if open { Icon::ChevronDown } else { Icon::ChevronRight };
                            paint_icon_scaled(&painter, chev, pos2(x + 3.0, cy), FAINT, 0.8);
                            paint_icon_scaled(
                                &painter,
                                Icon::Folder,
                                pos2(x + 20.0, cy),
                                if dim { FAINT } else { MUTED },
                                0.75,
                            );
                        } else {
                            paint_file_icon(&painter, &e.name, pos2(x + 20.0, cy), dim);
                        }
                        let mark =
                            marks.get(&e.path).copied().or_else(|| dirty_dirs.contains(&e.path).then_some(MODIFIED));
                        let color = match (mark, e.dir, dim) {
                            (Some(c), false, _) => c,
                            (_, _, true) => FAINT,
                            (_, true, _) => TEXT,
                            _ => Color32::from_rgb(0xcc, 0xcc, 0xcc),
                        };
                        let font = if e.dir { strong(13.0) } else { ui_font(13.0) };
                        let g = elided(&painter, &e.name, font, color, rect.right() - x - 48.0);
                        painter.galley(pos2(x + 32.0, cy - g.size().y / 2.0), g, color);
                        if let Some(c) = mark {
                            painter.circle_filled(pos2(rect.right() - 12.0, cy), 3.0, c);
                        }

                        if resp.clicked() {
                            if e.dir {
                                if !self.tree.expanded.remove(&e.path) {
                                    self.tree.expanded.insert(e.path.clone());
                                }
                            } else {
                                self.open_file(&e.path);
                            }
                        }
                        if resp.double_clicked() && !e.dir {
                            let r = process::open_default(&e.path);
                            self.sys(r);
                        }
                        resp.context_menu(|ui| {
                            if !e.dir && ui.button("Abrir (programa padrão)").clicked() {
                                let r = process::open_default(&e.path);
                                self.sys(r);
                                ui.close();
                            }
                            if ui.button("Abrir no editor").clicked() {
                                let r = process::open_editor(&self.cfg.editor, &e.path);
                                self.sys(r);
                                ui.close();
                            }
                            if ui.button("Mostrar no Explorer").clicked() {
                                let r = process::reveal(&e.path);
                                self.sys(r);
                                ui.close();
                            }
                            let dir = if e.dir {
                                e.path.clone()
                            } else {
                                e.path.parent().unwrap_or(&project.path).to_path_buf()
                            };
                            if ui.button("Abrir no terminal").clicked() {
                                self.new_terminal(self.cfg.shell, Some(dir.clone()), None);
                                ui.close();
                            }
                            if ui.button("Abrir em terminal externo").clicked() {
                                self.open_external(&dir, None);
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Novo arquivo…").clicked() {
                                self.ask_name(NameKind::File, dir.clone());
                                ui.close();
                            }
                            if ui.button("Nova pasta…").clicked() {
                                self.ask_name(NameKind::Folder, dir.clone());
                                ui.close();
                            }
                            if ui.button("Renomear…").clicked() {
                                self.ask_name(NameKind::Rename, e.path.clone());
                                ui.close();
                            }
                            if ui.button("Excluir…").clicked() {
                                self.confirm_trash(e.path.clone());
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Copiar caminho").clicked() {
                                ui.ctx().copy_text(e.path.display().to_string());
                                ui.close();
                            }
                        });
                    }
                });
            });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x07, 0x07, 0x07))).show(
            ui,
            |ui| {
                if self.tree.editor.is_some() {
                    self.editor_view(ui, project);
                } else if self.tree.preview.is_some() {
                    self.readonly_view(ui, project);
                } else {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Selecione um arquivo para ver e editar").color(FAINT));
                        ui.label(
                            RichText::new("Ctrl+S salva · duplo clique abre no programa padrão").color(FAINT).small(),
                        );
                    });
                }
            },
        );
    }
}
