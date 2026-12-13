//! Busca aproximada para a troca rápida de projeto ("dvo" encontra "devvo").

/// Pontuação de `query` contra `text`, ou `None` se as letras não aparecem em
/// ordem. Maior é melhor: premia início de palavra e letras consecutivas.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let mut qi = 0;
    let mut total = 0;
    let mut prev: Option<usize> = None;
    for (i, c) in t.iter().enumerate() {
        if qi < q.len() && *c == q[qi] {
            let mut s = 1;
            if i == 0 || matches!(t[i - 1], '-' | '_' | ' ' | '.' | '/' | '\\') {
                s += 8;
            }
            if prev == Some(i.wrapping_sub(1)) {
                s += 5;
            }
            total += s;
            prev = Some(i);
            qi += 1;
        }
    }
    (qi == q.len()).then(|| total - t.len() as i32 / 4)
}

/// Índices de `items` que casam, do melhor para o pior (empate mantém a ordem).
pub fn rank<'a>(query: &str, items: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let mut v: Vec<(usize, i32)> =
        items.into_iter().enumerate().filter_map(|(i, s)| score(query, s).map(|sc| (i, sc))).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter().map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsequence_required() {
        assert!(score("dvo", "devvo").is_some());
        assert!(score("ovd", "devvo").is_none());
        assert_eq!(score("", "qualquer"), Some(0));
    }

    #[test]
    fn case_insensitive() {
        assert!(score("AVZ", "aviz-sistemas").is_some());
    }

    #[test]
    fn prefers_word_starts_and_runs() {
        let names = ["image-remaster", "romeu-sql", "remakes"];
        assert_eq!(rank("rem", names)[0], 2, "'remakes' começa com 'rem'");
        assert_eq!(rank("sql", names), [1]);
    }

    #[test]
    fn stable_on_ties() {
        assert_eq!(rank("", ["b", "a"]), [0, 1]);
    }
}
