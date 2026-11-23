#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Rank {
    Exact,
    Prefix(usize),
    Substring(usize),
}

pub(crate) fn rank(name: &str, needle: &str) -> Option<Rank> {
    if name == needle {
        Some(Rank::Exact)
    } else if name.starts_with(needle) {
        Some(Rank::Prefix(name.chars().count()))
    } else if name.contains(needle) {
        Some(Rank::Substring(name.chars().count()))
    } else {
        None
    }
}

/// Return the best case-sensitive literal matches, sorted independently of input order.
pub(crate) fn select<T>(mut candidates: Vec<T>, needle: &str, name: impl Fn(&T) -> &str) -> Result<Option<T>, Vec<T>> {
    let Some(best) = candidates.iter().filter_map(|candidate| rank(name(candidate), needle)).min() else {
        return Ok(None);
    };
    candidates.retain(|candidate| rank(name(candidate), needle) == Some(best));
    candidates.sort_by(|left, right| name(left).cmp(name(right)));
    match candidates.len() {
        0 => Ok(None),
        1 => Ok(candidates.pop()),
        _ => Err(candidates),
    }
}

#[cfg(test)]
mod tests {
    use super::select;

    #[test]
    fn exact_then_unique_substring() {
        assert_eq!(select(vec!["foobar", "foo", "afoo"], "foo", |s| s), Ok(Some("foo")));
        assert_eq!(select(vec!["foobar", "other"], "foo", |s| s), Ok(Some("foobar")));
        assert_eq!(select(vec!["foobar"], "FOO", |s| s), Ok(None));
    }

    #[test]
    fn ambiguity_is_sorted_and_metacharacters_are_literal() {
        assert_eq!(select(vec!["longfoo", "zfoo", "afoo"], "foo", |s| s), Err(vec!["afoo", "zfoo"]));
        assert_eq!(select(vec!["foo", "x*foo"], "*", |s| s), Ok(Some("x*foo")));
    }

    #[test]
    fn prefixes_then_shortest_wins_independently_of_order() {
        for names in [vec!["foobar", "myfoo"], vec!["myfoo", "foobar"]] {
            assert_eq!(select(names, "foo", |s| s), Ok(Some("foobar")));
        }
        assert_eq!(select(vec!["fooabc", "foo猫猫"], "foo", |s| s), Ok(Some("foo猫猫")));
    }
}
