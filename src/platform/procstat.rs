//! Uso de CPU e memória de árvores de processos (um terminal e tudo que roda
//! dentro dele: `pnpm dev`, `cargo run`, node...).

use std::collections::HashMap;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    /// Porcentagem do total da máquina (0–100), não por núcleo.
    pub cpu: f32,
    pub mem: u64,
    pub processes: usize,
}

pub struct Monitor {
    sys: System,
    cores: f32,
}

impl Default for Monitor {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
        Self { sys: System::new(), cores }
    }
}

impl Monitor {
    /// Atualiza e mede cada raiz. A CPU é a média desde a última chamada, então
    /// a primeira medição vem zerada.
    pub fn measure(&mut self, roots: &[u32]) -> HashMap<u32, Usage> {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory().with_exe(UpdateKind::Never),
        );
        let parents: Vec<(u32, u32, f32, u64)> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| (pid.as_u32(), p.parent().map_or(0, Pid::as_u32), p.cpu_usage(), p.memory()))
            .collect();
        roots.iter().map(|&r| (r, tree_usage(r, &parents, self.cores))).collect()
    }
}

/// Soma a raiz e todos os descendentes. `procs`: (pid, pai, cpu% por núcleo, memória).
pub fn tree_usage(root: u32, procs: &[(u32, u32, f32, u64)], cores: f32) -> Usage {
    let mut children: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut by_pid = HashMap::new();
    for (i, &(pid, parent, _, _)) in procs.iter().enumerate() {
        by_pid.insert(pid, i);
        if parent != pid {
            children.entry(parent).or_default().push(i);
        }
    }
    let mut u = Usage::default();
    let Some(&start) = by_pid.get(&root) else { return u };
    let mut stack = vec![start];
    let mut seen = std::collections::HashSet::new();
    while let Some(i) = stack.pop() {
        let (pid, _, cpu, mem) = procs[i];
        if !seen.insert(pid) {
            continue; // o Windows reaproveita PIDs: evita ciclos
        }
        u.cpu += cpu;
        u.mem += mem;
        u.processes += 1;
        if let Some(c) = children.get(&pid) {
            stack.extend(c);
        }
    }
    u.cpu /= cores.max(1.0);
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_whole_tree_only() {
        // 10 → 11 → 12 ; 20 é de outra árvore
        let procs = [(10, 1, 10.0, 100), (11, 10, 30.0, 200), (12, 11, 20.0, 300), (20, 1, 99.0, 999)];
        let u = tree_usage(10, &procs, 2.0);
        assert_eq!(u, Usage { cpu: 30.0, mem: 600, processes: 3 });
        assert_eq!(tree_usage(99, &procs, 1.0), Usage::default());
    }

    #[test]
    fn survives_pid_cycles() {
        let procs = [(1, 2, 1.0, 1), (2, 1, 1.0, 1)];
        assert_eq!(tree_usage(1, &procs, 1.0).processes, 2);
    }

    #[test]
    fn measures_own_process() {
        let me = std::process::id();
        let mut m = Monitor::default();
        let u = m.measure(&[me]);
        assert!(u[&me].mem > 0);
    }
}
