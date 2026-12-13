//! Reconhece links na saída do terminal: `src/main.rs:42:7`, `C:\x\y.ts(10,5)`,
//! `https://...`. Ctrl+clique abre no editor (na linha) ou no navegador.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Url(String),
    File { path: String, line: Option<usize>, col: Option<usize> },
}

/// Pega o "token" (sequência sem espaços) que contém a coluna `col` de `line`.
/// Retorna o token e seu intervalo de colunas (em caracteres).
pub fn token_at(line: &str, col: usize) -> Option<(String, std::ops::Range<usize>)> {
    let chars: Vec<char> = line.chars().collect();
    if col >= chars.len() || is_sep(chars[col]) {
        return None;
    }
    let mut a = col;
    while a > 0 && !is_sep(chars[a - 1]) {
        a -= 1;
    }
    let mut b = col;
    while b < chars.len() && !is_sep(chars[b]) {
        b += 1;
    }
    // tira pontuação que costuma colar no fim ("arquivo.rs:3," "(veja x.rs)")
    while b > a && matches!(chars[b - 1], ',' | '.' | ';' | ':' | '\'' | '"' | ']' | '>') {
        b -= 1;
    }
    while a < b && matches!(chars[a], '\'' | '"' | '[' | '<' | '(') {
        a += 1;
    }
    (a < b && (a..b).contains(&col)).then(|| (chars[a..b].iter().collect(), a..b))
}

fn is_sep(c: char) -> bool {
    c.is_whitespace() || c == '│' || c == '|'
}

pub fn parse(token: &str) -> Option<Link> {
    let t = token.trim_end_matches(')');
    if t.starts_with("http://") || t.starts_with("https://") {
        return Some(Link::Url(token.trim_end_matches([')', ']']).to_string()));
    }
    // estilo MSBuild/TypeScript: arquivo(linha,coluna)
    let (body, paren) = match token.split_once('(') {
        Some((b, rest)) if rest.ends_with(')') => (b, Some(&rest[..rest.len() - 1])),
        _ => (t, None),
    };
    let (path, line, col) = if let Some(p) = paren {
        let mut it = p.split(',');
        (body, it.next().and_then(|x| x.trim().parse().ok()), it.next().and_then(|x| x.trim().parse().ok()))
    } else {
        split_line_col(body)
    };
    looks_like_path(path).then(|| Link::File { path: path.to_string(), line, col })
}

/// `a.rs:10:5` → (a.rs, 10, 5). Cuidado com `C:\` (dois pontos da unidade).
fn split_line_col(s: &str) -> (&str, Option<usize>, Option<usize>) {
    let mut parts: Vec<&str> = s.rsplitn(3, ':').collect();
    parts.reverse();
    let num = |x: &str| x.parse::<usize>().ok().filter(|_| !x.is_empty());
    match parts.as_slice() {
        [p, l, c] if num(l).is_some() && num(c).is_some() => (p, num(l), num(c)),
        [p, x, l] if num(l).is_some() && num(x).is_none() => (&s[..p.len() + 1 + x.len()], num(l), None),
        [p, l] if num(l).is_some() => (p, num(l), None),
        _ => (s, None, None),
    }
}

fn looks_like_path(p: &str) -> bool {
    if p.len() < 3 || p.starts_with('-') || p.contains("://") {
        return false;
    }
    let file = p.rsplit(['/', '\\']).next().unwrap_or(p);
    let has_ext = file.rsplit_once('.').is_some_and(|(n, e)| {
        !n.is_empty()
            && (1..=8).contains(&e.len())
            && e.chars().all(|c| c.is_ascii_alphanumeric())
            && e.chars().any(|c| c.is_ascii_alphabetic())
    });
    let has_sep = p.contains('/') || p.contains('\\');
    has_ext || (has_sep && !file.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, line: Option<usize>, col: Option<usize>) -> Option<Link> {
        Some(Link::File { path: path.into(), line, col })
    }

    #[test]
    fn rust_and_node_style_locations() {
        assert_eq!(parse("src/main.rs:42:7"), file("src/main.rs", Some(42), Some(7)));
        assert_eq!(parse("src/main.rs:42"), file("src/main.rs", Some(42), None));
        assert_eq!(parse("./app/page.tsx"), file("./app/page.tsx", None, None));
    }

    #[test]
    fn windows_paths_keep_the_drive() {
        assert_eq!(parse(r"C:\proj\src\a.ts:10:5"), file(r"C:\proj\src\a.ts", Some(10), Some(5)));
        assert_eq!(parse(r"C:\proj\src\a.ts:10"), file(r"C:\proj\src\a.ts", Some(10), None));
        assert_eq!(parse(r"C:\proj\src\a.ts(10,5)"), file(r"C:\proj\src\a.ts", Some(10), Some(5)));
        assert_eq!(parse(r"C:\proj\README.md"), file(r"C:\proj\README.md", None, None));
    }

    #[test]
    fn urls() {
        assert_eq!(parse("https://localhost:3000/"), Some(Link::Url("https://localhost:3000/".into())));
    }

    #[test]
    fn rejects_non_paths() {
        for t in ["--release", "1.2", "ok", "x", "12:30"] {
            assert_eq!(parse(t), None, "{t}");
        }
    }

    #[test]
    fn token_strips_surrounding_punctuation() {
        let line = "error at (src/lib.rs:3:1), veja";
        let col = line.find("lib").unwrap();
        let (tok, range) = token_at(line, col).unwrap();
        assert_eq!(tok, "src/lib.rs:3:1)");
        assert_eq!(parse(&tok), file("src/lib.rs", Some(3), Some(1)));
        assert!(range.contains(&col));
        assert_eq!(token_at(line, 5), None, "espaço não é token");
        assert_eq!(token_at("  --> src/a.rs:1:2", 8).unwrap().0, "src/a.rs:1:2");
    }
}
