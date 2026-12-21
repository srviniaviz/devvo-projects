//! Área principal: cabeçalho do projeto, barra de ações, abas.

use crate::ui::commands::{self, hint};
use crate::ui::prelude::*;

impl App {
    pub(crate) fn main(&mut self, ui: &mut Ui) {
        let Some(project) = self.selected().cloned() else {
            self.empty_state(ui);
            return;
        };
        let status = self.statuses.get(&project.path).cloned();
        let st = status.as_ref().and_then(|s| s.as_ref().ok()).cloned();

        // cabeçalho
        egui::Frame::new().inner_margin(Margin { left: 22, right: 18, top: 16, bottom: 10 }).show(ui, |ui| {
            self.header(ui, &project, st.as_deref());
        });

        if let Some(st) = st.as_deref()
            && let Some(op) = st.op
        {
            self.operation_banner(ui, op, st.count(Area::Conflict));
        }

        // abas
        let changes = st.as_ref().map(|s| s.changed()).unwrap_or(0);
        // PRs esperando a sua revisão aparecem como contador na aba
        let reviews = match self.tools.github.prs.get(&project.path) {
            Some(Ok((_, l))) if !l.to_review.is_empty() => Some(l.to_review.len().to_string()),
            _ => None,
        };
        egui::Frame::new().inner_margin(Margin { left: 18, right: 18, top: 0, bottom: 0 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let tabs = [
                    (Tab::Files, "Arquivos", None),
                    (Tab::Changes, "Alterações", (changes > 0).then(|| changes.to_string())),
                    (Tab::Branches, "Branches", None),
                    (Tab::History, "Histórico", None),
                    (Tab::Pulls, "Pull requests", reviews),
                ];
                for (t, label, count) in tabs {
                    if tab_button(ui, label, count, self.tab == t).clicked() {
                        self.tab = t;
                    }
                }
            });
        });
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, LINE));

        if let Some(Err(e)) = &status
            && e != "sem git"
            && self.tab != Tab::Files
        {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Não foi possível ler o repositório").color(DELETED));
                ui.label(RichText::new(e).color(MUTED).small());
            });
            return;
        }
        let no_git = matches!(&status, Some(Err(e)) if e == "sem git");
        if no_git && self.tab != Tab::Files {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Esta pasta não é um repositório git").color(MUTED));
                ui.add_space(6.0);
                if ui.button("Ver arquivos").clicked() {
                    self.tab = Tab::Files;
                }
            });
            return;
        }

        // terminal embutido ocupa a parte de baixo, a aba fica com o resto
        self.terminal_panel(ui, &project);

        match self.tab {
            Tab::Changes => self.changes_tab(ui, &project, st.as_deref()),
            Tab::Files => self.files_tab(ui, &project, st.as_deref()),
            Tab::Branches => self.branches_tab(ui, &project),
            Tab::History => self.history_tab(ui, &project),
            Tab::Pulls => self.pulls_tab(ui, &project),
        }
    }

    pub(crate) fn empty_state(&mut self, ui: &mut Ui) {
        ui.add_space(ui.available_height() * 0.3);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Seus projetos, num lugar só.").font(strong(22.0)).color(TEXT));
            ui.add_space(6.0);
            ui.label(
                RichText::new("Adicione uma pasta ou escaneie um diretório inteiro de repositórios.").color(MUTED),
            );
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                let w = 290.0;
                ui.add_space((ui.available_width() - w).max(0.0) / 2.0);
                if accent_button(ui, "Adicionar projeto").clicked() {
                    self.pick_project();
                }
                if ui.button("Escanear pasta").clicked() {
                    self.scan_folder();
                }
            });
        });
    }

    pub(crate) fn header(&mut self, ui: &mut Ui, project: &Project, st: Option<&Status>) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(&project.name).font(strong(22.0)).color(TEXT));
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if let Some(st) = st {
                        let b = if st.detached { "HEAD destacado" } else { &st.branch };
                        let pill = pill(ui, &format!("⎇ {b}"), ACCENT, ACCENT_DIM);
                        if pill.on_hover_text(format!("Trocar de branch · {}", hint(Command::SwitchBranch))).clicked()
                        {
                            self.open_branch_picker();
                        }
                        match &st.upstream {
                            Some(u) => {
                                let mut t = u.clone();
                                if st.ahead > 0 {
                                    t += &format!("  ↑{}", st.ahead);
                                }
                                if st.behind > 0 {
                                    t += &format!("  ↓{}", st.behind);
                                }
                                if st.ahead == 0 && st.behind == 0 {
                                    t += "  em dia";
                                }
                                ui.label(RichText::new(t).font(mono(11.5)).color(MUTED));
                            }
                            None if !st.detached => {
                                ui.label(RichText::new("sem upstream").font(mono(11.5)).color(FAINT));
                            }
                            None => {}
                        }
                        ui.label(RichText::new("·").color(FAINT));
                    }
                    let path = project.path.display().to_string();
                    let r = ui.add(
                        egui::Label::new(RichText::new(&path).font(mono(11.5)).color(FAINT))
                            .sense(Sense::click())
                            .truncate(),
                    );
                    if r.on_hover_text("Clique para copiar").clicked() {
                        ui.ctx().copy_text(path);
                        self.toast("caminho copiado", false);
                    }
                });
            });

            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let dir = project.path.clone();

                if let Some(st) = st {
                    let ahead = (st.ahead > 0).then(|| st.ahead.to_string());
                    if ghost_button(ui, Icon::Push, "Push", ahead).on_hover_text("git push").clicked() {
                        self.run_op(Op::Push { set_upstream: st.upstream.is_none() });
                    }
                    let behind = (st.behind > 0).then(|| st.behind.to_string());
                    if ghost_button(ui, Icon::Pull, "Pull", behind).on_hover_text("git pull --ff-only").clicked() {
                        self.run_op(Op::Pull);
                    }
                    if ghost_button(ui, Icon::Fetch, "Fetch", None).on_hover_text("git fetch --all --prune").clicked() {
                        self.run_op(Op::Fetch);
                    }
                    vsep(ui);
                }
                if ghost_button(ui, Icon::Code, "Editor", None)
                    .on_hover_text(format!("Abrir com `{}` · {}", self.cfg.editor, hint(Command::Editor)))
                    .clicked()
                {
                    let r = process::open_editor(&self.cfg.editor, &dir);
                    self.sys(r);
                }
                if ghost_button(ui, Icon::Folder, "Explorer", None).on_hover_text(hint(Command::Explorer)).clicked() {
                    let r = process::open_explorer(&dir);
                    self.sys(r);
                }
                vsep(ui);
                // agentes de IA instalados (Claude Code, Codex, Antigravity, Gemini)
                let ai = ghost_button(ui, Icon::Spark, "IA", None)
                    .on_hover_text(format!("Abrir um agente num terminal · {}", hint(Command::Agent)));
                egui::Popup::menu(&ai).show(|ui| {
                    ui.set_min_width(220.0);
                    ui.label(RichText::new("Abrir num terminal novo").color(FAINT).small());
                    if self.tools.agents.is_empty() {
                        ui.label(
                            RichText::new("Nenhuma CLI encontrada no PATH\n(claude, codex, agy, gemini)").color(MUTED),
                        );
                    }
                    for a in self.tools.agents.clone() {
                        let star = if a == self.cfg.agent { "  ·  padrão" } else { "" };
                        if ui
                            .button(format!("{}{star}", a.label()))
                            .on_hover_text(format!("roda `{}`", a.command()))
                            .clicked()
                        {
                            self.open_agent(a);
                            ui.close();
                        }
                    }
                });
                let scripts = self.project_scripts(&dir);
                let sb = ghost_button(ui, Icon::Play, "Scripts", None)
                    .on_hover_text(format!("Rodar um script do projeto · {}", hint(Command::RunScript)));
                egui::Popup::menu(&sb).show(|ui| {
                    ui.set_min_width(260.0);
                    if scripts.is_empty() {
                        ui.label(RichText::new("Nenhum script encontrado").color(MUTED));
                        ui.label(
                            RichText::new(
                                "Procuro em package.json, Cargo.toml, go.mod,\nMakefile, docker compose e .NET",
                            )
                            .color(FAINT)
                            .small(),
                        );
                    }
                    let mut last = "";
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        for s in scripts.iter() {
                            if s.source != last {
                                if !last.is_empty() {
                                    ui.separator();
                                }
                                ui.label(RichText::new(s.source).color(FAINT).small());
                                last = s.source;
                            }
                            if ui.button(RichText::new(&s.name).font(mono(12.5))).on_hover_text(&s.command).clicked() {
                                self.run_script(s);
                                ui.close();
                            }
                        }
                    });
                });
                // terminal embutido + seta com outros shells e a opção externa
                let quick = self.cfg.quick_command.trim().to_string();
                let more = chevron_button(ui).on_hover_text("Mais opções de terminal");
                egui::Popup::menu(&more).show(|ui| {
                    ui.set_min_width(230.0);
                    ui.label(RichText::new("Novo terminal aqui").color(FAINT).small());
                    for s in [Shell::PowerShell, Shell::Cmd, Shell::GitBash] {
                        if ui.button(s.label()).clicked() {
                            self.new_terminal(s, None, None);
                            ui.close();
                        }
                    }
                    if !quick.is_empty()
                        && !self.tools.agents.iter().any(|a| a.command() == quick)
                        && ui.button(format!("Rodar `{quick}`")).clicked()
                    {
                        self.new_terminal(self.cfg.shell, None, Some(quick.clone()));
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(format!("Abrir em janela externa   {}", hint(Command::ExternalTerminal))).clicked() {
                        self.open_external(&dir, None);
                        ui.close();
                    }
                });
                ui.add_space(-2.0);
                let n = self.terms.count(&dir);
                let badge = (n > 0).then(|| n.to_string());
                if ghost_button(ui, Icon::Terminal, "Terminal", badge)
                    .on_hover_text(format!("Terminal embutido · {}", commands::hint(Command::ToggleTerminal)))
                    .clicked()
                {
                    if self.terms.open && n > 0 {
                        self.toggle_terminal();
                    } else {
                        self.show_terminal();
                    }
                }
            });
        });
    }

    pub(crate) fn operation_banner(&mut self, ui: &mut Ui, op: &'static str, conflicts: usize) {
        egui::Frame::new()
            .fill(Color32::from_rgb(0x36, 0x1d, 0x17))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x6b, 0x2c, 0x20)))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(14, 8))
            .outer_margin(Margin { left: 18, right: 18, top: 0, bottom: 10 })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{op} em andamento")).font(strong(13.0)).color(CONFLICT));
                    let msg = match conflicts {
                        0 => "sem conflitos pendentes — pode continuar".to_string(),
                        1 => "1 arquivo em conflito".to_string(),
                        n => format!("{n} arquivos em conflito"),
                    };
                    ui.label(RichText::new(msg).color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Abortar").clicked() {
                            self.confirm = Some(Confirm {
                                title: format!("Abortar {}?", op.to_lowercase()),
                                body:
                                    "Volta o repositório ao estado anterior. Resoluções feitas até aqui serão perdidas."
                                        .into(),
                                yes: "Abortar".into(),
                                op: Confirmed::Git(Op::Abort(op)),
                            });
                        }
                        let can = conflicts == 0;
                        if ui.add_enabled(can, egui::Button::new("Continuar")).clicked() {
                            self.run_op(Op::Continue(op));
                        }
                    });
                });
            });
    }
}
