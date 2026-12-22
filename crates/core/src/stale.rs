//! Has the code a link points at changed since the link was pinned?

use imara_diff::intern::InternedInput;
use imara_diff::{diff, Algorithm};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnchorState {
    /// The linked lines are the same at HEAD.
    Fresh,
    /// The linked lines changed since the pinned commit.
    Stale,
    /// The file no longer exists at HEAD and git sees no rename.
    Gone,
    /// Can't tell: no git, the commit is unknown, or the file wasn't there.
    Unknown,
}

/// True when the 1-based inclusive `lines` of `old` were touched on the way
/// to `new`. `None` means the whole file. An insertion strictly inside the
/// range counts; one at its edges does not.
pub fn changed(old: &str, new: &str, lines: Option<(u32, u32)>) -> bool {
    let input = InternedInput::new(old, new);
    let mut hit = false;
    diff(Algorithm::Histogram, &input, |before: std::ops::Range<u32>, _after: std::ops::Range<u32>| {
        if hit {
            return;
        }
        hit = match lines {
            None => true,
            Some((a, b)) => {
                // 0-based half-open [lo, hi) for the linked lines.
                let (lo, hi) = (a - 1, b);
                if before.is_empty() {
                    before.start > lo && before.start < hi
                } else {
                    before.start < hi && before.end > lo
                }
            }
        };
    });
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "a\nb\nc\nd\ne\n";

    #[test]
    fn detects_changes_in_range_only() {
        let edit_c = "a\nb\nC\nd\ne\n";
        assert!(changed(OLD, edit_c, Some((2, 4))));
        assert!(!changed(OLD, edit_c, Some((4, 5))));
        assert!(changed(OLD, edit_c, None));
        assert!(!changed(OLD, OLD, None));
    }

    #[test]
    fn insertions() {
        let insert_top = "x\na\nb\nc\nd\ne\n";
        assert!(!changed(OLD, insert_top, Some((2, 3))), "lines moved down but unchanged");
        let insert_inside = "a\nb\nx\nc\nd\ne\n";
        assert!(changed(OLD, insert_inside, Some((2, 3))));
        assert!(!changed(OLD, insert_inside, Some((3, 4))), "insert at the edge");
    }

    #[test]
    fn deletions() {
        let del_d = "a\nb\nc\ne\n";
        assert!(changed(OLD, del_d, Some((4, 4))));
        assert!(!changed(OLD, del_d, Some((1, 2))));
    }
}
