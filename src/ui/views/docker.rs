//! Tela Docker: projetos compose e containers, com uso de CPU/RAM e ações.

use crate::domain::docker::{Action, ComposeProject, Container, Snapshot, human_bytes};
use crate::ui::commands::hint;
use crate::ui::prelude::*;

const RUNNING: Color32 = Color32::from_rgb(0x5f, 0xc8, 0x7a);

impl App {
    pub(crate) fn docker_view(&mut self, ui: &mut Ui) {
        let snap = self.tools.docker.clone();
        let project = self.selected().cloned();
        egui::Frame::new().inner_margin(Margin { left: 22, right: 18, top: 16, bottom: 10 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26.0, 28.0), Sense::hover());
                paint_icon(ui.painter(), Icon::Container, r.center(), TEXT);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Docker").font(strong(22.0)).color(TEXT));
                    let sub = match &snap {
                        Some(Ok(s)) => format!(
                            "{} container(s) rodando · CPU {:.1}% · RAM {}",
                            s.running(),
                            s.cpu().max(0.0),
                            human_bytes(s.mem())
                        ),
                        Some(Err(_)) => "indisponível".into(),
                        None => "carregando…".into(),
                    };
                    ui.label(RichText::new(sub).font(mono(11.5)).color(MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, &format!("Voltar ao projeto ({})", hint(Command::Docker))).clicked()
                    {
                        self.view = View::Project;
                    }
                    if icon_button(ui, Icon::Refresh, "Atualizar").clicked() {
                        self.refresh_docker(true);
                    }
                    if let Some(p) = &project {
                        ui.checkbox(&mut self.tools.docker_only_project, format!("Só de {}", p.name));
                    }
                });
            });
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));

        let snap = match snap {
            None => {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| ui.add(egui::Spinner::new()));
                return;
            }
            Some(Err(e)) => {
                ui.add_space(50.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(e).color(MUTED));
                    ui.add_space(6.0);
                    if ui.button("Tentar de novo").clicked() {
                        self.refresh_docker(true);
                    }
                });
                return;
            }
            Some(Ok(s)) => s,
        };

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 18, right: 18, top: 12, bottom: 18 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.docker_body(ui, &snap, project.as_ref());
            });
        });
    }

    fn docker_body(&mut self, ui: &mut Ui, snap: &Snapshot, project: Option<&Project>) {
        let only = self.tools.docker_only_project;
        let projects: Vec<&ComposeProject> =
            snap.projects.iter().filter(|c| !only || project.is_some_and(|p| c.belongs_to(&p.path))).collect();

        // projeto atual tem compose mas nada criado ainda: oferece subir
        if let Some(p) = project
            && only
            && projects.is_empty()
        {
            let has_compose = ["docker-compose.yml", "docker-compose.yaml", "compose.yml", "compose.yaml"]
                .iter()
                .any(|f| p.path.join(f).is_file());
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(format!("Nenhum container de {}", p.name)).color(MUTED));
                if has_compose {
                    ui.add_space(8.0);
                    if accent_button(ui, "docker compose up -d").clicked() {
                        self.docker_action(Action::ComposeUp(p.path.clone()));
                    }
                }
            });
            return;
        }

        for cp in projects {
            let owner = self.cfg.projects.iter().find(|p| cp.belongs_to(&p.path)).map(|p| p.name.clone());
            self.compose_card(ui, cp, owner);
            ui.add_space(10.0);
        }
        if !only && !snap.loose.is_empty() {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Containers avulsos").font(strong(14.0)).color(TEXT));
                    ui.label(RichText::new("fora de projetos compose").color(FAINT).small());
                });
                ui.add_space(4.0);
                for c in &snap.loose {
                    self.container_row(ui, c);
                }
            });
        }
        if snap.projects.is_empty() && snap.loose.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| ui.label(RichText::new("Nenhum container").color(MUTED)));
        }
    }

    fn compose_card(&mut self, ui: &mut Ui, cp: &ComposeProject, owner: Option<String>) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let on = cp.running();
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, if on > 0 { RUNNING } else { FAINT });
                ui.label(RichText::new(&cp.name).font(strong(14.5)).color(TEXT));
                if let Some(o) = &owner {
                    pill(ui, o, MUTED, ACCENT_DIM).on_hover_text("Projeto do devvo nesta pasta");
                }
                ui.label(RichText::new(format!("{on}/{}", cp.containers.len())).font(mono(11.5)).color(MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Trash, "docker compose down (remove os containers)").clicked() {
                        self.confirm = Some(Confirm {
                            title: format!("Derrubar {}?", cp.name),
                            body: "Para e remove os containers e a rede do projeto. Volumes nomeados são mantidos."
                                .into(),
                            yes: "Derrubar".into(),
                            op: Confirmed::Docker(Action::ComposeDown(cp.name.clone())),
                        });
                    }
                    if on > 0 && icon_button(ui, Icon::Stop, "Parar todos").clicked() {
                        self.docker_action(Action::ComposeStop(cp.name.clone()));
                    }
                    if let Some(w) = cp.workdir.clone().filter(|w| w.is_dir())
                        && icon_button(ui, Icon::Play, "docker compose up -d").clicked()
                    {
                        self.docker_action(Action::ComposeUp(w));
                    }
                    if on > 0 {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!("CPU {:.1}%   RAM {}", cp.cpu().max(0.0), human_bytes(cp.mem())))
                                .font(mono(11.5))
                                .color(MUTED),
                        );
                    }
                });
            });
            if let Some(w) = &cp.workdir {
                ui.label(RichText::new(w.display().to_string()).font(mono(11.0)).color(FAINT));
            }
            ui.add_space(4.0);
            for c in &cp.containers {
                self.container_row(ui, c);
            }
        });
    }

    fn container_row(&mut self, ui: &mut Ui, c: &Container) {
        let h = 34.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let p = ui.painter_at(rect);
        if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(5), HOVER);
        }
        let cy = rect.center().y;
        let color = match (c.running(), c.health()) {
            (true, Some("unhealthy")) => DELETED,
            (true, Some("starting")) => MODIFIED,
            (true, _) => RUNNING,
            _ => FAINT,
        };
        p.circle_filled(pos2(rect.left() + 12.0, cy), 3.5, color);
        let title = c.service.clone().unwrap_or_else(|| c.name.clone());
        let tg = p.layout_no_wrap(title, strong(13.0), if c.running() { TEXT } else { MUTED });
        let tw = tg.size().x;
        p.galley(pos2(rect.left() + 24.0, cy - tg.size().y / 2.0 - 6.0), tg, TEXT);
        let sub = format!("{}   {}", c.image, c.status);
        let sg = elided(&p, &sub, mono(10.5), FAINT, rect.width() * 0.45);
        p.galley(pos2(rect.left() + 24.0, cy + 1.0), sg, FAINT);
        if !c.ports.is_empty() {
            let pg = elided(&p, &short_ports(&c.ports), mono(11.0), MUTED, rect.width() * 0.25);
            p.galley(pos2(rect.left() + 34.0 + tw.max(140.0), cy - pg.size().y / 2.0 - 6.0), pg, MUTED);
        }

        // uso de recursos + botões à direita
        let btn = 24.0;
        let mut x = rect.right() - 6.0;
        let mut actions: Vec<(Icon, &str, Action)> = vec![];
        if c.running() {
            actions.push((Icon::Stop, "Parar", Action::Stop(c.id.clone())));
            actions.push((Icon::Refresh, "Reiniciar", Action::Restart(c.id.clone())));
        } else {
            actions.push((Icon::Trash, "Remover container", Action::Remove(c.id.clone())));
            actions.push((Icon::Play, "Iniciar", Action::Start(c.id.clone())));
        }
        let mut clicked = None;
        for (i, (icon, tip, a)) in actions.into_iter().enumerate() {
            let r = Rect::from_center_size(pos2(x - btn / 2.0, cy), vec2(btn, btn));
            x -= btn + 2.0;
            if small_icon_button(ui, r, resp.id.with(("act", i)), icon, tip).clicked() {
                clicked = Some(a);
            }
        }
        if c.running() {
            let r = Rect::from_center_size(pos2(x - btn / 2.0, cy), vec2(btn, btn));
            x -= btn + 2.0;
            if small_icon_button(ui, r, resp.id.with("logs"), Icon::Terminal, "Logs ao vivo num terminal").clicked() {
                self.view = View::Project;
                self.new_terminal(self.cfg.shell, None, Some(format!("docker logs -f --tail 200 {}", c.name)));
            }
        }
        if let Some(st) = &c.stats {
            let w = 120.0;
            let mem_r = Rect::from_min_size(pos2(x - w - 12.0, cy + 3.0), vec2(w, 4.0));
            p.rect_filled(mem_r, CornerRadius::same(2), RAISED);
            // barra cheia = 1 GB (o limite costuma ser a RAM da máquina toda, o que deixaria tudo vazio)
            let frac = st.mem_bytes as f32 / (1024.0 * 1024.0 * 1024.0);
            let fill = Rect::from_min_size(mem_r.min, vec2((w * frac).clamp(2.0, w), 4.0));
            p.rect_filled(fill, CornerRadius::same(2), MUTED);
            p.text(
                pos2(mem_r.right(), cy - 5.0),
                Align2::RIGHT_CENTER,
                format!("{:>5.1}%  {}", st.cpu.max(0.0), human_bytes(st.mem_bytes)),
                mono(11.0),
                if st.cpu >= 80.0 { MODIFIED } else { MUTED },
            );
        }
        resp.on_hover_text_at_pointer(format!("{}\n{}\n{}", c.name, c.image, c.ports));
        if let Some(a) = clicked {
            if let Action::Remove(_) = a {
                self.confirm = Some(Confirm {
                    title: format!("Remover {}?", c.name),
                    body: "O container parado é apagado. Volumes nomeados são mantidos.".into(),
                    yes: "Remover".into(),
                    op: Confirmed::Docker(a),
                });
            } else {
                self.docker_action(a);
            }
        }
    }
}

/// "127.0.0.1:36379->6379/tcp, [::]:80->80/tcp" → ":36379→6379  :80→80"
fn short_ports(p: &str) -> String {
    let mut seen = vec![];
    for part in p.split(',').map(str::trim) {
        let s = match part.split_once("->") {
            Some((host, cont)) => {
                let hp = host.rsplit(':').next().unwrap_or(host);
                format!(":{hp}→{}", cont.trim_end_matches("/tcp"))
            }
            None => part.trim_end_matches("/tcp").to_string(),
        };
        if !seen.contains(&s) {
            seen.push(s);
        }
    }
    seen.join("  ")
}

pub(crate) fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(Color32::from_rgb(0x12, 0x12, 0x12))
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn ports_are_shortened_and_deduplicated() {
        assert_eq!(super::short_ports("127.0.0.1:36379->6379/tcp"), ":36379→6379");
        assert_eq!(super::short_ports("0.0.0.0:80->80/tcp, [::]:80->80/tcp"), ":80→80");
    }
}
