use std::path::Path;

use super::git;

#[derive(Clone, Debug)]
pub struct Commit {
    pub short: String,
    pub subject: String,
    pub author: String,
    pub time: i64,
    pub refs: String,
}

pub fn log(dir: &Path) -> Result<Vec<Commit>, String> {
    let raw = match git(dir, &["log", "-n", "200", "--format=%h%x1f%s%x1f%an%x1f%ct%x1f%D%x1e"]) {
        Ok(r) => r,
        Err(e) if e.contains("does not have any commits") => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    Ok(parse_log(&raw))
}

/// Registros separados por 0x1E, campos por 0x1F.
pub fn parse_log(raw: &str) -> Vec<Commit> {
    raw.split('\x1e')
        .filter_map(|rec| {
            let p: Vec<&str> = rec.trim_matches('\n').split('\x1f').collect();
            (p.len() >= 5).then(|| Commit {
                short: p[0].into(),
                subject: p[1].into(),
                author: p[2].into(),
                time: p[3].parse().unwrap_or(0),
                refs: p[4].into(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_records_with_refs() {
        let raw = "abc1234\x1ffix: bug\x1fAna\x1f1700000000\x1fHEAD -> main, origin/main\x1e\ndef5678\x1finicial\x1fBia\x1f1690000000\x1f\x1e\n";
        let c = parse_log(raw);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].short, "abc1234");
        assert_eq!(c[0].refs, "HEAD -> main, origin/main");
        assert_eq!(c[1].author, "Bia");
        assert_eq!(c[1].time, 1690000000);
    }

    #[test]
    fn subject_may_contain_separators_of_other_formats() {
        let c = parse_log("a\x1fmsg | com ; símbolos\x1fX\x1f1\x1f\x1e");
        assert_eq!(c[0].subject, "msg | com ; símbolos");
    }
}
