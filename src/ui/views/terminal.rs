//! Painel do terminal embutido: abas de sessões e a grade de caracteres.

use crate::domain::docker::human_bytes;
use crate::domain::links::{self, Link};
use crate::platform::procstat::Usage;
use crate::terminal::{Session, input, palette};
use crate::ui::commands;
use crate::ui::prelude::*;
use crate::ui::terminals::Selection;

const PAD: f32 = 8.0;

impl App {
    pub(crate) fn terminal_panel(&mut self, ui: &mut Ui, project: &Project) {
        if !self.terms.open || self.terms.count(&project.path) == 0 {
            return;
        }
        let resp = egui::Panel::bottom("terminal_panel")
            .resizable(true)
            .default_size(self.terms.height)
            .min_size(120.0)
            .max_size(ui.available_height() - 80.0)
            .frame(egui::Frame::new().fill(palette::DEFAULT_BG))
            .show(ui, |ui| {
                self.terminal_tabs(ui, project);
                self.terminal_body(ui, project);
            });
        self.terms.height = resp.response.rect.height();
    }

    fn terminal_tabs(&mut self, ui: &mut Ui, project: &Project) {
        let active = self.terms.active_index(&project.path);
        let usage = self.usage.lock().map(|u| u.clone()).unwrap_or_default();
        let tabs: Vec<(String, Option<Usage>)> = self.terms.sessions[&project.path]
            .iter()
            .enumerate()
            // numera as abas: vários terminais do mesmo shell teriam o mesmo nome
            .map(|(i, s)| {
                let label =
                    format!("{}  {}", i + 1, s.title().map(|t| short_title(&t)).unwrap_or_else(|| s.label.clone()));
                (label, s.pid().and_then(|p| usage.get(&p).copied()))
            })
            .collect();
        let total = tabs.iter().filter_map(|t| t.1).fold(Usage::default(), |a, b| Usage {
            cpu: a.cpu + b.cpu,
            mem: a.mem + b.mem,
            processes: a.processes + b.processes,
        });
        let mut select = None;
        let mut close = None;
        egui::Frame::new().fill(BG).inner_margin(Margin { left: 10, right: 8, top: 0, bottom: 0 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.label(RichText::new("TERMINAL").font(strong(10.5)).color(FAINT).extra_letter_spacing(0.8));
                ui.add_space(8.0);
                for (i, (label, u)) in tabs.iter().enumerate() {
                    let (tab, x) = term_tab(ui, label, u.as_ref(), i == active);
                    if x {
                        close = Some(i);
                    } else if tab.clicked() {
                        select = Some(i);
                    }
                }
                if icon_button(ui, Icon::Plus, &format!("Novo terminal ({})", commands::hint(Command::NewTerminal)))
                    .clicked()
                {
                    self.new_terminal(self.cfg.shell, None, None);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::ChevronDown, &format!("Ocultar ({})", commands::hint(Command::ToggleTerminal)))
                        .clicked()
                    {
                        self.terms.open = false;
                    }
                    if total.processes > 0 {
                        ui.add_space(6.0);
                        usage_meter(ui, &total).on_hover_text(format!(
                            "Todos os terminais deste projeto e o que roda dentro deles\n{} processo(s)\nCPU em % da máquina toda",
                            total.processes
                        ));
                    }
                });
            });
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));
        if let Some(i) = close {
            self.close_terminal(Some(i));
        } else if let Some(i) = select {
            self.terms.active.insert(project.path.clone(), i);
            self.terms.focus = true;
            self.terms.selection = None;
        }
    }

    fn terminal_body(&mut self, ui: &mut Ui, project: &Project) {
        let idx = self.terms.active_index(&project.path);
        let Some(list) = self.terms.sessions.get_mut(&project.path) else { return };
        let Some(session) = list.get_mut(idx) else { return };
        let focus = std::mem::take(&mut self.terms.focus);
        let out = terminal_grid(ui, session, focus, &mut self.terms.selection, &mut self.terms.scroll_acc);
        let cwd = session.cwd.clone();
        let title = session.title();
        if let Some(text) = out.copied {
            ui.ctx().copy_text(text);
            self.toast("copiado", false);
        }
        match out.link {
            Some(Link::Url(u)) => {
                let r = process::open_url(&u);
                self.sys(r);
            }
            Some(Link::File { path, line, col }) => {
                // relativo a: pasta mostrada no título do shell, pasta onde abriu, raiz do projeto
                let mut bases: Vec<PathBuf> = vec![];
                if let Some(t) = title.map(PathBuf::from).filter(|t| t.is_dir()) {
                    bases.push(t);
                }
                bases.extend([cwd, project.path.clone()]);
                let rel = path.trim_start_matches("./").replace('/', "\\");
                let found = if Path::new(&rel).is_absolute() {
                    Some(PathBuf::from(&rel)).filter(|p| p.exists())
                } else {
                    bases.iter().map(|b| b.join(&rel)).find(|p| p.exists())
                };
                match found {
                    Some(f) => {
                        let r = process::open_editor_at(&self.cfg.editor, &f, line, col);
                        self.sys(r);
                    }
                    None => self.toast(format!("arquivo não encontrado: {path}"), true),
                }
            }
            None => {}
        }
    }
}

fn short_title(t: &str) -> String {
    // títulos de shell costumam ser o caminho completo; mostra só o fim
    let t = t.rsplit(['\\', '/']).next().unwrap_or(t);
    if t.chars().count() > 24 { format!("{}…", t.chars().take(23).collect::<String>()) } else { t.to_string() }
}

/// CPU e memória compactos: "▮ 3%  412 MB".
fn usage_meter(ui: &mut Ui, u: &Usage) -> Response {
    let text = format!("CPU {:.0}%   RAM {}", u.cpu, human_bytes(u.mem));
    ui.label(RichText::new(text).font(mono(11.0)).color(if u.cpu >= 50.0 { MODIFIED } else { FAINT }))
}

/// Aba de sessão. Retorna (resposta, clicou no ×).
fn term_tab(ui: &mut Ui, label: &str, usage: Option<&Usage>, active: bool) -> (Response, bool) {
    let color = if active { TEXT } else { MUTED };
    let g = ui.painter().layout_no_wrap(label.to_string(), ui_font(12.5), color);
    let ug = usage.map(|u| ui.painter().layout_no_wrap(human_bytes(u.mem), mono(10.5), FAINT));
    let uw = ug.as_ref().map_or(0.0, |u| u.size().x + 10.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + uw + 40.0, 32.0), Sense::click());
    let p = ui.painter();
    if active {
        p.rect_filled(rect.shrink2(vec2(0.0, 4.0)), CornerRadius::same(5), SELECTED);
    } else if resp.hovered() {
        p.rect_filled(rect.shrink2(vec2(0.0, 4.0)), CornerRadius::same(5), HOVER);
    }
    let gw = g.size().x;
    p.galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, color);
    if let Some(ug) = ug {
        p.galley(pos2(rect.left() + 10.0 + gw + 8.0, rect.center().y - ug.size().y / 2.0 + 1.0), ug, FAINT);
    }
    let xr = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(16.0, 16.0));
    let x = ui.interact(xr, resp.id.with("x"), Sense::click());
    if active || resp.hovered() || x.hovered() {
        if x.hovered() {
            p.rect_filled(xr, CornerRadius::same(3), ACCENT_DIM);
        }
        paint_icon_scaled(p, Icon::Close, xr.center(), if x.hovered() { TEXT } else { FAINT }, 0.75);
    }
    let closed = x.clicked() || resp.middle_clicked();
    let resp = match usage {
        Some(u) => resp.on_hover_text(format!(
            "CPU {:.1}%  ·  RAM {}  ·  {} processo(s)",
            u.cpu,
            human_bytes(u.mem),
            u.processes
        )),
        None => resp,
    };
    (resp, closed)
}

pub(crate) struct GridOutput {
    pub copied: Option<String>,
    /// Ctrl+clique num caminho ou endereço.
    pub link: Option<Link>,
}

/// Desenha a tela do terminal, redimensiona o PTY para caber e encaminha teclado/mouse.
fn terminal_grid(
    ui: &mut Ui,
    s: &mut Session,
    request_focus: bool,
    selection: &mut Option<Selection>,
    scroll_acc: &mut f32,
) -> GridOutput {
    let font = mono(13.0);
    let (cw, ch) = ui.fonts_mut(|f| (f.glyph_width(&font, 'M'), f.row_height(&font)));
    let rect = ui.available_rect_before_wrap();
    let inner = rect.shrink(PAD);
    let cols = ((inner.width() / cw).floor() as u16).max(10);
    let rows = ((inner.height() / ch).floor() as u16).max(2);
    s.resize(rows, cols);

    let id = egui::Id::unique(("terminal", s.id));
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    ui.advance_cursor_after_rect(rect);
    if request_focus || resp.clicked() || resp.drag_started() {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let focused = ui.memory(|m| m.has_focus(id));
    if focused {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true },
            )
        });
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    let mut out = GridOutput { copied: None, link: None };

    let cell_at = |p: egui::Pos2| -> (u16, u16) {
        let c = ((p.x - inner.left()) / cw).floor().clamp(0.0, cols as f32 - 1.0) as u16;
        let r = ((p.y - inner.top()) / ch).floor().clamp(0.0, rows as f32 - 1.0) as u16;
        (r, c)
    };

    // seleção com o mouse
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.drag_started() {
            let c = cell_at(pos);
            *selection = Some(Selection { session: s.id, anchor: c, head: c });
        } else if resp.dragged()
            && let Some(sel) = selection.as_mut().filter(|x| x.session == s.id)
        {
            sel.head = cell_at(pos);
        }
    }
    if resp.clicked() {
        *selection = None;
    }
    let sel = selection.filter(|x| x.session == s.id && !x.is_empty());

    // rolagem: histórico na tela normal, setas em programas de tela cheia
    let alt = s.with_screen(|sc| sc.alternate_screen());
    if resp.hovered() {
        *scroll_acc += ui.input(|i| i.smooth_scroll_delta.y);
        let lines = (*scroll_acc / ch).trunc() as i32;
        if lines != 0 {
            *scroll_acc -= lines as f32 * ch;
            if alt {
                let seq: &[u8] = if lines > 0 { b"\x1b[A" } else { b"\x1b[B" };
                s.write(&seq.repeat(lines.unsigned_abs() as usize));
            } else {
                s.scroll(lines);
            }
        }
    }

    // Ctrl + mouse sobre caminho/URL: sublinha e abre no clique
    let mut link_hl = None;
    if ui.input(|i| i.modifiers.command)
        && let Some(pos) = resp.hover_pos()
    {
        let (r, c) = cell_at(pos);
        let line = s.with_screen(|sc| sc.contents_between(r, 0, r, cols));
        if let Some((tok, range)) = links::token_at(&line, c as usize)
            && let Some(link) = links::parse(&tok)
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            link_hl = Some((r, range));
            if resp.clicked() {
                out.link = Some(link);
            }
        }
    }

    // teclado
    if focused {
        let (events, app_cursor, bracketed) = (
            ui.input(|i| i.events.clone()),
            s.with_screen(|sc| sc.application_cursor()),
            s.with_screen(|sc| sc.bracketed_paste()),
        );
        let mut bytes = Vec::new();
        for ev in events {
            match ev {
                egui::Event::Text(t) => bytes.extend(t.bytes()),
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if let Some(b) = input::encode_key(key, modifiers, app_cursor) {
                        bytes.extend(b);
                    }
                }
                egui::Event::Paste(t) => bytes.extend(input::encode_paste(&t, bracketed)),
                egui::Event::Copy => match sel {
                    Some(sel) => {
                        let ((r0, c0), (r1, c1)) = sel.ordered();
                        out.copied = Some(s.with_screen(|sc| sc.contents_between(r0, c0, r1, c1 + 1)));
                        *selection = None;
                    }
                    None => bytes.push(0x03),
                },
                egui::Event::Cut => bytes.push(0x18),
                _ => {}
            }
        }
        if !bytes.is_empty() {
            s.scroll_to_bottom();
            *selection = None;
            s.write(&bytes);
        }
    }

    paint_screen(ui, s, inner, cw, ch, focused, sel.as_ref(), &font);
    if let Some((r, range)) = link_hl {
        let y = inner.top() + (r as f32 + 1.0) * ch - 1.5;
        let x0 = inner.left() + range.start as f32 * cw;
        let x1 = inner.left() + range.end as f32 * cw;
        ui.painter().hline(x0..=x1, y, Stroke::new(1.0, Color32::from_rgb(0x7a, 0xb7, 0xff)));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn paint_screen(
    ui: &Ui,
    s: &Session,
    inner: Rect,
    cw: f32,
    ch: f32,
    focused: bool,
    sel: Option<&Selection>,
    font: &FontId,
) {
    let p = ui.painter_at(inner.expand(PAD));
    let selection_bg = Color32::from_rgb(0x33, 0x3a, 0x44);
    s.with_screen(|sc| {
        let (rows, cols) = sc.size();
        let (rows, cols) = (rows.get(), cols.get());
        for r in 0..rows {
            let y = inner.top() + r as f32 * ch;
            let mut run = String::new();
            let mut run_start = 0u16;
            let mut run_fg = palette::DEFAULT_FG;
            let flush = |run: &mut String, start: u16, fg: Color32| {
                if !run.trim_end().is_empty() {
                    let g = p.layout_no_wrap(std::mem::take(run), font.clone(), fg);
                    p.galley(pos2(inner.left() + start as f32 * cw, y), g, fg);
                }
                run.clear();
            };
            let mut c = 0u16;
            while c < cols {
                let Some(cell) = sc.cell(r, c) else { break };
                if cell.is_wide_continuation() {
                    c += 1;
                    continue;
                }
                let width = if cell.is_wide() { 2 } else { 1 };
                let mut fg = palette::resolve(cell.fgcolor(), palette::DEFAULT_FG, cell.bold());
                let mut bg = palette::resolve(cell.bgcolor(), palette::DEFAULT_BG, false);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if cell.dim() {
                    fg = fg.gamma_multiply(0.6);
                }
                if sel.is_some_and(|x| x.contains(r, c)) {
                    bg = selection_bg;
                }
                if bg != palette::DEFAULT_BG {
                    let cr = Rect::from_min_size(pos2(inner.left() + c as f32 * cw, y), vec2(cw * width as f32, ch));
                    p.rect_filled(cr, CornerRadius::ZERO, bg);
                }
                if cell.underline() {
                    let x0 = inner.left() + c as f32 * cw;
                    p.hline(x0..=x0 + cw * width as f32, y + ch - 1.5, Stroke::new(1.0, fg));
                }
                let text = if cell.has_contents() { cell.contents() } else { " " };
                // caracteres largos (CJK, emoji) vão sozinhos para não desalinhar a grade
                if width == 2 || fg != run_fg {
                    flush(&mut run, run_start, run_fg);
                    run_start = c;
                    run_fg = fg;
                }
                run.push_str(text);
                if width == 2 {
                    flush(&mut run, run_start, run_fg);
                    run_start = c + 2;
                }
                c += width;
            }
            flush(&mut run, run_start, run_fg);
        }

        // cursor (só na tela "ao vivo", não enquanto navega no histórico)
        if !sc.hide_cursor() && sc.scrollback() == 0 {
            let (cr, cc) = sc.cursor_position();
            let r =
                Rect::from_min_size(pos2(inner.left() + cc as f32 * cw, inner.top() + cr as f32 * ch), vec2(cw, ch));
            if focused {
                p.rect_filled(r, CornerRadius::same(1), Color32::from_rgb(0xe8, 0xe8, 0xe8));
                if let Some(cell) = sc.cell(cr, cc).filter(|c| c.has_contents()) {
                    p.text(r.left_top(), Align2::LEFT_TOP, cell.contents(), font.clone(), palette::DEFAULT_BG);
                }
            } else {
                p.rect_stroke(r, CornerRadius::same(1), Stroke::new(1.0, MUTED), StrokeKind::Inside);
            }
        }
        if sc.scrollback() > 0 {
            let label = format!("↑ {} linhas", sc.scrollback());
            let g = p.layout_no_wrap(label, ui_font(11.5), MUTED);
            let br =
                Rect::from_min_size(pos2(inner.right() - g.size().x - 16.0, inner.top()), g.size() + vec2(12.0, 6.0));
            p.rect_filled(br, CornerRadius::same(4), RAISED);
            p.galley(br.min + vec2(6.0, 3.0), g, MUTED);
        }
    });
}
