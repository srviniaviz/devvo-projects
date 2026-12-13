//! O que precisa de atenção num projeto, a partir do status do git.

use super::git::{Area, Status};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Issue {
    /// Merge/rebase parado no meio ou arquivos em conflito.
    Conflict { op: Option<&'static str>, files: usize },
    /// Commits locais que não foram enviados.
    Unpushed(u32),
    /// Branch sem upstream: nada do que está nela foi enviado.
    NoUpstream,
    /// Commits no remoto que ainda não foram baixados.
    Behind(u32),
    /// Alterações não commitadas.
    Uncommitted(usize),
    /// Alterações guardadas ao trocar de branch.
    Saved(usize),
}

impl Issue {
    /// 0 = mais urgente.
    pub fn severity(&self) -> u8 {
        match self {
            Issue::Conflict { .. } => 0,
            Issue::Unpushed(_) | Issue::NoUpstream => 1,
            Issue::Behind(_) => 2,
            Issue::Uncommitted(_) | Issue::Saved(_) => 3,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Issue::Conflict { op: Some(op), files } => format!("{op} em andamento · {files} conflito(s)"),
            Issue::Conflict { op: None, files } => format!("{files} conflito(s)"),
            Issue::Unpushed(n) => format!("{n} commit(s) sem push"),
            Issue::NoUpstream => "branch sem upstream".into(),
            Issue::Behind(n) => format!("{n} commit(s) para baixar"),
            Issue::Uncommitted(n) => format!("{n} arquivo(s) não commitado(s)"),
            Issue::Saved(n) => format!("{n} alteração(ões) guardada(s)"),
        }
    }
}

/// Lista ordenada da mais urgente para a menos.
pub fn issues(st: &Status) -> Vec<Issue> {
    let mut v = vec![];
    let conflicts = st.count(Area::Conflict);
    if st.op.is_some() || conflicts > 0 {
        v.push(Issue::Conflict { op: st.op, files: conflicts });
    }
    if st.ahead > 0 {
        v.push(Issue::Unpushed(st.ahead));
    }
    if st.upstream.is_none() && !st.detached && !st.branch.is_empty() && st.has_commits {
        v.push(Issue::NoUpstream);
    }
    if st.behind > 0 {
        v.push(Issue::Behind(st.behind));
    }
    let changed = st.changed().saturating_sub(conflicts);
    if changed > 0 {
        v.push(Issue::Uncommitted(changed));
    }
    if st.saved > 0 {
        v.push(Issue::Saved(st.saved));
    }
    v.sort_by_key(Issue::severity);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::git::FileChange;

    fn st() -> Status {
        Status { branch: "main".into(), upstream: Some("origin/main".into()), has_commits: true, ..Default::default() }
    }

    #[test]
    fn clean_and_tracked_needs_nothing() {
        assert!(issues(&st()).is_empty());
    }

    #[test]
    fn orders_by_urgency() {
        let mut s = st();
        s.ahead = 2;
        s.behind = 1;
        s.saved = 1;
        s.op = Some("MERGE");
        s.files.push(FileChange { path: "a".into(), orig: None, code: "UU".into(), area: Area::Conflict });
        s.files.push(FileChange { path: "b".into(), orig: None, code: "M".into(), area: Area::Unstaged });
        let v = issues(&s);
        assert_eq!(v[0], Issue::Conflict { op: Some("MERGE"), files: 1 });
        assert_eq!(v[1], Issue::Unpushed(2));
        assert_eq!(v[2], Issue::Behind(1));
        assert!(v.contains(&Issue::Uncommitted(1)), "conflito não conta duas vezes");
        assert!(v.contains(&Issue::Saved(1)));
    }

    #[test]
    fn no_upstream_only_matters_with_commits() {
        let mut s = st();
        s.upstream = None;
        assert_eq!(issues(&s), [Issue::NoUpstream]);
        s.has_commits = false;
        assert!(issues(&s).is_empty());
        s.has_commits = true;
        s.detached = true;
        assert!(issues(&s).is_empty());
    }
}
