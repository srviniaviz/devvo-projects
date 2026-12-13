//! Terminais embutidos por projeto: cada projeto tem suas abas, que continuam
//! rodando quando você troca de projeto.

use crate::terminal::Session;
use crate::ui::prelude::*;

/// Seleção de texto em coordenadas da tela visível (linha, coluna).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    pub session: u64,
    pub anchor: (u16, u16),
    pub head: (u16, u16),
}

impl Selection {
    /// (início, fim) em ordem de leitura.
    pub fn ordered(&self) -> ((u16, u16), (u16, u16)) {
        if self.anchor <= self.head { (self.anchor, self.head) } else { (self.head, self.anchor) }
    }

    pub fn contains(&self, row: u16, col: u16) -> bool {
        let (a, b) = self.ordered();
        (row, col) >= a && (row, col) <= b
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
}

pub(crate) struct Terminals {
    pub sessions: HashMap<PathBuf, Vec<Session>>,
    pub active: HashMap<PathBuf, usize>,
    pub open: bool,
    pub height: f32,
    /// Pede foco para o terminal ativo no próximo quadro.
    pub focus: bool,
    pub selection: Option<Selection>,
    pub scroll_acc: f32,
    next_id: u64,
}

impl Default for Terminals {
    fn default() -> Self {
        Self {
            sessions: HashMap::new(),
            active: HashMap::new(),
            open: false,
            height: 300.0,
            focus: false,
            selection: None,
            scroll_acc: 0.0,
            next_id: 1,
        }
    }
}

impl Terminals {
    pub fn count(&self, project: &Path) -> usize {
        self.sessions.get(project).map_or(0, Vec::len)
    }

    pub fn total(&self) -> usize {
        self.sessions.values().map(Vec::len).sum()
    }

    pub fn active_index(&self, project: &Path) -> usize {
        let n = self.count(project);
        self.active.get(project).copied().unwrap_or(0).min(n.saturating_sub(1))
    }

    /// Remove sessões cujo processo terminou (ex.: `exit`).
    pub fn reap(&mut self) -> bool {
        let mut changed = false;
        for list in self.sessions.values_mut() {
            let before = list.len();
            list.retain_mut(|s| s.is_alive());
            changed |= list.len() != before;
        }
        self.sessions.retain(|_, v| !v.is_empty());
        changed
    }
}

impl App {
    /// Abre um terminal embutido para o projeto atual. `cwd` padrão é a raiz do
    /// projeto; `run` é digitado logo após abrir (ex.: `claude`).
    pub(crate) fn new_terminal(&mut self, shell: Shell, cwd: Option<PathBuf>, run: Option<String>) {
        let Some(project) = self.cfg.selected.clone() else { return };
        let cwd = cwd.unwrap_or_else(|| project.clone());
        let (program, args) = shell::embedded_command(shell);
        let id = self.terms.next_id;
        let ctx = self.ctx.clone();
        let label = match &run {
            Some(r) => r.clone(),
            None => program.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "shell".into()),
        };
        match crate::terminal::Session::spawn(id, &cwd, &program, &args, label, move || ctx.request_repaint()) {
            Ok(s) => {
                if let Some(cmd) = run {
                    s.write(format!("{cmd}\r").as_bytes());
                }
                self.terms.next_id += 1;
                let list = self.terms.sessions.entry(project.clone()).or_default();
                list.push(s);
                let idx = list.len() - 1;
                self.terms.active.insert(project, idx);
                self.terms.open = true;
                self.terms.focus = true;
            }
            Err(e) => self.toast(e, true),
        }
    }

    /// Mostra/oculta o painel; abre um terminal se o projeto ainda não tiver.
    pub(crate) fn toggle_terminal(&mut self) {
        let Some(p) = self.cfg.selected.clone() else { return };
        if self.terms.count(&p) == 0 {
            self.new_terminal(self.cfg.shell, None, None);
        } else {
            self.terms.open = !self.terms.open;
            self.terms.focus = self.terms.open;
        }
    }

    /// Botão "Terminal": garante o painel aberto e focado.
    pub(crate) fn show_terminal(&mut self) {
        let Some(p) = self.cfg.selected.clone() else { return };
        if self.terms.count(&p) == 0 {
            self.new_terminal(self.cfg.shell, None, None);
        } else {
            self.terms.open = true;
            self.terms.focus = true;
        }
    }

    pub(crate) fn close_terminal(&mut self, index: Option<usize>) {
        let Some(p) = self.cfg.selected.clone() else { return };
        let i = index.unwrap_or_else(|| self.terms.active_index(&p));
        let remaining = match self.terms.sessions.get_mut(&p) {
            Some(list) if i < list.len() => {
                list.remove(i);
                list.len()
            }
            _ => return,
        };
        if remaining == 0 {
            self.terms.sessions.remove(&p);
            self.terms.open = false;
            return;
        }
        // mantém a aba ativa estável: se fechou uma antes dela, anda uma para trás
        let a = self.terms.active.get(&p).copied().unwrap_or(0);
        let a = if a > i { a - 1 } else { a.min(remaining - 1) };
        self.terms.active.insert(p, a);
        self.terms.focus = true;
    }

    pub(crate) fn cycle_terminal(&mut self, delta: i32) {
        let Some(p) = self.cfg.selected.clone() else { return };
        let n = self.terms.count(&p) as i32;
        if n == 0 {
            return;
        }
        let i = (self.terms.active_index(&p) as i32 + delta).rem_euclid(n);
        self.terms.active.insert(p, i as usize);
        self.terms.open = true;
        self.terms.focus = true;
    }
}

#[cfg(test)]
mod tests {
    use super::Selection;

    #[test]
    fn selection_is_reading_order_regardless_of_drag_direction() {
        let s = Selection { session: 1, anchor: (3, 5), head: (1, 2) };
        assert_eq!(s.ordered(), ((1, 2), (3, 5)));
        assert!(s.contains(2, 0), "linha do meio inteira");
        assert!(s.contains(1, 2) && s.contains(3, 5));
        assert!(!s.contains(1, 1) && !s.contains(3, 6));
    }
}
