//! Editor de texto da aba Arquivos: alterar, salvar (Ctrl+S), descartar, e
//! criar/renomear/excluir arquivos pela árvore. Nada com alterações não salvas
//! se perde: trocar de arquivo, de projeto ou fechar o app pergunta antes.

use std::time::SystemTime;

use crate::domain::files::TextFile;
use crate::ui::prelude::*;

const DISK_CHECK: Duration = Duration::from_secs(1);

pub(crate) struct Editor {
    pub path: PathBuf,
    pub text: String,
    saved: String,
    crlf: bool,
    bom: bool,
    /// Data de modificação do arquivo quando foi lido/salvo por último.
    modified: Option<SystemTime>,
    /// O arquivo mudou (ou sumiu) fora do devvo enquanto havia alterações aqui.
    pub disk_changed: bool,
    /// "Manter a minha versão": precisa salvar mesmo sem diferença no texto.
    unsynced: bool,
    checked: Instant,
}

impl Editor {
    fn open(path: &Path) -> Result<Self, String> {
        let TextFile { text, crlf, bom, modified } = files::read_text(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            saved: text.clone(),
            text,
            crlf,
            bom,
            modified,
            disk_changed: false,
            unsynced: false,
            checked: Instant::now(),
        })
    }

    pub fn dirty(&self) -> bool {
        self.unsynced || self.text != self.saved
    }

    fn line_ending(&self) -> &'static str {
        if self.crlf { "CRLF" } else { "LF" }
    }
}

/// O que fazer depois que o usuário decidir sobre as alterações não salvas.
#[derive(Clone, Debug)]
pub(crate) enum After {
    Open(PathBuf),
    Project(PathBuf),
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NameKind {
    File,
    Folder,
    Rename,
}

/// Caixa "nome do arquivo". `target` é a pasta (criar) ou o item (renomear).
pub(crate) struct NamePrompt {
    pub kind: NameKind,
    pub target: PathBuf,
    pub name: String,
    pub error: Option<String>,
    pub fresh: bool,
}

impl App {
    fn has_unsaved(&self) -> bool {
        self.tree.editor.as_ref().is_some_and(Editor::dirty)
    }

    /// `true` se pode seguir agora; senão guarda `after` e pergunta antes.
    pub(crate) fn guard_unsaved(&mut self, after: After) -> bool {
        if !self.has_unsaved() {
            return true;
        }
        self.pending = Some(after);
        false
    }

    /// Mostra o arquivo: editável quando é texto UTF-8 de até 1 MB; senão,
    /// pré-visualização somente leitura.
    pub(crate) fn open_file(&mut self, path: &Path) {
        if self.tree.editor.as_ref().is_some_and(|e| e.path == path) {
            self.tree.selected = Some(path.to_path_buf());
            return;
        }
        if !self.guard_unsaved(After::Open(path.to_path_buf())) {
            return;
        }
        self.tree.selected = Some(path.to_path_buf());
        match Editor::open(path) {
            Ok(e) => {
                self.tree.editor = Some(e);
                self.tree.preview = None;
                self.tree.readonly = None;
            }
            Err(why) => {
                self.tree.editor = None;
                self.tree.preview = Some((path.to_path_buf(), files::preview(path).map(Arc::new)));
                self.tree.readonly = Some(why);
            }
        }
    }

    /// Grava o editor. Se o arquivo mudou no disco desde a leitura, não
    /// sobrescreve: mostra o aviso para você escolher.
    pub(crate) fn save_editor(&mut self) -> bool {
        let Some(ed) = self.tree.editor.as_mut() else { return true };
        if files::modified(&ed.path) != ed.modified && !ed.disk_changed {
            ed.disk_changed = true;
            self.toast("o arquivo mudou fora do devvo: recarregue ou mantenha a sua versão", true);
            return false;
        }
        if ed.disk_changed {
            self.toast("escolha antes: recarregar do disco ou manter a sua versão", true);
            return false;
        }
        match files::write_text(&ed.path, &ed.text, ed.crlf, ed.bom) {
            Ok(m) => {
                ed.saved = ed.text.clone();
                ed.modified = m;
                ed.unsynced = false;
                let name = ed.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                self.toast(format!("{name} salvo"), false);
                self.after_fs_change();
                true
            }
            Err(e) => {
                self.toast(e, true);
                false
            }
        }
    }

    fn reload_editor(&mut self) {
        let Some(path) = self.tree.editor.as_ref().map(|e| e.path.clone()) else { return };
        self.tree.editor = None;
        self.open_file(&path);
    }

    /// Depois de mexer em arquivos: relê a árvore e o status do git.
    fn after_fs_change(&mut self) {
        self.tree.cache.clear();
        if let Some(p) = self.cfg.selected.clone() {
            self.refresh_status(&p);
        }
    }

    /// Relê o arquivo se mudou fora do devvo e não há nada seu a perder.
    fn watch_disk(&mut self) {
        let Some(ed) = self.tree.editor.as_mut() else { return };
        if ed.checked.elapsed() < DISK_CHECK || ed.disk_changed {
            return;
        }
        ed.checked = Instant::now();
        if files::modified(&ed.path) == ed.modified {
            return;
        }
        if ed.dirty() || !ed.path.is_file() {
            ed.disk_changed = true;
        } else {
            self.reload_editor();
        }
    }

    pub(crate) fn resolve_pending(&mut self, save: bool) {
        let Some(after) = self.pending.take() else { return };
        if save && !self.save_editor() {
            return;
        }
        self.tree.editor = None;
        match after {
            After::Open(p) => self.open_file(&p),
            After::Project(p) => self.select(p),
            After::Quit => {
                self.quitting = true;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Fechar a janela com alterações não salvas: cancela e pergunta.
    pub(crate) fn intercept_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && self.has_unsaved() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(After::Quit);
        }
    }

    pub(crate) fn unsaved_dialog(&mut self, ctx: &egui::Context) {
        if self.pending.is_none() {
            return;
        }
        let name = self
            .tree
            .editor
            .as_ref()
            .and_then(|e| e.path.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let mut choice = None;
        let m = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(format!("Salvar as alterações em {name}?")).font(strong(16.0)).color(TEXT));
            ui.add_space(6.0);
            ui.label(RichText::new("Se não salvar, o que você mudou se perde.").color(MUTED));
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save = ui.add(egui::Button::new(RichText::new("Salvar").color(BG)).fill(ACCENT));
                if save.clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                    choice = Some(Some(true));
                }
                if ui.button("Não salvar").clicked() {
                    choice = Some(Some(false));
                }
                if ui.button("Cancelar").clicked() {
                    choice = Some(None);
                }
            });
        });
        if m.should_close() && choice.is_none() {
            choice = Some(None);
        }
        match choice {
            Some(Some(save)) => self.resolve_pending(save),
            Some(None) => self.pending = None,
            None => {}
        }
    }

    // ------------------------------------------------------------ árvore

    pub(crate) fn ask_name(&mut self, kind: NameKind, target: PathBuf) {
        let name = match kind {
            NameKind::Rename => target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            _ => String::new(),
        };
        self.tree.prompt = Some(NamePrompt { kind, target, name, error: None, fresh: true });
    }

    pub(crate) fn name_dialog(&mut self, ctx: &egui::Context) {
        let Some(p) = self.tree.prompt.as_mut() else { return };
        let title = match p.kind {
            NameKind::File => "Novo arquivo",
            NameKind::Folder => "Nova pasta",
            NameKind::Rename => "Renomear",
        };
        let base = match p.kind {
            NameKind::Rename => p.target.parent().unwrap_or(&p.target),
            _ => &p.target,
        };
        let root = self.cfg.selected.clone().unwrap_or_default();
        let place = base.strip_prefix(&root).map(|r| r.display().to_string()).unwrap_or_default();
        let place = if place.is_empty() { "raiz do projeto".to_string() } else { place };
        let mut submit = false;
        let mut cancel = false;
        let m = egui::Modal::new(egui::Id::unique("name_prompt")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(title).font(strong(16.0)).color(TEXT));
            ui.label(RichText::new(format!("em {place}")).color(FAINT).small());
            ui.add_space(8.0);
            let r = ui.add(
                egui::TextEdit::singleline(&mut p.name)
                    .desired_width(f32::INFINITY)
                    .hint_text(if p.kind == NameKind::Folder { "nome-da-pasta" } else { "arquivo.ext" }),
            );
            if std::mem::take(&mut p.fresh) {
                r.request_focus();
                // ao renomear, seleciona só o nome (sem a extensão), como no Explorer
                if p.kind == NameKind::Rename
                    && let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), r.id)
                {
                    let stem = p.name.rfind('.').filter(|&i| i > 0).unwrap_or(p.name.len());
                    let range = egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(p.name[..stem].chars().count()),
                    );
                    st.cursor.set_char_range(Some(range));
                    st.store(ui.ctx(), r.id);
                }
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit = true;
            }
            if let Some(e) = &p.error {
                ui.add_space(4.0);
                ui.label(RichText::new(e).color(DELETED).small());
            }
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let verb = if p.kind == NameKind::Rename { "Renomear" } else { "Criar" };
                if ui.add(egui::Button::new(RichText::new(verb).color(BG)).fill(ACCENT)).clicked() {
                    submit = true;
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
        });
        if cancel || m.should_close() {
            self.tree.prompt = None;
            return;
        }
        if !submit {
            return;
        }
        let (kind, target, name) = (p.kind, p.target.clone(), p.name.clone());
        let result = match kind {
            NameKind::File => files::create(&target, &name, false),
            NameKind::Folder => files::create(&target, &name, true),
            NameKind::Rename => self.rename_path(&target, &name),
        };
        match result {
            Ok(path) => {
                self.tree.prompt = None;
                if let Some(dir) = path.parent() {
                    self.tree.expanded.insert(dir.to_path_buf());
                }
                self.after_fs_change();
                if kind == NameKind::File {
                    self.open_file(&path);
                }
                self.tree.selected = Some(path);
                self.tree.scroll_to_selected = true;
            }
            Err(e) => {
                if let Some(p) = self.tree.prompt.as_mut() {
                    p.error = Some(e);
                }
            }
        }
    }

    /// Renomeia e mantém o editor apontando para o lugar novo.
    fn rename_path(&mut self, from: &Path, name: &str) -> Result<PathBuf, String> {
        let to = files::rename(from, name)?;
        if let Some(ed) = self.tree.editor.as_mut()
            && let Ok(rest) = ed.path.strip_prefix(from)
        {
            ed.path = if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) };
            ed.modified = files::modified(&ed.path);
        }
        let moved: Vec<PathBuf> = self.tree.expanded.iter().filter(|p| p.starts_with(from)).cloned().collect();
        for p in moved {
            self.tree.expanded.remove(&p);
            if let Ok(rest) = p.strip_prefix(from) {
                self.tree.expanded.insert(to.join(rest));
            }
        }
        Ok(to)
    }

    pub(crate) fn confirm_trash(&mut self, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let what = if path.is_dir() { "a pasta" } else { "o arquivo" };
        self.confirm = Some(Confirm {
            title: format!("Excluir {name}?"),
            body: format!("Manda {what} para a Lixeira; dá para restaurar pelo Explorer."),
            yes: "Mandar para a Lixeira".into(),
            op: Confirmed::Trash(path),
        });
    }

    pub(crate) fn trash(&mut self, path: PathBuf) {
        match crate::platform::trash::to_recycle_bin(&path) {
            Ok(()) => {
                if self.tree.editor.as_ref().is_some_and(|e| e.path.starts_with(&path)) {
                    self.tree.editor = None;
                }
                if self.tree.preview.as_ref().is_some_and(|(p, _)| p.starts_with(&path)) {
                    self.tree.preview = None;
                }
                if self.tree.selected.as_ref().is_some_and(|p| p.starts_with(&path)) {
                    self.tree.selected = None;
                }
                self.after_fs_change();
                self.toast("enviado para a Lixeira", false);
            }
            Err(e) => self.toast(e, true),
        }
    }

    // ------------------------------------------------------------ editor

    pub(crate) fn editor_view(&mut self, ui: &mut Ui, project: &Project) {
        self.watch_disk();
        let editor_id = egui::Id::unique("file_editor");
        let focused = ui.ctx().memory(|m| m.focused());
        if self.has_unsaved()
            && (focused.is_none() || focused == Some(editor_id))
            && ui.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::S)))
        {
            self.save_editor();
        }
        let Some(ed) = self.tree.editor.as_ref() else { return };
        let (path, dirty, disk_changed, gone) = (ed.path.clone(), ed.dirty(), ed.disk_changed, !ed.path.is_file());
        let ending = ed.line_ending();

        let mut save = false;
        let mut discard = false;
        let mut keep_mine = false;
        egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let rel = path.strip_prefix(&project.path).unwrap_or(&path).display().to_string();
                ui.label(RichText::new(rel).font(mono(12.5)).color(TEXT));
                if dirty {
                    ui.label(RichText::new("●").color(MODIFIED)).on_hover_text("alterações não salvas");
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Explorer").clicked() {
                        let r = process::reveal(&path);
                        self.sys(r);
                    }
                    if ui.small_button("Editor").clicked() {
                        let r = process::open_editor(&self.cfg.editor, &path);
                        self.sys(r);
                    }
                    ui.label(RichText::new(ending).color(FAINT).small())
                        .on_hover_text("quebra de linha do arquivo; é mantida ao salvar");
                    ui.add_space(6.0);
                    if dirty {
                        let s = ui.add(egui::Button::new(RichText::new("Salvar").color(BG)).fill(ACCENT).small());
                        if s.on_hover_text("Ctrl+S").clicked() {
                            save = true;
                        }
                        if ui.small_button("Descartar").on_hover_text("volta ao que está no disco").clicked() {
                            discard = true;
                        }
                    }
                });
            });
        });
        if disk_changed {
            egui::Frame::new().fill(Color32::from_rgb(0x2a, 0x22, 0x12)).inner_margin(Margin::symmetric(14, 6)).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let msg = if gone {
                            "O arquivo foi apagado ou movido fora do devvo."
                        } else {
                            "O arquivo mudou fora do devvo (outro editor, git, formatador…)."
                        };
                        ui.label(RichText::new(msg).color(MODIFIED));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Manter a minha versão").clicked() {
                                keep_mine = true;
                            }
                            if !gone && ui.small_button("Recarregar do disco").clicked() {
                                discard = true;
                            }
                        });
                    });
                },
            );
        }
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));

        if keep_mine && let Some(ed) = self.tree.editor.as_mut() {
            ed.disk_changed = false;
            ed.modified = files::modified(&ed.path);
            // o próximo Salvar grava por cima
            ed.unsynced = true;
        }
        if discard {
            self.reload_editor();
        }
        if save {
            self.save_editor();
        }

        let Some(ed) = self.tree.editor.as_mut() else { return };
        let font = mono(12.5);
        let row_h = ui.fonts_mut(|f| f.row_height(&font));
        let lines = ed.text.matches('\n').count() + 1;
        let gutter = (lines.ilog10() as f32 + 1.0) * 7.6 + 24.0;
        let top = 6.0;
        egui::ScrollArea::both().id_salt(("editor", &ed.path)).auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let height = lines as f32 * row_h + top * 2.0;
                let (g, _) = ui.allocate_exact_size(vec2(gutter, height.max(ui.available_height())), Sense::hover());
                let clip = ui.clip_rect();
                let first = ((clip.top() - g.top() - top) / row_h).floor().max(0.0) as usize;
                let last = (((clip.bottom() - g.top() - top) / row_h).ceil().max(0.0) as usize + 1).min(lines);
                let painter = ui.painter();
                for i in first..last {
                    let y = g.top() + top + i as f32 * row_h;
                    painter.text(
                        pos2(g.right() - 12.0, y),
                        Align2::RIGHT_TOP,
                        (i + 1).to_string(),
                        font.clone(),
                        FAINT,
                    );
                }
                let layout_font = font.clone();
                let mut layouter = move |ui: &Ui, buf: &dyn egui::TextBuffer, _wrap: f32| {
                    let job = LayoutJob::simple(
                        buf.as_str().to_owned(),
                        layout_font.clone(),
                        Color32::from_rgb(0xd4, 0xd4, 0xd4),
                        f32::INFINITY,
                    );
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                egui::TextEdit::multiline(&mut ed.text)
                    .id(editor_id)
                    .code_editor()
                    .font(font.clone())
                    .frame(egui::Frame::NONE)
                    .margin(Margin { left: 4, right: 24, top: top as i8, bottom: top as i8 })
                    .desired_width(ui.available_width())
                    .desired_rows(1)
                    .layouter(&mut layouter)
                    .show(ui);
            });
        });
    }

    /// Prévia somente leitura (binário, grande demais, codificação não UTF-8).
    pub(crate) fn readonly_view(&mut self, ui: &mut Ui, project: &Project) {
        let Some((path, prev)) = self.tree.preview.clone() else { return };
        egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let rel = path.strip_prefix(&project.path).unwrap_or(&path).display().to_string();
                ui.label(RichText::new(rel).font(mono(12.5)).color(TEXT));
                if let Some(why) = &self.tree.readonly {
                    ui.label(RichText::new("somente leitura").color(FAINT).small()).on_hover_text(why);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Abrir").clicked() {
                        let r = process::open_default(&path);
                        self.sys(r);
                    }
                    if ui.small_button("Editor").clicked() {
                        let r = process::open_editor(&self.cfg.editor, &path);
                        self.sys(r);
                    }
                    if ui.small_button("Explorer").clicked() {
                        let r = process::reveal(&path);
                        self.sys(r);
                    }
                });
            });
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));
        match prev {
            Ok(lines) => code_view(ui, &lines, true, false),
            Err(e) => {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(e).color(MUTED)));
            }
        }
    }
}
