//! Paletas rápidas: scripts (Ctrl+Shift+R), arquivos (Ctrl+O), o que precisa de
//! atenção (Ctrl+Shift+A) e busca de texto no projeto (Ctrl+Shift+F).

use crate::domain::attention::{self, Issue};
use crate::ui::prelude::*;
use crate::ui::views::picker::{PickItem, picker};

impl App {
    pub(crate) fn script_palette(&mut self, ctx: &egui::Context) {
        if !self.script_picker.open {
            return;
        }
        let Some(dir) = self.cfg.selected.clone() else {
            self.script_picker.open = false;
            return;
        };
        let scripts = self.project_scripts(&dir);
        let items: Vec<PickItem> = scripts
            .iter()
            .map(|s| PickItem {
                title: s.name.clone(),
                mono: true,
                current: false,
                meta: s.command.clone(),
                badge: Some((s.source.to_string(), MUTED)),
            })
            .collect();
        let placeholder = if items.is_empty() {
            "Nenhum script encontrado neste projeto"
        } else {
            "Rodar script num terminal novo…"
        };
        if let Some(i) = picker(ctx, "scripts", &mut self.script_picker, placeholder, &items) {
            let s = scripts[i].clone();
            self.run_script(&s);
        }
    }

    pub(crate) fn file_palette(&mut self, ctx: &egui::Context) {
        if !self.file_picker.open {
            return;
        }
        let Some(dir) = self.cfg.selected.clone() else {
            self.file_picker.open = false;
            return;
        };
        let Some(list) = self.tools.file_lists.get(&dir).cloned() else {
            // ainda carregando: mostra o seletor vazio com aviso
            picker(ctx, "files", &mut self.file_picker, "Carregando arquivos…", &[]);
            return;
        };
        let items: Vec<PickItem> = list
            .iter()
            .map(|p| PickItem { title: p.clone(), mono: true, current: false, meta: String::new(), badge: None })
            .collect();
        if let Some(i) = picker(ctx, "files", &mut self.file_picker, "Abrir arquivo pelo nome…", &items) {
            let full = dir.join(list[i].replace('/', "\\"));
            self.reveal_in_tree(&dir, &full);
        }
    }

    /// Mostra o arquivo na aba Arquivos (expandindo as pastas) com a prévia aberta.
    pub(crate) fn reveal_in_tree(&mut self, root: &Path, file: &Path) {
        self.view = View::Project;
        self.tab = Tab::Files;
        let mut d = file.parent();
        while let Some(x) = d {
            if x == root || !x.starts_with(root) {
                break;
            }
            self.tree.expanded.insert(x.to_path_buf());
            d = x.parent();
        }
        self.tree.selected = Some(file.to_path_buf());
        self.tree.preview = Some((file.to_path_buf(), files::preview(file).map(Arc::new)));
        self.tree.scroll_to_selected = true;
    }

    pub(crate) fn attention_palette(&mut self, ctx: &egui::Context) {
        if !self.attention_picker.open {
            return;
        }
        let mut rows: Vec<(PathBuf, Vec<Issue>)> = self
            .project_order()
            .into_iter()
            .filter_map(|p| match self.statuses.get(&p) {
                Some(Ok(st)) => Some((p, attention::issues(st))),
                _ => None,
            })
            .filter(|(_, v)| !v.is_empty())
            .collect();
        rows.sort_by_key(|(_, v)| v[0].severity());
        let items: Vec<PickItem> = rows
            .iter()
            .map(|(p, issues)| {
                let name = self.cfg.projects.iter().find(|x| &x.path == p).map(|x| x.name.clone()).unwrap_or_default();
                let color = match issues[0].severity() {
                    0 => CONFLICT,
                    1 => ADDED,
                    2 => UNTRACKED,
                    _ => MODIFIED,
                };
                PickItem {
                    title: name,
                    mono: false,
                    current: self.cfg.selected.as_ref() == Some(p),
                    meta: issues.iter().skip(1).map(Issue::label).collect::<Vec<_>>().join(" · "),
                    badge: Some((issues[0].label(), color)),
                }
            })
            .collect();
        let placeholder = if items.is_empty() { "Tudo em dia em todos os projetos" } else { "Ir para o projeto…" };
        if let Some(i) = picker(ctx, "attention", &mut self.attention_picker, placeholder, &items) {
            let (p, issues) = rows[i].clone();
            self.select(p);
            self.view = View::Project;
            self.tab = match issues[0] {
                Issue::Conflict { .. } | Issue::Uncommitted(_) => Tab::Changes,
                Issue::Saved(_) => Tab::Branches,
                _ => Tab::History,
            };
        }
    }

    pub(crate) fn grep_dialog(&mut self, ctx: &egui::Context) {
        if !self.tools.grep.open {
            return;
        }
        let Some(dir) = self.cfg.selected.clone() else {
            self.tools.grep.open = false;
            return;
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
        let n = match &self.tools.grep.results {
            Some(Ok(r)) => r.len(),
            _ => 0,
        };
        let g = &mut self.tools.grep;
        if n > 0 {
            if down {
                g.cursor = (g.cursor + 1) % n;
            }
            if up {
                g.cursor = (g.cursor + n - 1) % n;
            }
        }
        let fresh = g.searched == g.query.trim();
        let mut open = None;
        let mut search = false;
        if enter {
            match (&g.results, fresh) {
                (Some(Ok(r)), true) if !r.is_empty() => open = Some(r[g.cursor.min(r.len() - 1)].clone()),
                _ => search = true,
            }
        }

        let width = 760.0_f32.min(ctx.content_rect().width() - 40.0);
        let modal = egui::Modal::new(egui::Id::unique("grep"))
            .frame(
                egui::Frame::new()
                    .fill(RAISED)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0x30, 0x30, 0x30)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(8)),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                let g = &mut self.tools.grep;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 34.0), Sense::hover());
                    paint_icon(ui.painter(), Icon::Search, r.center(), MUTED);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut g.query)
                            .hint_text("Buscar texto no projeto (Enter)")
                            .font(ui_font(15.0))
                            .frame(egui::Frame::new().inner_margin(Margin::symmetric(4, 8)))
                            .desired_width(f32::INFINITY),
                    );
                    resp.request_focus();
                });
                ui.add_space(4.0);
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));
                ui.add_space(4.0);
                if g.running {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.add(egui::Spinner::new().size(12.0));
                        ui.label(RichText::new("buscando…").color(FAINT));
                    });
                }
                match &g.results {
                    Some(Err(e)) => {
                        ui.label(RichText::new(e).color(DELETED));
                    }
                    Some(Ok(r)) if r.is_empty() && !g.running => {
                        ui.label(RichText::new("  nada encontrado").color(FAINT));
                    }
                    Some(Ok(r)) => {
                        let r = r.clone();
                        let q = g.searched.to_lowercase();
                        ui.label(
                            RichText::new(format!(
                                "  {}{} resultado(s) em {} arquivo(s)",
                                if r.len() >= crate::domain::search::MAX_MATCHES { "≥ " } else { "" },
                                r.len(),
                                r.iter().map(|m| &m.path).collect::<HashSet<_>>().len()
                            ))
                            .color(FAINT)
                            .small(),
                        );
                        let cursor = g.cursor;
                        egui::ScrollArea::vertical().max_height(440.0).show_rows(ui, 34.0, r.len(), |ui, range| {
                            for i in range {
                                if grep_row(ui, &r[i], &q, i == cursor).clicked() {
                                    open = Some(r[i].clone());
                                }
                            }
                        });
                    }
                    None => {
                        ui.label(RichText::new("  Digite e tecle Enter. Respeita o .gitignore.").color(FAINT));
                    }
                }
                ui.add_space(2.0);
                ui.label(RichText::new("  Enter buscar/abrir · ↑↓ navegar · Esc fechar").color(FAINT).small());
            });
        if search {
            self.run_grep();
        }
        if let Some(m) = open {
            let full = dir.join(m.path.replace('/', "\\"));
            let r = process::open_editor_at(&self.cfg.editor, &full, Some(m.line), None);
            self.sys(r);
            self.tools.grep.open = false;
        }
        if esc || modal.should_close() {
            self.tools.grep.open = false;
        }
    }
}

fn grep_row(ui: &mut Ui, m: &crate::domain::search::Match, q: &str, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if selected || resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), if selected { SELECTED } else { HOVER });
    }
    if selected {
        ui.scroll_to_rect(rect, None);
    }
    let p = ui.painter_at(rect);
    let x = rect.left() + 12.0;
    let loc = format!("{}:{}", m.path, m.line);
    let lg = elided(&p, &loc, mono(11.0), MUTED, rect.width() - 24.0);
    p.galley(pos2(x, rect.top() + 2.0), lg, MUTED);
    // trecho com o termo destacado
    let mut job = LayoutJob::default();
    let text = &m.text;
    let lower = text.to_lowercase();
    let fmt = |c: Color32, bg: Color32| egui::TextFormat {
        font_id: mono(12.5),
        color: c,
        background: bg,
        ..Default::default()
    };
    match lower.find(q).filter(|&i| !q.is_empty() && text.is_char_boundary(i) && text.is_char_boundary(i + q.len())) {
        Some(i) => {
            job.append(&text[..i], 0.0, fmt(TEXT, Color32::TRANSPARENT));
            job.append(&text[i..i + q.len()], 0.0, fmt(Color32::BLACK, Color32::from_rgb(0xe8, 0xc5, 0x6a)));
            job.append(&text[i + q.len()..], 0.0, fmt(TEXT, Color32::TRANSPARENT));
        }
        None => job.append(text, 0.0, fmt(TEXT, Color32::TRANSPARENT)),
    }
    job.wrap.max_width = rect.width() - 24.0;
    job.wrap.max_rows = 1;
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    p.galley(pos2(x, rect.top() + 16.0), g, TEXT);
    resp
}
