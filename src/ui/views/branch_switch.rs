//! Troca de branch pela UI: seletor rápido (Ctrl+Shift+B) e o diálogo que
//! pergunta o que fazer com as alterações não commitadas.

use super::picker::{PickItem, PickerState, picker};
use crate::ui::prelude::*;

/// Troca pendente esperando o usuário decidir o que fazer com as alterações.
pub(crate) struct SwitchRequest {
    pub target: String,
    pub track: bool,
    pub from: String,
    pub dest: String,
    pub changed: usize,
    pub dest_has_saved: bool,
}

impl App {
    /// Ponto único de entrada para trocar de branch.
    pub(crate) fn request_switch(&mut self, target: String, track: bool) {
        let Some(p) = self.cfg.selected.clone() else { return };
        let Some(Ok(st)) = self.statuses.get(&p).cloned() else {
            self.toast("aguarde o status do repositório carregar", true);
            return;
        };
        if st.op.is_some() || st.count(Area::Conflict) > 0 {
            self.toast("termine (ou aborte) o merge/rebase antes de trocar de branch", true);
            return;
        }
        let dest = if track { git::local_name(&target).to_string() } else { target.clone() };
        if dest == st.branch {
            return;
        }
        if st.files.is_empty() {
            // nada a perder; restaura o que estiver guardado no destino
            self.run_op(Op::Switch { target, track, mode: CarryMode::Keep });
            return;
        }
        let dest_has_saved = matches!(self.branches.get(&p), Some(Ok(b)) if b.saved_for(&dest).is_some());
        self.switch_request =
            Some(SwitchRequest { target, track, from: st.branch.clone(), dest, changed: st.changed(), dest_has_saved });
    }

    pub(crate) fn switch_dialog(&mut self, ctx: &egui::Context) {
        let Some(req) = &self.switch_request else { return };
        let (k1, k2, enter, esc) = ctx.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            (
                i.consume_key(none, Key::Num1),
                i.consume_key(none, Key::Num2),
                i.consume_key(none, Key::Enter),
                i.consume_key(none, Key::Escape),
            )
        });
        let mut choice = if k1 || enter {
            Some(CarryMode::Keep)
        } else if k2 {
            Some(CarryMode::Bring)
        } else {
            None
        };
        let mut cancel = esc;

        let files = if req.changed == 1 {
            "1 arquivo alterado".to_string()
        } else {
            format!("{} arquivos alterados", req.changed)
        };
        let modal = egui::Modal::new(egui::Id::unique("switch_dialog")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Trocar para").font(strong(16.0)).color(TEXT));
                ui.label(RichText::new(&req.dest).font(mono(15.0)).color(ACCENT));
            });
            ui.add_space(2.0);
            ui.label(RichText::new(format!("Você tem {files} em {}.", req.from)).color(MUTED));
            ui.add_space(12.0);

            let keep_body = if req.dest_has_saved {
                format!(
                    "As alterações ficam salvas em {} e voltam sozinhas quando você voltar. \
                     As alterações guardadas de {} serão restauradas.",
                    req.from, req.dest
                )
            } else {
                format!("As alterações ficam salvas em {} e voltam sozinhas quando você voltar.", req.from)
            };
            if option_card(ui, "1", "Guardar nesta branch", &keep_body, true).clicked() {
                choice = Some(CarryMode::Keep);
            }
            ui.add_space(6.0);
            let bring_body = format!(
                "As alterações vão junto para {}. Se conflitarem com ela, o git não troca e nada é perdido.",
                req.dest
            );
            if option_card(ui, "2", &format!("Levar para {}", req.dest), &bring_body, false).clicked() {
                choice = Some(CarryMode::Bring);
            }
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
                ui.label(RichText::new("1 / 2 escolhe · Esc cancela").color(FAINT).small());
            });
        });
        if modal.should_close() {
            cancel = true;
        }
        if let Some(mode) = choice {
            let req = self.switch_request.take().unwrap();
            self.run_op(Op::Switch { target: req.target, track: req.track, mode });
        } else if cancel {
            self.switch_request = None;
        }
    }

    pub(crate) fn open_branch_picker(&mut self) {
        let Some(p) = self.cfg.selected.clone() else { return };
        if !git::is_repo(&p) {
            self.toast("este projeto não é um repositório git", true);
            return;
        }
        self.load_side(&p);
        self.branch_picker = PickerState::open();
    }

    pub(crate) fn branch_picker(&mut self, ctx: &egui::Context) {
        if !self.branch_picker.open {
            return;
        }
        let Some(p) = self.cfg.selected.clone() else { return };
        let Some(Ok(list)) = self.branches.get(&p).cloned() else { return };
        let locals: HashSet<&str> = list.branches.iter().filter(|b| !b.remote).map(|b| b.name.as_str()).collect();
        // locais primeiro; remotas só quando ainda não existem localmente
        let candidates: Vec<&Branch> = list
            .branches
            .iter()
            .filter(|b| !b.remote)
            .chain(list.branches.iter().filter(|b| b.remote && !locals.contains(git::local_name(&b.name))))
            .collect();
        let items: Vec<PickItem> = candidates
            .iter()
            .map(|b| PickItem {
                title: b.name.clone(),
                mono: true,
                current: b.current,
                meta: if b.remote { "remota".into() } else { time::ago(b.time) },
                badge: (!b.remote && list.saved_for(&b.name).is_some())
                    .then(|| ("alterações guardadas".into(), UNTRACKED)),
            })
            .collect();
        if let Some(i) = picker(ctx, "branch_picker", &mut self.branch_picker, "Trocar para branch…", &items) {
            let b = candidates[i];
            self.request_switch(b.name.clone(), b.remote);
        }
    }
}

/// Opção grande e clicável do diálogo.
fn option_card(ui: &mut Ui, key: &str, title: &str, body: &str, recommended: bool) -> Response {
    let width = ui.available_width();
    let inner = egui::Frame::new()
        .fill(if recommended { SELECTED } else { RAISED })
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(width - 28.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(key).font(mono(12.0)).color(FAINT));
                ui.label(RichText::new(title).font(strong(14.0)).color(TEXT));
                if recommended {
                    ui.label(RichText::new("recomendado").small().color(ADDED));
                }
            });
            ui.add(egui::Label::new(RichText::new(body).color(MUTED)).wrap());
        });
    let resp = inner.response.interact(Sense::click());
    if resp.hovered() {
        ui.painter().rect_stroke(resp.rect, CornerRadius::same(8), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
