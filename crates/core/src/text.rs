//! Tokens and word matching for search.

/// Call `f` with each lowercase word token of `s`. Splits on anything that
/// is not a letter or digit, and also yields the parts of camelCase words
/// (`PairTimeout` gives `pairtimeout`, `pair`, `timeout`). Tokens shorter
/// than two characters are skipped. Allocates only for words that need
/// lowercasing.
pub fn each_token(s: &str, mut f: impl FnMut(&str)) {
    let mut buf = String::new();
    let lower = |part: &str, buf: &mut String, f: &mut dyn FnMut(&str)| {
        if part.chars().nth(1).is_some() {
            buf.clear();
            buf.extend(part.chars().flat_map(char::to_lowercase));
            f(buf);
        }
    };
    for word in s.split(|c: char| !c.is_alphanumeric()) {
        if word.chars().nth(1).is_none() {
            continue;
        }
        if !word.chars().any(char::is_uppercase) {
            f(word);
            continue;
        }
        lower(word, &mut buf, &mut f);
        // camelCase parts: split before an uppercase letter that follows a
        // lowercase letter or digit.
        let mut start = 0;
        let mut prev_lower = false;
        for (i, c) in word.char_indices() {
            if c.is_uppercase() && prev_lower {
                lower(&word[start..i], &mut buf, &mut f);
                start = i;
            }
            prev_lower = c.is_lowercase() || c.is_ascii_digit();
        }
        if start > 0 {
            lower(&word[start..], &mut buf, &mut f);
        }
    }
}

/// Collect `each_token` into a vector.
pub fn tokens(s: &str, out: &mut Vec<String>) {
    each_token(s, |t| out.push(t.to_string()));
}

/// How well a query word matches a token: 1.0 exact, 0.8 prefix, 0.5 within
/// a typo (words of 5-7 letters) or two (8 or more), 0 otherwise. Short
/// words get no typos: `rust` must not find `just`.
pub fn word_match(query: &str, token: &str) -> f32 {
    if token == query {
        return 1.0;
    }
    if token.starts_with(query) {
        return 0.8;
    }
    let qn = query.chars().count();
    let max = match qn {
        0..=4 => return 0.0,
        5..=7 => 1,
        _ => 2,
    };
    let tn = token.chars().count();
    if tn.abs_diff(qn) > max {
        return 0.0;
    }
    if within(query, token, max) {
        0.5
    } else {
        0.0
    }
}

/// Optimal-string-alignment distance <= max (transpositions count once).
fn within(a: &str, b: &str, max: usize) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    let mut prev2 = vec![0usize; m + 1];
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut cur = vec![0usize; m + 1];
    for i in 1..=n {
        cur[0] = i;
        let mut row_min = cur[0];
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(prev2[j - 2] + 1);
            }
            cur[j] = v;
            row_min = row_min.min(v);
        }
        if row_min > max {
            return false;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m] <= max
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words() {
        let mut t = Vec::new();
        tokens("PairTimeout in pair_retry, a 3x speed-up HTTPServer", &mut t);
        assert_eq!(
            t,
            vec!["pairtimeout", "pair", "timeout", "in", "pair", "retry", "3x", "speed", "up", "httpserver"]
        );
    }

    #[test]
    fn non_ascii() {
        let mut t = Vec::new();
        tokens("Cauã Ação é", &mut t);
        assert_eq!(t, vec!["cauã", "ação"]);
    }

    #[test]
    fn matches() {
        assert_eq!(word_match("pair", "pair"), 1.0);
        assert_eq!(word_match("pair", "pairing"), 0.8);
        assert_eq!(word_match("paring", "pairing"), 0.5);
        assert_eq!(word_match("piaring", "pairing"), 0.5); // transposition
        assert_eq!(word_match("synchronise", "synchronize"), 0.5);
        assert_eq!(word_match("abc", "abd"), 0.0); // too short for typos
        assert_eq!(word_match("rust", "just"), 0.0);
        assert_eq!(word_match("timeout", "pairing"), 0.0);
    }
}
