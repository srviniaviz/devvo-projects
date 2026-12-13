//! Terminais embutidos por projeto: cada projeto tem suas abas, que continuam
//! rodando quando você troca de projeto.

use crate::domain::config::{SavedTabs, SavedTerminal};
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
    /// Projetos cujas abas salvas já foram reabertas nesta execução.
    pub restored: HashSet<PathBuf>,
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
            restored: HashSet::new(),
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

/// Abas a salvar: as abertas agora, mais as salvas de projetos que ainda não
/// foram reabertos nesta execução (não se perdem só porque você não os abriu).
pub fn merge_saved(live: Vec<SavedTabs>, previous: &[SavedTabs], restored: &HashSet<PathBuf>) -> Vec<SavedTabs> {
    let mut out = live;
    for p in previous {
        if !restored.contains(&p.project) && !out.iter().any(|l| l.project == p.project) {
            out.push(p.clone());
        }
    }
    out.retain(|t| !t.tabs.is_empty());
    out.sort_by(|a, b| a.project.cmp(&b.project));
    out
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
    /// Reabre (uma vez por execução) as abas que o projeto tinha ao fechar o app.
    pub(crate) fn restore_terminals(&mut self, project: &Path) {
        if !self.terms.restored.insert(project.to_path_buf()) {
            return;
        }
        let Some(saved) = self.cfg.terminals.iter().find(|t| t.project == project).cloned() else { return };
        if !project.is_dir() {
            return;
        }
        let (open, focus) = (self.terms.open, self.terms.focus);
        for t in &saved.tabs {
            let cwd = if t.cwd.is_dir() { t.cwd.clone() } else { project.to_path_buf() };
            self.spawn_terminal(project, t.shell, cwd, t.run.clone(), false);
        }
        let n = self.terms.count(project);
        if n > 0 {
            self.terms.active.insert(project.to_path_buf(), saved.active.min(n - 1));
        }
        // na primeira abertura o painel volta como estava; depois, não muda nada
        let first = self.terms.restored.len() == 1;
        self.terms.open = if first { self.cfg.terminal_open && n > 0 } else { open };
        self.terms.focus = if first { self.terms.open } else { focus };
    }

    /// Mantém `cfg.terminals` igual às abas abertas; grava quando muda.
    pub(crate) fn sync_saved_terminals(&mut self) {
        let mut live: Vec<SavedTabs> = self
            .terms
            .sessions
            .iter()
            .map(|(project, list)| SavedTabs {
                project: project.clone(),
                tabs: list
                    .iter()
                    .map(|s| SavedTerminal { cwd: s.cwd.clone(), shell: s.shell, run: s.run.clone() })
                    .collect(),
                active: self.terms.active_index(project),
            })
            .collect();
        live.retain(|t| !t.tabs.is_empty());
        let next = merge_saved(live, &self.cfg.terminals, &self.terms.restored);
        let open = self.terms.open && self.terms.total() > 0;
        if next != self.cfg.terminals || open != self.cfg.terminal_open {
            self.cfg.terminals = next;
            self.cfg.terminal_open = open;
            self.cfg.save();
        }
    }

    /// Abre um terminal embutido para o projeto atual. `cwd` padrão é a raiz do
    /// projeto; `run` é digitado logo após abrir (ex.: `claude`).
    pub(crate) fn new_terminal(&mut self, shell: Shell, cwd: Option<PathBuf>, run: Option<String>) {
        let Some(project) = self.cfg.selected.clone() else { return };
        self.restore_terminals(&project);
        let cwd = cwd.unwrap_or_else(|| project.clone());
        if self.spawn_terminal(&project, shell, cwd, run, true) {
            self.terms.open = true;
            self.terms.focus = true;
        }
    }

    /// Cria a aba. `execute`: manda Enter depois de `run` (ao reabrir, o
    /// comando só volta digitado, para você decidir se roda de novo).
    fn spawn_terminal(
        &mut self,
        project: &Path,
        shell: Shell,
        cwd: PathBuf,
        run: Option<String>,
        execute: bool,
    ) -> bool {
        let (program, args) = shell::embedded_command(shell);
        let id = self.terms.next_id;
        let ctx = self.ctx.clone();
        let label = match &run {
            Some(r) => r.clone(),
            None => program.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "shell".into()),
        };
        match crate::terminal::Session::spawn(id, &cwd, &program, &args, label, move || ctx.request_repaint()) {
            Ok(mut s) => {
                if let Some(cmd) = &run {
                    let enter = if execute { "\r" } else { "" };
                    s.write(format!("{cmd}{enter}").as_bytes());
                }
                s.run = run;
                s.shell = shell;
                self.terms.next_id += 1;
                let list = self.terms.sessions.entry(project.to_path_buf()).or_default();
                list.push(s);
                let idx = list.len() - 1;
                self.terms.active.insert(project.to_path_buf(), idx);
                true
            }
            Err(e) => {
                self.toast(e, true);
                false
            }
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
    use std::collections::HashSet;
    use std::path::PathBuf;

    use super::{Selection, active_after_remove, cycle_index, merge_saved};
    use crate::domain::config::{SavedTabs, SavedTerminal};
    use crate::platform::shell::Shell;

    fn tabs(project: &str, n: usize) -> SavedTabs {
        let t = SavedTerminal { cwd: PathBuf::from(project), shell: Shell::PowerShell, run: None };
        SavedTabs { project: PathBuf::from(project), tabs: vec![t; n], active: 0 }
    }

    #[test]
    fn saved_tabs_survive_until_their_project_is_opened() {
        let previous = vec![tabs("a", 2), tabs("b", 1)];
        let mut restored = HashSet::new();
        restored.insert(PathBuf::from("a"));
        // "a" foi reaberto e o usuário fechou tudo; "b" ainda não foi aberto
        assert_eq!(merge_saved(vec![], &previous, &restored), vec![tabs("b", 1)]);
        // abas ao vivo substituem as salvas do mesmo projeto
        assert_eq!(merge_saved(vec![tabs("a", 3)], &previous, &restored), vec![tabs("a", 3), tabs("b", 1)]);
        restored.insert(PathBuf::from("b"));
        assert_eq!(merge_saved(vec![], &previous, &restored), vec![]);
    }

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
