//! Estado e trabalhos em segundo plano das ferramentas: agentes de IA, scripts,
//! busca, uso de recursos dos terminais, Docker e emuladores Android.

use std::sync::Mutex;

use crate::domain::agents::{self, Agent};
use crate::domain::android::{self, AvdSettings, DeviceProfile};
use crate::domain::docker::{self, Snapshot};
use crate::domain::scripts::{self, Script};
use crate::domain::search::{self, Match};
use crate::platform::procstat::{Monitor, Usage};
use crate::platform::update;
use crate::ui::prelude::*;
use std::sync::atomic::AtomicU64;

/// Tela central: o projeto selecionado ou uma das telas globais.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    Project,
    Docker,
    Android,
}

#[derive(Default)]
pub(crate) struct GrepState {
    pub open: bool,
    pub query: String,
    /// Consulta da última busca enviada (para saber se os resultados estão em dia).
    pub searched: String,
    pub seq: u64,
    pub running: bool,
    pub results: Option<Result<Arc<Vec<Match>>, String>>,
    pub cursor: usize,
}

/// Formulário de criar/editar emulador.
pub(crate) struct AvdForm {
    /// `None` = criando um novo.
    pub editing: Option<(String, PathBuf)>,
    pub name: String,
    pub image: usize,
    pub device: String,
    pub settings: AvdSettings,
}

#[derive(Default)]
pub(crate) struct UpdateState {
    pub checking: bool,
    pub last_check: Option<Instant>,
    pub available: Option<update::Release>,
    pub dialog: bool,
    /// Bytes baixados enquanto o download está em andamento.
    pub downloading: Option<Arc<AtomicU64>>,
    pub error: Option<String>,
}

pub(crate) type UsageMap = Arc<Mutex<HashMap<u32, Usage>>>;

pub(crate) struct Tools {
    pub agents: Vec<Agent>,
    pub generating_commit: bool,
    pub scripts: HashMap<PathBuf, Arc<Vec<Script>>>,
    pub file_lists: HashMap<PathBuf, Arc<Vec<String>>>,
    pub grep: GrepState,
    pub usage_roots: Arc<Mutex<Vec<u32>>>,
    pub docker: Option<Shared<Snapshot>>,
    pub docker_polled: Option<Instant>,
    pub docker_only_project: bool,
    pub android: Option<Shared<android::State>>,
    pub android_polled: Option<Instant>,
    pub profiles: Option<Shared<Vec<DeviceProfile>>>,
    pub avd_form: Option<AvdForm>,
    pub update: UpdateState,
    pub github: crate::ui::github::Github,
}

impl Tools {
    pub fn new(github_notify: bool) -> Self {
        Self {
            agents: Agent::ALL.into_iter().filter(|a| a.installed()).collect(),
            generating_commit: false,
            scripts: HashMap::new(),
            file_lists: HashMap::new(),
            grep: GrepState::default(),
            usage_roots: Arc::default(),
            docker: None,
            docker_polled: None,
            docker_only_project: false,
            android: None,
            android_polled: None,
            profiles: None,
            avd_form: None,
            update: UpdateState::default(),
            github: crate::ui::github::Github::new(github_notify),
        }
    }
}

/// Mede CPU/RAM das árvores de processos dos terminais a cada 2 s.
pub(crate) fn spawn_usage_monitor(ctx: egui::Context, roots: Arc<Mutex<Vec<u32>>>, usage: UsageMap) {
    std::thread::spawn(move || {
        let mut m = Monitor::default();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let r = roots.lock().map(|r| r.clone()).unwrap_or_default();
            if r.is_empty() {
                continue;
            }
            let u = m.measure(&r);
            if let Ok(mut g) = usage.lock() {
                *g = u;
            }
            ctx.request_repaint();
        }
    });
}

fn global() -> PathBuf {
    PathBuf::new()
}

impl App {
    // ------------------------------------------------------------ IA

    /// Abre a CLI do agente num terminal embutido do projeto.
    pub(crate) fn open_agent(&mut self, agent: Agent) {
        self.new_terminal(self.cfg.shell, None, Some(agent.command().to_string()));
    }

    pub(crate) fn generate_commit_message(&mut self) {
        let Some(repo) = self.cfg.selected.clone() else { return };
        let agent = self.cfg.agent;
        self.tools.generating_commit = true;
        self.busy = Some(format!("{} escrevendo a mensagem…", agent.label()));
        let r = repo.clone();
        self.job(&repo, Job::CommitMsg, move || {
            Msg::CommitMessage(r.clone(), agents::generate_commit_message(&r, agent))
        });
    }

    // ------------------------------------------------------------ scripts e busca

    pub(crate) fn project_scripts(&mut self, dir: &Path) -> Arc<Vec<Script>> {
        self.tools.scripts.entry(dir.to_path_buf()).or_insert_with(|| Arc::new(scripts::detect(dir))).clone()
    }

    pub(crate) fn run_script(&mut self, s: &Script) {
        self.new_terminal(self.cfg.shell, None, Some(s.command.clone()));
    }

    pub(crate) fn load_file_list(&mut self, dir: &Path) {
        let d = dir.to_path_buf();
        self.job(dir, Job::FileList, move || Msg::FileList(d.clone(), Arc::new(search::list_files(&d))));
    }

    pub(crate) fn run_grep(&mut self) {
        let Some(dir) = self.cfg.selected.clone() else { return };
        let q = self.tools.grep.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        let g = &mut self.tools.grep;
        g.seq += 1;
        g.running = true;
        g.searched = q.clone();
        g.cursor = 0;
        let seq = g.seq;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Grep(seq, search::grep(&dir, &q)));
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------ Docker e Android

    // ------------------------------------------------------------ atualização

    pub(crate) fn check_update(&mut self, manual: bool) {
        let u = &mut self.tools.update;
        u.checking = true;
        u.last_check = Some(Instant::now());
        u.error = None;
        self.job(&global(), Job::Update, move || Msg::UpdateChecked(manual, update::check()));
    }

    /// Baixa e instala (cópia instalada) ou abre a página da release (portátil).
    pub(crate) fn apply_update(&mut self) {
        let Some(rel) = self.tools.update.available.clone() else { return };
        if !update::installed() || rel.installer.is_none() {
            let r = process::open_url(&rel.page);
            self.sys(r);
            return;
        }
        let progress = Arc::new(AtomicU64::new(0));
        self.tools.update.downloading = Some(progress.clone());
        self.tools.update.error = None;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        // repinta enquanto baixa, para a barra de progresso andar
        let ticker = ctx.clone();
        let p2 = progress.clone();
        std::thread::spawn(move || {
            while Arc::strong_count(&p2) > 1 {
                ticker.request_repaint();
                std::thread::sleep(Duration::from_millis(150));
            }
        });
        std::thread::spawn(move || {
            let _ = tx.send(Msg::UpdateDownloaded(update::download(&rel, progress)));
            ctx.request_repaint();
        });
    }

    /// Atualiza Docker/Android: rápido quando a tela está aberta, devagar no fundo
    /// (só para os contadores da barra lateral). Também procura atualizações do app.
    pub(crate) fn poll_tools(&mut self) {
        if self.cfg.auto_update
            && !self.tools.update.checking
            && self.tools.update.last_check.is_none_or(|t| t.elapsed() > Duration::from_secs(6 * 3600))
        {
            self.check_update(false);
        }
        let due = |t: Option<Instant>, secs: u64| t.is_none_or(|t| t.elapsed() > Duration::from_secs(secs));
        let docker_view = self.view == View::Docker;
        if due(self.tools.docker_polled, if docker_view { 3 } else { 30 }) {
            self.refresh_docker(docker_view);
        }
        let android_view = self.view == View::Android;
        if due(self.tools.android_polled, if android_view { 4 } else { 30 }) {
            self.refresh_android();
        }
    }

    pub(crate) fn refresh_docker(&mut self, with_stats: bool) {
        self.tools.docker_polled = Some(Instant::now());
        self.job(&global(), Job::Docker, move || Msg::Docker(docker::snapshot(with_stats).map(Arc::new)));
    }

    pub(crate) fn refresh_android(&mut self) {
        self.tools.android_polled = Some(Instant::now());
        self.job(&global(), Job::Android, || Msg::Android(android::state().map(Arc::new)));
    }

    pub(crate) fn load_profiles(&mut self) {
        if self.tools.profiles.as_ref().is_some_and(|p| p.is_ok()) {
            return;
        }
        self.job(&global(), Job::Profiles, || Msg::Profiles(android::device_profiles().map(Arc::new)));
    }

    pub(crate) fn docker_action(&mut self, a: docker::Action) {
        self.busy = Some(a.label());
        self.job(&global(), Job::Tool, move || Msg::Tool(Job::Docker, a.run()));
    }

    pub(crate) fn android_action(&mut self, a: android::Action) {
        self.busy = Some(a.label());
        self.job(&global(), Job::Tool, move || Msg::Tool(Job::Android, a.run()));
    }

    /// Trata as mensagens das ferramentas; devolve `Some(msg)` se não for dela.
    pub(crate) fn drain_tool(&mut self, m: Msg) -> Option<Msg> {
        match m {
            Msg::CommitMessage(p, res) => {
                self.inflight.remove(&(p.clone(), Job::CommitMsg));
                self.tools.generating_commit = false;
                self.busy = None;
                match res {
                    Ok(msg) if self.cfg.selected.as_ref() == Some(&p) => self.commit_msg = msg,
                    Ok(_) => {}
                    Err(e) => self.toast(e, true),
                }
            }
            Msg::Prs(p, res) => {
                self.inflight.remove(&(p.clone(), Job::Prs));
                self.tools.github.prs.insert(p, res);
            }
            Msg::TokenSaved(res) => {
                self.inflight.remove(&(PathBuf::from("*github*"), Job::Token));
                self.tools.github.saving = false;
                match res {
                    Ok(login) => {
                        self.toast(format!("GitHub conectado como @{login}"), false);
                        self.github_changed();
                    }
                    Err(e) => self.toast(e, true),
                }
            }
            Msg::FileList(p, list) => {
                self.inflight.remove(&(p.clone(), Job::FileList));
                self.tools.file_lists.insert(p, list);
            }
            Msg::Grep(seq, res) => {
                if seq == self.tools.grep.seq {
                    self.tools.grep.running = false;
                    self.tools.grep.results = Some(res.map(Arc::new));
                }
            }
            Msg::Docker(res) => {
                self.inflight.remove(&(global(), Job::Docker));
                self.tools.docker = Some(res);
            }
            Msg::Android(res) => {
                self.inflight.remove(&(global(), Job::Android));
                self.tools.android = Some(res);
            }
            Msg::Profiles(res) => {
                self.inflight.remove(&(global(), Job::Profiles));
                self.tools.profiles = Some(res);
            }
            Msg::Tool(kind, res) => {
                self.inflight.remove(&(global(), Job::Tool));
                self.busy = None;
                match res {
                    Ok(out) => {
                        let first = out.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("ok").to_string();
                        self.toast(first, false);
                    }
                    Err(e) => self.toast(e, true),
                }
                match kind {
                    Job::Android => self.refresh_android(),
                    _ => self.refresh_docker(self.view == View::Docker),
                }
            }
            Msg::UpdateChecked(manual, res) => {
                self.inflight.remove(&(global(), Job::Update));
                let u = &mut self.tools.update;
                u.checking = false;
                match res {
                    Ok(Some(r)) => {
                        u.available = Some(r);
                        // abre o diálogo só quando o usuário pediu; senão fica só o aviso na barra
                        u.dialog |= manual;
                    }
                    Ok(None) => {
                        u.available = None;
                        if manual {
                            self.toast(format!("você já está na versão mais nova ({})", update::CURRENT), false);
                        }
                    }
                    Err(e) if manual => self.toast(e, true),
                    Err(_) => {}
                }
            }
            Msg::UpdateDownloaded(res) => {
                self.tools.update.downloading = None;
                match res.and_then(|path| update::run_installer(&path)) {
                    Ok(()) => {
                        // o instalador fecha o app, troca os arquivos e abre a versão nova
                        self.cfg.save();
                        self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => self.tools.update.error = Some(e),
                }
            }
            other => return Some(other),
        }
        None
    }
}
