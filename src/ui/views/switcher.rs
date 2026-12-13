//! Troca rápida de projeto (Ctrl+P): digite parte do nome, Enter abre.

use super::picker::{PickItem, PickerState, picker};
use crate::ui::prelude::*;

impl App {
    pub(crate) fn open_switcher(&mut self) {
        self.switcher = PickerState::open();
    }

    pub(crate) fn switcher(&mut self, ctx: &egui::Context) {
        if !self.switcher.open {
            return;
        }
        let items: Vec<PickItem> = self
            .cfg
            .projects
            .iter()
            .map(|p| {
                let (meta, badge) = match self.statuses.get(&p.path) {
                    Some(Ok(s)) if s.count(Area::Conflict) > 0 => {
                        (s.branch.clone(), Some(("conflito".into(), CONFLICT)))
                    }
                    Some(Ok(s)) if !s.files.is_empty() => {
                        (s.branch.clone(), Some((format!("●{}", s.changed()), MODIFIED)))
                    }
                    Some(Ok(s)) => (s.branch.clone(), None),
                    _ => (String::new(), None),
                };
                PickItem {
                    title: p.name.clone(),
                    mono: false,
                    current: self.cfg.selected.as_ref() == Some(&p.path),
                    meta,
                    badge,
                }
            })
            .collect();
        if let Some(i) = picker(ctx, "project_switcher", &mut self.switcher, "Ir para projeto…", &items) {
            let path = self.cfg.projects[i].path.clone();
            self.select(path);
        }
    }
}
