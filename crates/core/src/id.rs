//! Post IDs: 6 characters of lowercase Crockford base32, always with at least
//! one digit, so an ID never reads as an English word and `[[answer]]` can't
//! be mistaken for a post link.

pub const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
pub const LEN: usize = 6;

pub fn is_id(s: &str) -> bool {
    s.len() == LEN
        && s.bytes().all(|b| ALPHABET.contains(&b))
        && s.bytes().any(|b| b.is_ascii_digit())
}

/// A fresh random ID. Callers check it isn't taken.
pub fn generate() -> String {
    loop {
        let s: String = (0..LEN)
            .map(|_| ALPHABET[fastrand::usize(..ALPHABET.len())] as char)
            .collect();
        if is_id(&s) {
            return s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_are_valid() {
        for _ in 0..1000 {
            assert!(is_id(&generate()));
        }
    }

    #[test]
    fn rejects_words_and_bad_chars() {
        assert!(is_id("7k3m9q"));
        assert!(!is_id("answer")); // no digit
        assert!(!is_id("7k3m9")); // short
        assert!(!is_id("7k3m9qq")); // long
        assert!(!is_id("7k3m9u")); // u is not in the alphabet
        assert!(!is_id("7K3M9Q")); // uppercase
        assert!(!is_id("7l3m9q")); // l is not in the alphabet
    }
}
