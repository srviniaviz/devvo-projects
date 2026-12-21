//! Aba Pull requests: PRs abertas do repositório no GitHub, separadas pelo que
//! depende de você (suas, pedindo sua revisão) e as demais.

use crate::domain::github::{Checks, Pr, Review};
use crate::ui::prelude::*;

const ROW_H: f32 = 52.0;

impl App {
    pub(crate) fn pulls_tab(&mut self, ui: &mut Ui, project: &Project) {
        let (login, checked, unread) = {
            let a = self.tools.github.account.lock().unwrap();
            (a.login.clone(), a.checked, a.unread)
        };
        if login.is_none() {
            if checked {
                self.connect_card(ui);
            } else {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| ui.add(egui::Spinner::new()));
            }
            return;
        }
        self.poll_prs(&project.path);
        let loading = self.inflight.contains(&(project.path.clone(), Job::Prs));
        let data = self.tools.github.prs.get(&project.path).cloned();
        let branch = self.statuses.get(&project.path).and_then(|s| s.as_ref().ok()).map(|s| s.branch.clone());

        egui::Frame::new().inner_margin(Margin { left: 22, right: 18, top: 10, bottom: 6 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(Ok((repo, _))) = &data {
                    let r = ui.add(
                        egui::Label::new(RichText::new(repo.full()).font(mono(12.5)).color(MUTED))
                            .sense(Sense::click()),
                    );
                    if r.on_hover_text("abrir no GitHub").clicked() {
                        let res = process::open_url(&format!("{}/pulls", repo.url()));
                        self.sys(res);
                    }
                }
                if unread > 0 {
                    let pill = ui.add(
                        egui::Button::new(
                            RichText::new(format!("{unread} notificaç{}", if unread == 1 { "ão" } else { "ões" }))
                                .color(TEXT)
                                .small(),
                        )
                        .fill(ACCENT_DIM)
                        .corner_radius(CornerRadius::same(9)),
                    );
                    if pill.on_hover_text("notificações não lidas no GitHub").clicked() {
                        let r = process::open_url("https://github.com/notifications");
                        self.sys(r);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if loading {
                        ui.add(egui::Spinner::new().size(14.0));
                    } else if icon_button(ui, Icon::Refresh, "Atualizar").clicked() {
                        self.refresh_prs(&project.path);
                    }
                    if let (Some(Ok((repo, list))), Some(b)) = (&data, &branch) {
                        let has_pr = list.mine.iter().chain(&list.to_review).chain(&list.others).any(|p| &p.head == b);
                        if !has_pr && !b.is_empty() && b != "HEAD" {
                            let r = ui.button(format!("Abrir PR de {b}"));
                            if r.on_hover_text("abre a página de nova pull request no GitHub").clicked() {
                                let res = process::open_url(&repo.compare_url(b));
                                self.sys(res);
                            }
                        }
                    }
                });
            });
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));

        let list = match data {
            None => {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| ui.add(egui::Spinner::new()));
                return;
            }
            Some(Err(e)) => {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Não foi possível carregar as pull requests").color(MUTED));
                    ui.label(RichText::new(e).color(FAINT).small());
                });
                return;
            }
            Some(Ok((_, list))) => list,
        };
        if list.mine.is_empty() && list.to_review.is_empty() && list.others.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Nenhuma pull request aberta").color(MUTED));
            });
            return;
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.add_space(6.0);
            for (title, prs) in
                [("SUAS", &list.mine), ("PEDINDO SUA REVISÃO", &list.to_review), ("OUTRAS ABERTAS", &list.others)]
            {
                if prs.is_empty() {
                    continue;
                }
                egui::Frame::new().inner_margin(Margin { left: 22, right: 18, top: 10, bottom: 4 }).show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("{title}  {}", prs.len()))
                            .font(strong(10.5))
                            .color(FAINT)
                            .extra_letter_spacing(0.8),
                    );
                });
                for pr in prs.iter() {
                    self.pr_row(ui, pr);
                }
            }
            ui.add_space(12.0);
        });
    }

    fn pr_row(&mut self, ui: &mut Ui, pr: &Pr) {
        let (outer, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
        let rect = outer.shrink2(vec2(12.0, 1.0));
        let p = ui.painter_at(outer);
        if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(4), HOVER);
        }
        let x = rect.left() + 12.0;
        let top = rect.top() + 9.0;

        // situação do CI
        let (dot, tip) = match pr.checks {
            Checks::Passing => (ADDED, "checks passando"),
            Checks::Failing => (DELETED, "checks falhando"),
            Checks::Pending => (MODIFIED, "checks rodando"),
            Checks::None => (FAINT, "sem checks"),
        };
        p.circle_filled(pos2(x + 4.0, top + 8.0), 4.0, dot);

        // direita: revisão, rascunho, tamanho
        let mut right = rect.right() - 12.0;
        let mut pill = |text: &str, fg: Color32, bg: Color32| {
            let g = p.layout_no_wrap(text.to_string(), ui_font(11.5), fg);
            let r = Rect::from_min_size(pos2(right - g.size().x - 14.0, top), vec2(g.size().x + 14.0, 18.0));
            p.rect_filled(r, CornerRadius::same(9), bg);
            p.galley(pos2(r.left() + 7.0, r.center().y - g.size().y / 2.0), g, fg);
            right = r.left() - 6.0;
        };
        match pr.review {
            Review::Approved => pill("aprovada", ADDED, ADDED_BG),
            Review::ChangesRequested => pill("pediram mudanças", DELETED, DELETED_BG),
            Review::Required => pill("aguardando revisão", MUTED, RAISED),
            Review::None => {}
        }
        if pr.draft {
            pill("rascunho", MUTED, RAISED);
        }

        let title = format!("#{}  {}", pr.number, pr.title);
        let g = elided(&p, &title, strong(13.5), TEXT, right - x - 20.0);
        p.galley(pos2(x + 16.0, top), g, TEXT);

        let mut meta = format!("{} → {}  ·  @{}  ·  {}", pr.head, pr.base, pr.author, time::ago(pr.updated));
        if pr.additions + pr.deletions > 0 {
            meta.push_str(&format!("  ·  +{} −{}", pr.additions, pr.deletions));
        }
        if pr.comments > 0 {
            meta.push_str(&format!("  ·  {} coment.", pr.comments));
        }
        let g = elided(&p, &meta, mono(11.5), FAINT, rect.right() - x - 30.0);
        p.galley(pos2(x + 16.0, top + 20.0), g, FAINT);

        let resp = resp.on_hover_text(format!("{tip} · clique para abrir no GitHub"));
        if resp.clicked() {
            let r = process::open_url(&pr.url);
            self.sys(r);
        }
        resp.context_menu(|ui| {
            if ui.button("Abrir no GitHub").clicked() {
                let r = process::open_url(&pr.url);
                self.sys(r);
                ui.close();
            }
            if !pr.from_fork && ui.button(format!("Trocar para {}", pr.head)).clicked() {
                self.checkout_pr(pr);
                ui.close();
            }
            if ui.button("Copiar link").clicked() {
                ui.ctx().copy_text(pr.url.clone());
                ui.close();
            }
        });
    }

    /// Troca para a branch da PR (pelo fluxo seguro de troca de branch).
    fn checkout_pr(&mut self, pr: &Pr) {
        let Some(p) = self.cfg.selected.clone() else { return };
        let Some(Ok(list)) = self.branches.get(&p).cloned() else {
            self.toast("aguarde as branches carregarem", true);
            return;
        };
        let remote = format!("origin/{}", pr.head);
        if list.branches.iter().any(|b| !b.remote && b.name == pr.head) {
            self.request_switch(pr.head.clone(), false);
        } else if list.branches.iter().any(|b| b.remote && b.name == remote) {
            self.request_switch(remote, true);
        } else {
            self.run_op(Op::Fetch);
            self.toast(format!("buscando {} no remote, tente de novo em seguida", pr.head), true);
        }
    }

    fn connect_card(&mut self, ui: &mut Ui) {
        ui.add_space(36.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width(520.0);
            ui.label(RichText::new("Conecte o GitHub").font(strong(18.0)).color(TEXT));
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Com o GitHub conectado, esta aba mostra as pull requests do repositório e o devvo avisa \
                     no Windows quando chega notificação (revisão pedida, comentário, CI…).",
                )
                .color(MUTED),
            );
            ui.add_space(14.0);
            ui.label(RichText::new("Jeito mais fácil: se você usa o GitHub CLI, rode no terminal").color(MUTED));
            ui.label(RichText::new("gh auth login").font(mono(13.0)).color(TEXT));
            ui.label(RichText::new("e o devvo usa o mesmo login.").color(MUTED));
            ui.add_space(14.0);
            ui.label(RichText::new("Ou cole um token clássico com os escopos repo e notifications:").color(MUTED));
            ui.add_space(4.0);
        });
        ui.vertical_centered(|ui| {
            ui.set_max_width(520.0);
            self.token_form(ui);
            ui.add_space(6.0);
            self.github_status_line(ui);
            ui.label(
                RichText::new("O token fica no Gerenciador de Credenciais do Windows, não no config.json.")
                    .color(FAINT)
                    .small(),
            );
        });
    }
}
