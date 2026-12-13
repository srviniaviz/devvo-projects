//! Barra lateral: lista de projetos, filtro e ações de adicionar/escanear.

use crate::domain::attention;
use crate::domain::docker::human_bytes;
use crate::ui::commands::hint;
use crate::ui::prelude::*;

impl App {
    pub(crate) fn sidebar(&mut self, ui: &mut Ui) {
        self.cfg.sidebar_width = ui.max_rect().width();
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().rect_filled(r.translate(vec2(0.0, 1.0)), CornerRadius::same(2), ACCENT);
            ui.label(RichText::new("devvo").font(strong(16.0)).color(TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                if icon_button(ui, Icon::Gear, &format!("Configurações ({})", hint(Command::Settings))).clicked() {
                    self.settings_open = !self.settings_open;
                }
                if icon_button(ui, Icon::Refresh, "Atualizar todos (F5 atualiza o atual)").clicked() {
                    self.refresh_all();
                }
                let pending =
                    self.statuses.values().filter(|s| matches!(s, Ok(s) if !attention::issues(s).is_empty())).count();
                let r = icon_button(
                    ui,
                    Icon::Bell,
                    &format!("{pending} projeto(s) precisam de atenção ({})", hint(Command::Attention)),
                );
                if pending > 0 {
                    let c = r.rect.right_top() + vec2(-6.0, 6.0);
                    ui.painter().circle_filled(c, 3.5, MODIFIED);
                }
                if r.clicked() {
                    self.run_command(Command::Attention);
                }
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Filtrar projetos")
                    .desired_width(ui.available_width() - 12.0)
                    .margin(Margin::symmetric(8, 5)),
            );
        });
        ui.add_space(8.0);

        // rodapé fixo com ações
        egui::Panel::bottom("sidebar_actions")
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(12, 10)))
            .show_separator_line(true)
            .show(ui, |ui| {
                self.system_section(ui);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .button("+ Adicionar")
                        .on_hover_text("Adicionar uma pasta (ou arraste para a janela)")
                        .clicked()
                    {
                        self.pick_project();
                    }
                    if ui
                        .button("Escanear pasta")
                        .on_hover_text("Adiciona todos os repositórios git dentro de uma pasta")
                        .clicked()
                    {
                        self.scan_folder();
                    }
                });
            });

        let filter = self.filter.to_lowercase();
        let mut list: Vec<Project> = self
            .cfg
            .projects
            .iter()
            .filter(|p| filter.is_empty() || p.name.to_lowercase().contains(&filter))
            .cloned()
            .collect();
        list.sort_by_key(|p| !p.pinned);

        let mut remove = None;
        let mut pin = None;
        let mut select = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if self.cfg.projects.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Nenhum projeto ainda").color(MUTED));
                    ui.label(RichText::new("Arraste uma pasta para cá").color(FAINT).small());
                });
            }
            let mut pinned_header = false;
            for (i, p) in list.iter().enumerate() {
                if i == 0 && p.pinned {
                    pinned_header = true;
                    section_label(ui, "FIXADOS", None);
                } else if pinned_header && !p.pinned {
                    pinned_header = false;
                    ui.add_space(4.0);
                    section_label(ui, "PROJETOS", None);
                }
                let sel = self.view == View::Project && self.cfg.selected.as_ref() == Some(&p.path);
                let resp = self.project_row(ui, p, sel);
                if resp.clicked() {
                    select = Some(p.path.clone());
                }
                resp.context_menu(|ui| {
                    if ui.button(if p.pinned { "Desafixar" } else { "Fixar no topo" }).clicked() {
                        pin = Some(p.path.clone());
                        ui.close();
                    }
                    if ui.button("Abrir terminal externo").clicked() {
                        self.open_external(&p.path, None);
                        ui.close();
                    }
                    if ui.button("Abrir no Explorer").clicked() {
                        let r = process::open_explorer(&p.path);
                        self.sys(r);
                        ui.close();
                    }
                    if ui.button(format!("Abrir no editor ({})", self.cfg.editor)).clicked() {
                        let r = process::open_editor(&self.cfg.editor, &p.path);
                        self.sys(r);
                        ui.close();
                    }
                    if ui.button("Copiar caminho").clicked() {
                        ui.ctx().copy_text(p.path.display().to_string());
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(RichText::new("Remover da lista").color(DELETED)).clicked() {
                        remove = Some(p.path.clone());
                        ui.close();
                    }
                });
            }
            ui.add_space(8.0);
        });

        if let Some(p) = select {
            self.select(p);
        }
        if let Some(p) = pin {
            if let Some(x) = self.cfg.projects.iter_mut().find(|x| x.path == p) {
                x.pinned = !x.pinned;
            }
            self.cfg.save();
        }
        if let Some(p) = remove {
            self.cfg.projects.retain(|x| x.path != p);
            self.statuses.remove(&p);
            if self.cfg.selected.as_ref() == Some(&p) {
                self.cfg.selected = None;
                if let Some(first) = self.cfg.projects.first().map(|x| x.path.clone()) {
                    self.select(first);
                }
            }
            self.cfg.save();
        }
    }

    /// Atalhos para as telas globais: Docker e emuladores Android.
    fn system_section(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("SISTEMA").font(strong(10.5)).color(FAINT).extra_letter_spacing(0.8));
        ui.add_space(2.0);
        let docker = match &self.tools.docker {
            Some(Ok(s)) if s.running() > 0 => {
                let mem = s.mem();
                if mem > 0 {
                    format!("{} rodando · {}", s.running(), human_bytes(mem))
                } else {
                    format!("{} rodando", s.running())
                }
            }
            Some(Ok(_)) => "nada rodando".into(),
            Some(Err(_)) => "indisponível".into(),
            None => "…".into(),
        };
        let android = match &self.tools.android {
            Some(Ok(s)) => {
                let on = s.avds.iter().filter(|a| a.running()).count();
                if on > 0 {
                    format!("{on} ligado(s) · {} AVDs", s.avds.len())
                } else {
                    format!("{} AVDs", s.avds.len())
                }
            }
            Some(Err(_)) => "SDK não encontrado".into(),
            None => "…".into(),
        };
        let rows = [
            (View::Docker, Icon::Container, "Docker", docker, Command::Docker),
            (View::Android, Icon::Android, "Emuladores", android, Command::Android),
        ];
        for (view, icon, title, sub, cmd) in rows {
            let active = self.view == view;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
            let p = ui.painter();
            if active {
                p.rect_filled(rect, CornerRadius::same(5), SELECTED);
            } else if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(5), HOVER);
            }
            let cy = rect.center().y;
            let color = if active || resp.hovered() { TEXT } else { MUTED };
            paint_icon_scaled(p, icon, pos2(rect.left() + 13.0, cy), color, 0.85);
            let tg = p.layout_no_wrap(title.to_string(), ui_font(13.0), color);
            let tw = tg.size().x;
            p.galley(pos2(rect.left() + 30.0, cy - tg.size().y / 2.0), tg, color);
            let sg = elided(p, &sub, mono(11.0), FAINT, rect.right() - rect.left() - 30.0 - tw - 18.0);
            p.galley(pos2(rect.right() - 6.0 - sg.size().x, cy - sg.size().y / 2.0), sg, FAINT);
            if resp.on_hover_text(hint(cmd)).clicked() {
                self.view = if active { View::Project } else { view };
            }
        }
    }

    pub(crate) fn project_row(&self, ui: &mut Ui, p: &Project, sel: bool) -> Response {
        let h = 48.0;
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let painter = ui.painter_at(rect);
        let inner = rect.shrink2(vec2(8.0, 2.0));
        if sel {
            painter.rect_filled(inner, CornerRadius::same(5), SELECTED);
            painter.rect_filled(
                Rect::from_min_size(pos2(inner.left(), inner.top() + 10.0), vec2(3.0, inner.height() - 20.0)),
                CornerRadius::same(2),
                ACCENT,
            );
        } else if resp.hovered() {
            painter.rect_filled(inner, CornerRadius::same(5), HOVER);
        }

        // badges à direita
        let mut right = inner.right() - 10.0;
        let st = self.statuses.get(&p.path);
        let badge = |text: String, color: Color32, right: &mut f32| {
            let g = painter.layout_no_wrap(text, mono(11.5), color);
            let pos = pos2(*right - g.size().x, inner.top() + 9.0);
            *right -= g.size().x + 8.0;
            painter.galley(pos, g, color);
        };
        let (sub, sub_color) = match st {
            Some(Ok(s)) => {
                let conflicts = s.count(Area::Conflict);
                if conflicts > 0 {
                    badge(format!("!{conflicts}"), CONFLICT, &mut right);
                }
                let changed = s.changed().saturating_sub(conflicts);
                if changed > 0 {
                    badge(format!("●{changed}"), MODIFIED, &mut right);
                }
                if s.behind > 0 {
                    badge(format!("↓{}", s.behind), UNTRACKED, &mut right);
                }
                if s.ahead > 0 {
                    badge(format!("↑{}", s.ahead), ADDED, &mut right);
                }
                let mut b = if s.detached { "HEAD destacado".to_string() } else { s.branch.clone() };
                if let Some(op) = s.op {
                    b = format!("{b} · {op}");
                }
                (b, if s.op.is_some() { CONFLICT } else { MUTED })
            }
            Some(Err(e)) if e == "sem git" => ("sem git".to_string(), FAINT),
            Some(Err(_)) => ("erro ao ler repositório".to_string(), DELETED),
            None => ("…".to_string(), FAINT),
        };

        let left = inner.left() + 14.0;
        let name_w = (right - left - 4.0).max(20.0);
        let name = elided(
            &painter,
            &p.name,
            strong(13.5),
            if sel { TEXT } else { Color32::from_rgb(0xd6, 0xd6, 0xd6) },
            name_w,
        );
        painter.galley(pos2(left, inner.top() + 7.0), name, TEXT);
        let subg = elided(&painter, &sub, mono(11.5), sub_color, inner.right() - left - 10.0);
        painter.galley(pos2(left, inner.top() + 26.0), subg, sub_color);

        resp.on_hover_text_at_pointer(p.path.display().to_string())
    }
}
