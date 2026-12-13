use std::path::Path;

use super::git;
use super::switch::{Saved, saved_changes};

/// Branches e as alterações guardadas automaticamente em cada uma.
#[derive(Clone, Debug, Default)]
pub struct BranchList {
    pub branches: Vec<Branch>,
    pub saved: Vec<Saved>,
}

impl BranchList {
    pub fn saved_for(&self, branch: &str) -> Option<&Saved> {
        super::switch::saved_for(&self.saved, branch)
    }
}

pub fn branch_list(dir: &Path) -> Result<BranchList, String> {
    Ok(BranchList { branches: branches(dir)?, saved: saved_changes(dir)? })
}

#[derive(Clone, Debug)]
pub struct Branch {
    pub name: String,
    pub remote: bool,
    pub current: bool,
    pub upstream: String,
    pub track: String,
    pub time: i64,
    pub subject: String,
}

pub fn branches(dir: &Path) -> Result<Vec<Branch>, String> {
    let raw = git(
        dir,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)%1f%(refname:short)%1f%(HEAD)%1f%(upstream:short)%1f%(upstream:track)%1f%(committerdate:unix)%1f%(contents:subject)",
            "refs/heads",
            "refs/remotes",
        ],
    )?;
    Ok(parse_branches(&raw))
}

/// Interpreta a saída de `for-each-ref` com campos separados por 0x1F.
pub fn parse_branches(raw: &str) -> Vec<Branch> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let p: Vec<&str> = line.split('\x1f').collect();
        if p.len() < 7 || p[0].ends_with("/HEAD") {
            continue;
        }
        out.push(Branch {
            remote: p[0].starts_with("refs/remotes/"),
            name: p[1].to_string(),
            current: p[2] == "*",
            upstream: p[3].to_string(),
            track: p[4].trim_matches(|c| c == '[' || c == ']').to_string(),
            time: p[5].parse().unwrap_or(0),
            subject: p[6].to_string(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_local_and_remote_and_skips_remote_head() {
        let raw = [
            "refs/heads/main\x1fmain\x1f*\x1forigin/main\x1f[ahead 1, behind 2]\x1f1700000000\x1finicial",
            "refs/heads/feat\x1ffeat\x1f \x1f\x1f\x1f1700000001\x1fwip",
            "refs/remotes/origin/HEAD\x1forigin\x1f \x1f\x1f\x1f0\x1f",
            "refs/remotes/origin/main\x1forigin/main\x1f \x1f\x1f\x1f1700000000\x1finicial",
        ]
        .join("\n");
        let b = parse_branches(&raw);
        assert_eq!(b.len(), 3);
        assert!(b[0].current && !b[0].remote);
        assert_eq!(b[0].track, "ahead 1, behind 2");
        assert!(!b[1].current);
        assert!(b[2].remote);
        assert_eq!(b[2].name, "origin/main");
    }
}
