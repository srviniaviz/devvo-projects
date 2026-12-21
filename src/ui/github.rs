//! GitHub na UI: conta conectada, PRs por projeto e a thread que transforma
//! notificações do GitHub em notificações do Windows.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::domain::github::{self, PrList, Repo};
use crate::platform::github::{self as api, Source};
use crate::platform::toast;
use crate::ui::prelude::*;

/// Mostrar de uma vez no máximo isso; acima vira um resumo.
const MAX_TOASTS: usize = 3;
const PR_REFRESH: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(crate) struct Account {
    pub login: Option<String>,
    pub source: Option<Source>,
    pub error: Option<String>,
    pub unread: usize,
    /// Já tentou conectar pelo menos uma vez.
    pub checked: bool,
}

pub(crate) struct Github {
    pub account: Arc<Mutex<Account>>,
    pub notify: Arc<AtomicBool>,
    /// Pede para a thread reler o token e consultar já.
    pub wake: Arc<AtomicBool>,
    pub prs: HashMap<PathBuf, Result<(Repo, Arc<PrList>), String>>,
    pub polled: HashMap<PathBuf, Instant>,
    pub token_input: String,
    pub saving: bool,
}

impl Github {
    pub fn new(notify: bool) -> Self {
        Self {
            account: Arc::default(),
            notify: Arc::new(AtomicBool::new(notify)),
            wake: Arc::new(AtomicBool::new(false)),
            prs: HashMap::new(),
            polled: HashMap::new(),
            token_input: String::new(),
            saving: false,
        }
    }
}

/// Espera `secs` segundos, saindo antes se alguém pedir (`wake`).
fn nap(secs: u64, wake: &AtomicBool) -> bool {
    for _ in 0..secs {
        if wake.swap(false, Ordering::SeqCst) {
            return true;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    false
}

/// Roda o tempo todo, com a janela em foco ou não: consulta as notificações
/// do GitHub e mostra as novas na central do Windows.
pub(crate) fn spawn_notifier(ctx: egui::Context, gh: &Github) {
    let (account, notify, wake) = (gh.account.clone(), gh.notify.clone(), gh.wake.clone());
    std::thread::Builder::new()
        .name("github".into())
        .spawn(move || {
            let mut seen: HashSet<(String, String)> = HashSet::new();
            let mut seeded = false;
            let mut last_modified: Option<String> = None;
            let mut login: Option<(String, Source)> = None;
            loop {
                let Some((token, source)) = api::token() else {
                    *account.lock().unwrap() = Account { checked: true, ..Default::default() };
                    ctx.request_repaint();
                    nap(120, &wake);
                    login = None;
                    continue;
                };
                if login.as_ref().is_none_or(|(_, s)| *s != source) {
                    match api::viewer(&token) {
                        Ok(l) => login = Some((l, source)),
                        Err(e) => {
                            let mut a = account.lock().unwrap();
                            *a = Account { source: Some(source), error: Some(e), checked: true, ..Default::default() };
                            drop(a);
                            ctx.request_repaint();
                            nap(300, &wake);
                            continue;
                        }
                    }
                }
                {
                    let mut a = account.lock().unwrap();
                    a.login = login.as_ref().map(|(l, _)| l.clone());
                    a.source = Some(source);
                    a.error = None;
                    a.checked = true;
                }
                ctx.request_repaint();

                let mut wait = 60;
                if notify.load(Ordering::SeqCst) {
                    match api::notifications(&token, last_modified.as_deref()) {
                        Ok(poll) => {
                            wait = poll.interval.max(60);
                            last_modified = poll.last_modified;
                            if let Some(list) = poll.list {
                                // na primeira consulta só aprende o que já existia
                                if seeded {
                                    show(&github::fresh(&list, &seen));
                                }
                                seeded = true;
                                seen = list.iter().map(|n| n.key()).collect();
                                account.lock().unwrap().unread = list.len();
                                ctx.request_repaint();
                            }
                        }
                        Err(e) => {
                            account.lock().unwrap().error = Some(e);
                            ctx.request_repaint();
                        }
                    }
                }
                if nap(wait, &wake) {
                    // token pode ter mudado: reconecta e baixa tudo de novo
                    login = None;
                    last_modified = None;
                }
            }
        })
        .expect("thread do GitHub");
}

fn show(new: &[&github::Notification]) {
    if new.len() > MAX_TOASTS {
        let repos: HashSet<&str> = new.iter().map(|n| n.repo.as_str()).collect();
        let body = format!("{} novas em {} repositório(s)", new.len(), repos.len());
        let _ = toast::show("GitHub", &body, "https://github.com/notifications");
        return;
    }
    for n in new {
        let title = format!("{} · {}", n.repo, github::reason_label(&n.reason));
        let _ = toast::show(&title, &n.title, &n.url);
    }
}

impl App {
    pub(crate) fn refresh_prs(&mut self, project: &Path) {
        self.tools.github.polled.insert(project.to_path_buf(), Instant::now());
        let p = project.to_path_buf();
        self.job(project, Job::Prs, move || {
            let res = (|| {
                let repo = api::repo_of(&p)?;
                let (token, _) = api::token().ok_or("conecte o GitHub para ver as pull requests")?;
                let list = api::pull_requests(&token, &repo)?;
                Ok((repo, Arc::new(list)))
            })();
            Msg::Prs(p, res)
        });
    }

    pub(crate) fn poll_prs(&mut self, project: &Path) {
        let stale = self.tools.github.polled.get(project).is_none_or(|t| t.elapsed() > PR_REFRESH);
        if stale && !self.inflight.contains(&(project.to_path_buf(), Job::Prs)) {
            self.refresh_prs(project);
        }
    }

    pub(crate) fn save_github_token(&mut self) {
        let token = std::mem::take(&mut self.tools.github.token_input);
        self.tools.github.saving = true;
        self.job(Path::new("*github*"), Job::Token, move || Msg::TokenSaved(api::save_token(&token)));
    }

    pub(crate) fn forget_github_token(&mut self) {
        api::forget_token();
        self.github_changed();
        self.toast("token removido do devvo", false);
    }

    /// Token mudou: a thread reconecta e as PRs são buscadas de novo.
    pub(crate) fn github_changed(&mut self) {
        self.tools.github.wake.store(true, Ordering::SeqCst);
        self.tools.github.polled.clear();
        self.tools.github.prs.clear();
    }

    pub(crate) fn set_github_notify(&mut self, on: bool) {
        self.cfg.github_notify = on;
        self.tools.github.notify.store(on, Ordering::SeqCst);
        self.tools.github.wake.store(true, Ordering::SeqCst);
        self.cfg.save();
    }

    /// Campo para colar o token + ações (usado na aba e nas configurações).
    pub(crate) fn token_form(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.tools.github.token_input)
                    .password(true)
                    .desired_width(260.0)
                    .hint_text("ghp_… (token clássico)"),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if self.tools.github.saving {
                ui.add(egui::Spinner::new().size(14.0));
            } else if (ui.button("Salvar token").clicked() || enter) && !self.tools.github.token_input.trim().is_empty()
            {
                self.save_github_token();
            }
            if ui.button("Criar token").on_hover_text("abre o GitHub já com as permissões certas").clicked() {
                let r = process::open_url(
                    "https://github.com/settings/tokens/new?scopes=repo,notifications&description=devvo",
                );
                self.sys(r);
            }
        });
    }

    /// Situação da conta, em uma linha.
    pub(crate) fn github_status_line(&mut self, ui: &mut Ui) {
        let (login, source, error, checked) = {
            let a = self.tools.github.account.lock().unwrap();
            (a.login.clone(), a.source, a.error.clone(), a.checked)
        };
        ui.horizontal(|ui| match (&login, source) {
            (Some(l), Some(s)) => {
                ui.label(RichText::new("●").color(ADDED));
                ui.label(RichText::new(format!("@{l}")).font(mono(12.5)).color(TEXT));
                ui.label(RichText::new(format!("via {}", s.label())).color(FAINT).small());
                if s == Source::Saved && ui.small_button("Remover token").clicked() {
                    self.forget_github_token();
                }
            }
            _ if !checked => {
                ui.add(egui::Spinner::new().size(12.0));
                ui.label(RichText::new("conectando…").color(MUTED));
            }
            _ => {
                ui.label(RichText::new("●").color(FAINT));
                ui.label(RichText::new(error.unwrap_or_else(|| "não conectado".into())).color(MUTED));
                if source == Some(Source::Saved) && ui.small_button("Remover token").clicked() {
                    self.forget_github_token();
                }
            }
        });
    }
}
