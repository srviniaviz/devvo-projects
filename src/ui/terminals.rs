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

    /// Remove sessões cujo processo terminou (ex.: `exit`), mantendo a aba
    /// ativa apontando para o mesmo terminal quando possível.
    pub fn reap(&mut self) -> bool {
        let mut changed = false;
        for (project, list) in self.sessions.iter_mut() {
            let dead: Vec<usize> = (0..list.len()).filter(|&i| !list[i].is_alive()).collect();
            for &i in dead.iter().rev() {
                list.remove(i);
                let a = self.active.get(project).copied().unwrap_or(0);
                self.active.insert(project.clone(), active_after_remove(a, i, list.len()));
                changed = true;
            }
        }
        self.sessions.retain(|_, v| !v.is_empty());
        changed
    }
}

/// Aba ativa depois de remover a de índice `removed` (sobraram `remaining`).
/// Fechar uma aba anterior à ativa não muda qual terminal está à vista.
pub fn active_after_remove(active: usize, removed: usize, remaining: usize) -> usize {
    if remaining == 0 {
        0
    } else if active > removed {
        active - 1
    } else {
        active.min(remaining - 1)
    }
}

/// Próxima aba andando `delta` posições, dando a volta nas pontas.
pub fn cycle_index(active: usize, delta: i32, n: usize) -> usize {
    if n == 0 { 0 } else { (active as i64 + delta as i64).rem_euclid(n as i64) as usize }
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
        let a = self.terms.active.get(&p).copied().unwrap_or(0);
        self.terms.active.insert(p, active_after_remove(a, i, remaining));
        self.terms.focus = true;
    }

    pub(crate) fn cycle_terminal(&mut self, delta: i32) {
        let Some(p) = self.cfg.selected.clone() else { return };
        let n = self.terms.count(&p);
        if n == 0 {
            return;
        }
        let i = cycle_index(self.terms.active_index(&p), delta, n);
        self.terms.active.insert(p, i);
        self.terms.open = true;
        self.terms.focus = true;
    }
}

#[cfg(test)]
mod tests {
    use super::{Selection, active_after_remove, cycle_index};

    #[test]
    fn closing_tabs_keeps_the_visible_terminal() {
        // 4 abas, ativa = 2
        assert_eq!(active_after_remove(2, 0, 3), 1, "fechou antes: continua no mesmo terminal");
        assert_eq!(active_after_remove(2, 3, 3), 2, "fechou depois: não muda");
        assert_eq!(active_after_remove(2, 2, 3), 2, "fechou a ativa: vai para a seguinte");
        assert_eq!(active_after_remove(3, 3, 3), 2, "fechou a última ativa: vai para a anterior");
        assert_eq!(active_after_remove(0, 0, 0), 0);
    }

    #[test]
    fn cycling_wraps_around() {
        assert_eq!(cycle_index(2, 1, 3), 0);
        assert_eq!(cycle_index(0, -1, 3), 2);
        assert_eq!(cycle_index(1, 1, 3), 2);
        assert_eq!(cycle_index(0, 1, 0), 0);
    }

    #[test]
    fn selection_is_reading_order_regardless_of_drag_direction() {
        let s = Selection { session: 1, anchor: (3, 5), head: (1, 2) };
        assert_eq!(s.ordered(), ((1, 2), (3, 5)));
        assert!(s.contains(2, 0), "linha do meio inteira");
        assert!(s.contains(1, 2) && s.contains(3, 5));
        assert!(!s.contains(1, 1) && !s.contains(3, 6));
    }
}
