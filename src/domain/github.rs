//! GitHub sem rede: descobrir o repositório pelo remote, montar a consulta de
//! pull requests e interpretar as respostas da API (PRs e notificações).

use std::collections::HashSet;

use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Repo {
    pub owner: String,
    pub name: String,
}

impl Repo {
    pub fn full(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    pub fn url(&self) -> String {
        format!("https://github.com/{}", self.full())
    }

    /// Página para abrir uma PR a partir de `branch`.
    pub fn compare_url(&self, branch: &str) -> String {
        format!("{}/compare/{}?expand=1", self.url(), branch)
    }
}

/// `owner/repo` de um remote do github.com (https, ssh ou `git@`).
pub fn parse_remote(url: &str) -> Option<Repo> {
    let u = url.trim();
    let rest = [
        "https://github.com/",
        "http://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
        "ssh://git@github.com:443/",
        "git://github.com/",
    ]
    .iter()
    .find_map(|p| u.strip_prefix(p))
    .or_else(|| {
        // https://usuario@github.com/owner/repo
        let (scheme, after) = u.split_once("://")?;
        let (_, host_path) = after.split_once('@')?;
        (scheme.starts_with("http")).then_some(host_path)?.strip_prefix("github.com/")
    })?;
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let mut parts = rest.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    if owner.is_empty() || name.is_empty() || parts.next().is_some() {
        return None;
    }
    Some(Repo { owner: owner.to_string(), name: name.to_string() })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checks {
    Passing,
    Failing,
    Pending,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Review {
    Approved,
    ChangesRequested,
    Required,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pr {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    pub draft: bool,
    pub head: String,
    pub base: String,
    /// A branch vem de um fork (não dá para fazer checkout direto).
    pub from_fork: bool,
    pub checks: Checks,
    pub review: Review,
    pub additions: u64,
    pub deletions: u64,
    pub comments: u64,
    pub updated: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrList {
    pub viewer: String,
    pub mine: Vec<Pr>,
    pub to_review: Vec<Pr>,
    pub others: Vec<Pr>,
}

const PR_FIELDS: &str = "number title url isDraft updatedAt headRefName baseRefName isCrossRepository \
     author { login } reviewDecision additions deletions comments { totalCount } \
     commits(last: 1) { nodes { commit { statusCheckRollup { state } } } }";

/// Corpo da consulta GraphQL: PRs abertas do repositório e as que pedem a sua revisão.
pub fn prs_query(repo: &Repo) -> Value {
    let q = format!(
        "query($all: String!, $review: String!) {{ viewer {{ login }} \
         all: search(query: $all, type: ISSUE, first: 50) {{ nodes {{ ... on PullRequest {{ {PR_FIELDS} }} }} }} \
         review: search(query: $review, type: ISSUE, first: 30) {{ nodes {{ ... on PullRequest {{ number }} }} }} }}"
    );
    let base = format!("repo:{} is:pr is:open", repo.full());
    json!({
        "query": q,
        "variables": { "all": format!("{base} sort:updated-desc"), "review": format!("{base} review-requested:@me") }
    })
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn n(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

fn parse_pr(v: &Value) -> Option<Pr> {
    let number = v.get("number")?.as_u64()?;
    let checks = match v.pointer("/commits/nodes/0/commit/statusCheckRollup/state").and_then(Value::as_str) {
        Some("SUCCESS") => Checks::Passing,
        Some("FAILURE" | "ERROR") => Checks::Failing,
        Some("PENDING" | "EXPECTED") => Checks::Pending,
        _ => Checks::None,
    };
    let review = match v.get("reviewDecision").and_then(Value::as_str) {
        Some("APPROVED") => Review::Approved,
        Some("CHANGES_REQUESTED") => Review::ChangesRequested,
        Some("REVIEW_REQUIRED") => Review::Required,
        _ => Review::None,
    };
    Some(Pr {
        number,
        title: s(v, "title"),
        url: s(v, "url"),
        author: v.pointer("/author/login").and_then(Value::as_str).unwrap_or("ghost").to_string(),
        draft: v.get("isDraft").and_then(Value::as_bool).unwrap_or(false),
        head: s(v, "headRefName"),
        base: s(v, "baseRefName"),
        from_fork: v.get("isCrossRepository").and_then(Value::as_bool).unwrap_or(false),
        checks,
        review,
        additions: n(v, "additions"),
        deletions: n(v, "deletions"),
        comments: v.pointer("/comments/totalCount").and_then(Value::as_u64).unwrap_or(0),
        updated: parse_time(&s(v, "updatedAt")),
    })
}

/// Resposta da consulta de [`prs_query`] separada em: suas, pedindo sua revisão, outras.
pub fn parse_prs(body: &str) -> Result<PrList, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("resposta inválida do GitHub: {e}"))?;
    if let Some(msg) = v.pointer("/errors/0/message").and_then(Value::as_str) {
        return Err(format!("GitHub: {msg}"));
    }
    let data = v.get("data").ok_or("resposta do GitHub sem dados")?;
    let viewer = data.pointer("/viewer/login").and_then(Value::as_str).unwrap_or_default().to_string();
    let review: HashSet<u64> = data
        .pointer("/review/nodes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.get("number").and_then(Value::as_u64)).collect())
        .unwrap_or_default();
    let mut out = PrList { viewer: viewer.clone(), ..Default::default() };
    for pr in data.pointer("/all/nodes").and_then(Value::as_array).into_iter().flatten().filter_map(parse_pr) {
        if pr.author.eq_ignore_ascii_case(&viewer) {
            out.mine.push(pr);
        } else if review.contains(&pr.number) {
            out.to_review.push(pr);
        } else {
            out.others.push(pr);
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub id: String,
    pub updated: String,
    pub title: String,
    /// PullRequest, Issue, CheckSuite, Release, Discussion…
    pub kind: String,
    pub reason: String,
    pub repo: String,
    /// Página no navegador.
    pub url: String,
}

impl Notification {
    pub fn key(&self) -> (String, String) {
        (self.id.clone(), self.updated.clone())
    }
}

/// Lista de `GET /notifications`.
pub fn parse_notifications(body: &str) -> Result<Vec<Notification>, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("resposta inválida do GitHub: {e}"))?;
    let arr = v.as_array().ok_or("resposta do GitHub não é uma lista")?;
    Ok(arr
        .iter()
        .map(|x| {
            let repo = x.pointer("/repository/full_name").and_then(Value::as_str).unwrap_or_default().to_string();
            let kind = x.pointer("/subject/type").and_then(Value::as_str).unwrap_or_default().to_string();
            let api = x.pointer("/subject/url").and_then(Value::as_str).unwrap_or_default();
            Notification {
                id: s(x, "id"),
                updated: s(x, "updated_at"),
                title: x.pointer("/subject/title").and_then(Value::as_str).unwrap_or_default().to_string(),
                url: html_url(api, &repo),
                kind,
                reason: s(x, "reason"),
                repo,
            }
        })
        .collect())
}

/// Endereço da API (`api.github.com/repos/o/r/pulls/12`) para a página
/// (`github.com/o/r/pull/12`). Sem endereço: as notificações do repositório.
pub fn html_url(api: &str, repo: &str) -> String {
    if let Some(rest) = api.strip_prefix("https://api.github.com/repos/") {
        let mut parts: Vec<&str> = rest.split('/').collect();
        if parts.len() >= 4 {
            parts[2] = match parts[2] {
                "pulls" => "pull",
                "commits" => "commit",
                "releases" => "releases/tag",
                other => other,
            };
            if parts[2] == "releases/tag" {
                // /releases/123 é id, não tag: manda para a lista de releases
                return format!("https://github.com/{}/{}/releases", parts[0], parts[1]);
            }
            return format!("https://github.com/{}", parts.join("/"));
        }
    }
    if repo.is_empty() {
        "https://github.com/notifications".into()
    } else {
        format!("https://github.com/notifications?query=repo%3A{repo}")
    }
}

pub fn reason_label(reason: &str) -> &'static str {
    match reason {
        "review_requested" => "pediram sua revisão",
        "mention" | "team_mention" => "mencionaram você",
        "comment" => "novo comentário",
        "author" => "atividade na sua PR/issue",
        "assign" => "atribuído a você",
        "state_change" => "mudou de estado",
        "ci_activity" => "CI terminou",
        "approval_requested" => "pediram sua aprovação",
        "security_alert" => "alerta de segurança",
        "subscribed" | "manual" => "atividade",
        _ => "atividade",
    }
}

/// Notificações que ainda não foram mostradas.
pub fn fresh<'a>(list: &'a [Notification], seen: &HashSet<(String, String)>) -> Vec<&'a Notification> {
    list.iter().filter(|n| !seen.contains(&n.key())).collect()
}

/// `2026-12-21T15:20:00Z` → segundos Unix (0 se inválido).
pub fn parse_time(t: &str) -> i64 {
    let b = t.as_bytes();
    if b.len() < 19 {
        return 0;
    }
    let num = |a: usize, z: usize| t.get(a..z).and_then(|x| x.parse::<i64>().ok());
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(se)) =
        (num(0, 4), num(5, 7), num(8, 10), num(11, 13), num(14, 16), num(17, 19))
    else {
        return 0;
    };
    // dias desde 1970-01-01 (algoritmo de Howard Hinnant)
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + h * 3600 + mi * 60 + se
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_from_github_in_every_format() {
        let r = Repo { owner: "srviniaviz".into(), name: "devvo-projects".into() };
        for url in [
            "https://github.com/srviniaviz/devvo-projects.git",
            "https://github.com/srviniaviz/devvo-projects",
            "https://github.com/srviniaviz/devvo-projects/",
            "git@github.com:srviniaviz/devvo-projects.git",
            "ssh://git@github.com/srviniaviz/devvo-projects.git",
            "https://token@github.com/srviniaviz/devvo-projects.git",
        ] {
            assert_eq!(parse_remote(url).as_ref(), Some(&r), "{url}");
        }
        assert_eq!(parse_remote("https://gitlab.com/a/b.git"), None);
        assert_eq!(parse_remote("https://github.com/so-o-dono"), None);
        assert_eq!(r.compare_url("feat/x"), "https://github.com/srviniaviz/devvo-projects/compare/feat/x?expand=1");
    }

    #[test]
    fn splits_pull_requests_by_who_needs_to_act() {
        let body = r#"{"data":{"viewer":{"login":"eu"},
          "all":{"nodes":[
            {"number":1,"title":"Minha","url":"u1","isDraft":true,"updatedAt":"2026-12-21T15:20:00Z",
             "headRefName":"feat/a","baseRefName":"main","isCrossRepository":false,"author":{"login":"Eu"},
             "reviewDecision":"APPROVED","additions":10,"deletions":2,"comments":{"totalCount":3},
             "commits":{"nodes":[{"commit":{"statusCheckRollup":{"state":"FAILURE"}}}]}},
            {"number":2,"title":"Revisar","url":"u2","author":{"login":"ana"},"reviewDecision":"REVIEW_REQUIRED",
             "commits":{"nodes":[{"commit":{"statusCheckRollup":null}}]}},
            {"number":3,"title":"Outra","url":"u3","author":null,"isCrossRepository":true}
          ]},
          "review":{"nodes":[{"number":2}]}}}"#;
        let l = parse_prs(body).unwrap();
        assert_eq!(l.viewer, "eu");
        assert_eq!(l.mine.len(), 1);
        let m = &l.mine[0];
        assert!(m.draft);
        assert_eq!((m.checks, m.review, m.comments, m.additions), (Checks::Failing, Review::Approved, 3, 10));
        assert_eq!(m.updated, 1_797_866_400);
        assert_eq!(l.to_review[0].number, 2);
        assert_eq!(l.to_review[0].checks, Checks::None);
        assert_eq!(l.others[0].author, "ghost");
        assert!(l.others[0].from_fork);
    }

    #[test]
    fn graphql_errors_become_messages() {
        let e = parse_prs(r#"{"errors":[{"message":"Bad credentials"}]}"#).unwrap_err();
        assert!(e.contains("Bad credentials"));
    }

    #[test]
    fn notifications_link_to_the_web_page() {
        let body = r#"[{"id":"9","updated_at":"2026-12-21T10:00:00Z","reason":"review_requested",
            "subject":{"title":"Corrige login","url":"https://api.github.com/repos/o/r/pulls/12","type":"PullRequest"},
            "repository":{"full_name":"o/r"}},
          {"id":"10","updated_at":"x","reason":"ci_activity",
            "subject":{"title":"CI","url":null,"type":"CheckSuite"},"repository":{"full_name":"o/r"}}]"#;
        let l = parse_notifications(body).unwrap();
        assert_eq!(l[0].url, "https://github.com/o/r/pull/12");
        assert_eq!(reason_label(&l[0].reason), "pediram sua revisão");
        assert_eq!(l[1].url, "https://github.com/notifications?query=repo%3Ao/r");
        assert_eq!(html_url("https://api.github.com/repos/o/r/issues/5", "o/r"), "https://github.com/o/r/issues/5");

        let mut seen = HashSet::new();
        seen.insert(l[0].key());
        let f = fresh(&l, &seen);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].id, "10");
    }

    #[test]
    fn parses_github_timestamps() {
        assert_eq!(parse_time("1970-01-01T00:00:00Z"), 0);
        assert_eq!(parse_time("2000-03-01T00:00:00Z"), 951_868_800);
        assert_eq!(parse_time("lixo"), 0);
    }
}
