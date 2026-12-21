//! Estado da aplicação e orquestração (workers, polling, seleção de projeto).

use crate::platform::titlebar;
use crate::ui::commands;
use crate::ui::prelude::*;
use crate::ui::terminals::Terminals;
use crate::ui::tools::{Tools, UsageMap, View, spawn_usage_monitor};
use crate::ui::views::{PickerState, SwitchRequest};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Files,
    Changes,
    Branches,
    History,
    Pulls,
}

impl Tab {
    pub const ORDER: [Tab; 5] = [Tab::Files, Tab::Changes, Tab::Branches, Tab::History, Tab::Pulls];
}

/// Linhas de texto prontas para exibir, ou o motivo de não poder exibir.
pub(crate) type Lines = Result<Arc<Vec<String>>, String>;

pub(crate) struct Confirm {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) yes: String,
    pub(crate) op: Confirmed,
}

/// O que roda quando o usuário confirma.
#[derive(Clone)]
pub(crate) enum Confirmed {
    Git(Op),
    Docker(crate::domain::docker::Action),
    Android(crate::domain::android::Action),
    Trash(PathBuf),
}

pub(crate) struct Toast {
    pub(crate) text: String,
    pub(crate) error: bool,
    pub(crate) at: Instant,
}

#[derive(Default)]
pub(crate) struct Tree {
    pub(crate) expanded: HashSet<PathBuf>,
    pub(crate) cache: HashMap<PathBuf, Arc<Vec<Entry>>>,
    pub(crate) selected: Option<PathBuf>,
    pub(crate) preview: Option<(PathBuf, Lines)>,
    /// Rolar a árvore até o selecionado no próximo quadro (ex.: veio do Ctrl+O).
    pub(crate) scroll_to_selected: bool,
    /// Arquivo aberto para edição (texto UTF-8 de até 1 MB).
    pub(crate) editor: Option<super::editor::Editor>,
    /// Por que o arquivo em `preview` não pode ser editado.
    pub(crate) readonly: Option<String>,
    pub(crate) prompt: Option<super::editor::NamePrompt>,
}

pub struct App {
    pub(crate) cfg: Config,
    pub(crate) ctx: egui::Context,
    pub(crate) tx: Sender<Msg>,
    pub(crate) rx: Receiver<Msg>,

    pub(crate) statuses: HashMap<PathBuf, Shared<Status>>,
    pub(crate) branches: HashMap<PathBuf, Shared<BranchList>>,
    pub(crate) logs: HashMap<PathBuf, Shared<Vec<Commit>>>,
    pub(crate) inflight: HashSet<(PathBuf, Job)>,
    pub(crate) polled: HashMap<PathBuf, Instant>,
    pub(crate) last_sweep: Instant,

    pub(crate) tab: Tab,
    pub(crate) filter: String,
    pub(crate) sel_change: Option<FileChange>,
    pub(crate) diff: Option<(DiffKey, Lines)>,
    pub(crate) commit_msg: String,
    pub(crate) branch_filter: String,
    pub(crate) new_branch: String,
    pub(crate) tree: Tree,

    pub(crate) busy: Option<String>,
    pub(crate) toast: Option<Toast>,
    pub(crate) confirm: Option<Confirm>,
    pub(crate) settings_open: bool,
    pub(crate) terms: Terminals,
    pub(crate) switcher: PickerState,
    pub(crate) branch_picker: PickerState,
    pub(crate) switch_request: Option<SwitchRequest>,

    pub(crate) view: View,
    pub(crate) tools: Tools,
    pub(crate) usage: UsageMap,
    pub(crate) script_picker: PickerState,
    pub(crate) file_picker: PickerState,
    pub(crate) attention_picker: PickerState,
    /// Ação esperando a decisão sobre alterações não salvas no editor.
    pub(crate) pending: Option<super::editor::After>,
    /// Fechamento já confirmado (não pergunta de novo).
    pub(crate) quitting: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install(&cc.egui_ctx);
        titlebar::style(cc, [0x10, 0x10, 0x10], [0xb0, 0xb0, 0xb0]);
        let (tx, rx) = channel();
        let cfg = Config::load();
        let tools = Tools::new(cfg.github_notify);
        super::github::spawn_notifier(cc.egui_ctx.clone(), &tools.github);
        let usage = UsageMap::default();
        spawn_usage_monitor(cc.egui_ctx.clone(), tools.usage_roots.clone(), usage.clone());
        let mut app = Self {
            cfg,
            ctx: cc.egui_ctx.clone(),
            tx,
            rx,
            statuses: HashMap::new(),
            branches: HashMap::new(),
            logs: HashMap::new(),
            inflight: HashSet::new(),
            polled: HashMap::new(),
            last_sweep: Instant::now(),
            tab: Tab::Files,
            filter: String::new(),
            sel_change: None,
            diff: None,
            commit_msg: String::new(),
            branch_filter: String::new(),
            new_branch: String::new(),
            tree: Tree::default(),
            busy: None,
            toast: None,
            confirm: None,
            settings_open: false,
            terms: Terminals::default(),
            switcher: PickerState::default(),
            branch_picker: PickerState::default(),
            switch_request: None,
            view: View::Project,
            tools,
            usage,
            script_picker: PickerState::default(),
            file_picker: PickerState::default(),
            attention_picker: PickerState::default(),
            pending: None,
            quitting: false,
        };
        if app.cfg.selected.is_none() {
            app.cfg.selected = app.cfg.projects.first().map(|p| p.path.clone());
        }
        app.refresh_all();
        if let Some(p) = app.cfg.selected.clone() {
            app.load_side(&p);
        }
        app
    }

    pub(crate) fn selected(&self) -> Option<&Project> {
        let s = self.cfg.selected.as_ref()?;
        self.cfg.projects.iter().find(|p| &p.path == s)
    }

    // ------------------------------------------------------------ workers

    pub(crate) fn job(&mut self, repo: &Path, kind: Job, f: impl FnOnce() -> Msg + Send + 'static) {
        if !self.inflight.insert((repo.to_path_buf(), kind)) {
            return;
        }
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }

    pub(crate) fn refresh_status(&mut self, repo: &Path) {
        self.polled.insert(repo.to_path_buf(), Instant::now());
        let r = repo.to_path_buf();
        self.job(repo, Job::Status, move || {
            let res = if git::is_repo(&r) { git::status(&r).map(Arc::new) } else { Err("sem git".into()) };
            Msg::Status(r, res)
        });
    }

    pub(crate) fn load_side(&mut self, repo: &Path) {
        self.refresh_status(repo);
        if !git::is_repo(repo) {
            return;
        }
        let r = repo.to_path_buf();
        self.job(repo, Job::Branches, move || Msg::Branches(r.clone(), git::branch_list(&r).map(Arc::new)));
        let r = repo.to_path_buf();
        self.job(repo, Job::Log, move || Msg::Log(r.clone(), git::log(&r).map(Arc::new)));
    }

    pub(crate) fn refresh_all(&mut self) {
        self.last_sweep = Instant::now();
        let paths: Vec<PathBuf> = self.cfg.projects.iter().map(|p| p.path.clone()).collect();
        for p in paths {
            self.refresh_status(&p);
        }
    }

    pub(crate) fn run_op(&mut self, op: Op) {
        let Some(repo) = self.cfg.selected.clone() else { return };
        if self.inflight.contains(&(repo.clone(), Job::Op)) {
            self.toast("aguarde a operação atual terminar", true);
            return;
        }
        let label = op.label();
        self.busy = Some(label.clone());
        let r = repo.clone();
        let refs = op.touches_refs();
        self.job(&repo, Job::Op, move || {
            let res = op.run(&r);
            let tag = if refs { format!("refs:{label}") } else { label };
            Msg::Op(r, tag, res)
        });
    }

    pub(crate) fn request_diff(&mut self, f: &FileChange) {
        let Some(repo) = self.cfg.selected.clone() else { return };
        let key = DiffKey { repo: repo.clone(), area: f.area, path: f.path.clone() };
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let f = f.clone();
        std::thread::spawn(move || {
            let res = git::diff(&repo, &f).map(|s| Arc::new(files::to_lines(&s)));
            let _ = tx.send(Msg::Diff(key, res));
            ctx.request_repaint();
        });
    }

    pub(crate) fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            let Some(m) = self.drain_tool(m) else { continue };
            match m {
                Msg::Status(p, s) => {
                    self.inflight.remove(&(p.clone(), Job::Status));
                    let is_sel = self.cfg.selected.as_ref() == Some(&p);
                    if is_sel {
                        let old: HashSet<String> = self.status_files(&p);
                        let new: HashSet<String> =
                            s.as_ref().map(|s| s.files.iter().map(|f| f.path.clone()).collect()).unwrap_or_default();
                        if old != new {
                            self.tree.cache.clear();
                        }
                        // o arquivo selecionado pode ter mudado: recarrega o diff
                        if let (Some(f), Ok(st)) = (self.sel_change.clone(), s.as_ref()) {
                            match st.files.iter().find(|x| x.path == f.path && x.area == f.area) {
                                Some(_) => self.request_diff(&f),
                                None => {
                                    self.sel_change = None;
                                    self.diff = None;
                                }
                            }
                        }
                    }
                    self.statuses.insert(p, s);
                }
                Msg::Branches(p, b) => {
                    self.inflight.remove(&(p.clone(), Job::Branches));
                    self.branches.insert(p, b);
                }
                Msg::Log(p, l) => {
                    self.inflight.remove(&(p.clone(), Job::Log));
                    self.logs.insert(p, l);
                }
                Msg::Diff(k, d) => {
                    let want = self.sel_change.as_ref().is_some_and(|f| {
                        Some(&k.repo) == self.cfg.selected.as_ref() && f.path == k.path && f.area == k.area
                    });
                    if want {
                        self.diff = Some((k, d));
                    }
                }
                Msg::Op(p, tag, res) => {
                    self.inflight.remove(&(p.clone(), Job::Op));
                    self.busy = None;
                    let (refs, label) = match tag.strip_prefix("refs:") {
                        Some(l) => (true, l.to_string()),
                        None => (false, tag),
                    };
                    match res {
                        Ok(out) => {
                            let first = out.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
                            if refs {
                                self.toast(if first.is_empty() { format!("ok: {label}") } else { first }, false);
                            }
                        }
                        Err(e) => self.toast(e, true),
                    }
                    if refs {
                        self.load_side(&p);
                        self.tree.cache.clear();
                    } else {
                        self.refresh_status(&p);
                    }
                }
                _ => {}
            }
        }
    }

    pub(crate) fn status_files(&self, p: &Path) -> HashSet<String> {
        match self.statuses.get(p) {
            Some(Ok(s)) => s.files.iter().map(|f| f.path.clone()).collect(),
            _ => HashSet::new(),
        }
    }

    pub(crate) fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.toast = Some(Toast { text: text.into(), error, at: Instant::now() });
    }

    pub(crate) fn sys(&mut self, r: Result<(), String>) {
        if let Err(e) = r {
            self.toast(e, true);
        }
    }

    // ------------------------------------------------------------ projetos

    pub(crate) fn select(&mut self, path: PathBuf) {
        if self.cfg.selected.as_ref() == Some(&path) {
            return;
        }
        if !self.guard_unsaved(super::editor::After::Project(path.clone())) {
            return;
        }
        self.view = View::Project;
        self.cfg.selected = Some(path.clone());
        self.sel_change = None;
        self.diff = None;
        self.commit_msg.clear();
        self.tree = Tree::default();
        self.cfg.save();
        self.load_side(&path);
    }

    pub(crate) fn add_project(&mut self, path: PathBuf) -> bool {
        if !path.is_dir() || self.cfg.projects.iter().any(|p| p.path == path) {
            return false;
        }
        let name =
            path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
        self.cfg.projects.push(Project { name, path: path.clone(), pinned: false });
        self.refresh_status(&path);
        true
    }

    pub(crate) fn pick_project(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("Adicionar projeto").pick_folder()
            && self.add_project(dir.clone())
        {
            self.cfg.save();
            self.select(dir);
        }
    }

    pub(crate) fn scan_folder(&mut self) {
        let Some(root) = rfd::FileDialog::new().set_title("Escanear pasta por repositórios git").pick_folder() else {
            return;
        };
        let found = files::find_repos(&root, 2);
        let n = found.into_iter().filter(|p| self.add_project(p.clone())).count();
        self.cfg.save();
        self.toast(
            match n {
                0 => "nenhum repositório novo encontrado".to_string(),
                1 => "1 projeto adicionado".to_string(),
                n => format!("{n} projetos adicionados"),
            },
            false,
        );
    }

    /// Abre um terminal numa janela externa (Windows Terminal, PowerShell...).
    pub(crate) fn open_external(&mut self, dir: &Path, cmd: Option<&str>) {
        let r = shell::open_external(self.cfg.shell, dir, cmd);
        self.sys(r);
    }

    /// Projetos na ordem em que aparecem na barra lateral (fixados primeiro).
    pub(crate) fn project_order(&self) -> Vec<PathBuf> {
        let mut v: Vec<&Project> = self.cfg.projects.iter().collect();
        v.sort_by_key(|p| !p.pinned);
        v.into_iter().map(|p| p.path.clone()).collect()
    }

    fn step_project(&mut self, delta: i32) {
        let order = self.project_order();
        if order.is_empty() {
            return;
        }
        let cur = self.cfg.selected.as_ref().and_then(|s| order.iter().position(|p| p == s)).unwrap_or(0) as i32;
        let next = (cur + delta).rem_euclid(order.len() as i32) as usize;
        self.select(order[next].clone());
    }
}

// ---------------------------------------------------------------- loop principal

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.drain();
        let ctx = ui.ctx().clone();
        if let Some(p) = self.cfg.selected.clone() {
            self.restore_terminals(&p);
        }

        // polling: projeto ativo a cada 3s, todos a cada 45s (só com a janela focada)
        let focused = ctx.input(|i| i.focused);
        if focused {
            if let Some(p) = self.cfg.selected.clone()
                && self.polled.get(&p).is_none_or(|t| t.elapsed() > Duration::from_secs(3))
            {
                self.refresh_status(&p);
            }
            if self.last_sweep.elapsed() > Duration::from_secs(45) {
                self.refresh_all();
            }
        }
        ctx.request_repaint_after(Duration::from_millis(1000));

        if self.terms.reap() {
            ctx.request_repaint();
        }
        let pids: Vec<u32> = self.terms.sessions.values().flatten().filter_map(|s| s.pid()).collect();
        if let Ok(mut r) = self.tools.usage_roots.lock() {
            *r = pids;
        }
        if focused {
            self.poll_tools();
        }
        for cmd in commands::poll(&ctx) {
            self.run_command(cmd);
        }
        self.dropped_files(&ctx);

        egui::Panel::bottom("statusbar")
            .exact_size(26.0)
            .frame(egui::Frame::new().fill(SIDEBAR).inner_margin(Margin::symmetric(12, 0)))
            .show(ui, |ui| self.statusbar(ui));

        egui::Panel::left("sidebar")
            .resizable(true)
            .default_size(self.cfg.sidebar_width)
            .min_size(210.0)
            .max_size(420.0)
            .frame(egui::Frame::new().fill(SIDEBAR).stroke(Stroke::new(1.0, LINE)))
            .show(ui, |ui| self.sidebar(ui));

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| match self.view {
            View::Project => self.main(ui),
            View::Docker => self.docker_view(ui),
            View::Android => self.android_view(ui),
        });

        self.confirm_dialog(&ctx);
        self.settings(&ctx);
        self.switcher(&ctx);
        self.branch_picker(&ctx);
        self.switch_dialog(&ctx);
        self.script_palette(&ctx);
        self.file_palette(&ctx);
        self.attention_palette(&ctx);
        self.grep_dialog(&ctx);
        self.avd_dialog(&ctx);
        self.update_dialog(&ctx);

        self.unsaved_dialog(&ctx);
        self.name_dialog(&ctx);

        self.sync_saved_terminals();
        self.intercept_close(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            self.cfg.save();
        }
    }
}

impl App {
    pub(crate) fn run_command(&mut self, cmd: Command) {
        match cmd {
            Command::QuickSwitch => self.open_switcher(),
            Command::SwitchBranch => self.open_branch_picker(),
            Command::Settings => self.settings_open = !self.settings_open,
            Command::PrevProject => self.step_project(-1),
            Command::NextProject => self.step_project(1),
            Command::Tab(i) => {
                self.view = View::Project;
                self.tab = Tab::ORDER[i.min(Tab::ORDER.len() - 1)];
            }
            Command::Attention => self.attention_picker = PickerState::open(),
            Command::Docker => self.view = if self.view == View::Docker { View::Project } else { View::Docker },
            Command::Android => self.view = if self.view == View::Android { View::Project } else { View::Android },
            _ => {}
        }
        let Some(p) = self.cfg.selected.clone() else { return };
        match cmd {
            Command::ToggleTerminal => self.toggle_terminal(),
            Command::NewTerminal => self.new_terminal(self.cfg.shell, None, None),
            Command::CloseTerminal => self.close_terminal(None),
            Command::NextTerminal => self.cycle_terminal(1),
            Command::PrevTerminal => self.cycle_terminal(-1),
            Command::ExternalTerminal => self.open_external(&p, None),
            Command::Explorer => {
                let r = process::open_explorer(&p);
                self.sys(r);
            }
            Command::Editor => {
                let r = process::open_editor(&self.cfg.editor, &p);
                self.sys(r);
            }
            Command::Refresh => {
                self.load_side(&p);
                self.tree.cache.clear();
                self.tools.scripts.remove(&p);
                self.tools.file_lists.remove(&p);
            }
            Command::RunScript => self.script_picker = PickerState::open(),
            Command::FindFile => {
                self.load_file_list(&p);
                self.file_picker = PickerState::open();
            }
            Command::FindText => {
                self.tools.grep.open = true;
            }
            Command::Agent => {
                let a = self.cfg.agent;
                self.open_agent(a);
            }
            _ => {}
        }
    }

    pub(crate) fn dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect()
        });
        let mut last = None;
        for p in dropped {
            if p.is_dir() && self.add_project(p.clone()) {
                last = Some(p);
            }
        }
        if let Some(p) = last {
            self.cfg.save();
            self.select(p);
        }
    }
}
