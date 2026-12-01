//! Small fuzzy matcher tuned for path-like strings ("aws/prod",
//! "github/work"). A port of `src/fuzzy.ts` from the TUI.
//!
//! Returns a score and the matched byte offsets, so the list can highlight
//! exactly what the query hit.

const EXACT_SUBSTRING: i32 = 120;
const SEGMENT_START: i32 = 40;
const WORD_BOUNDARY: i32 = 25;
const CONSECUTIVE: i32 = 18;
const CAMEL: i32 = 12;
const GAP: i32 = -2;
const LEADING: i32 = -1;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Match {
    pub score: i32,
    /// Byte offsets into the target of each matched character.
    pub positions: Vec<usize>,
}

fn is_boundary(prev: Option<char>) -> bool {
    matches!(prev, None | Some('/' | '-' | '_' | '.' | ' '))
}

/// Score `query` against `target`, ignoring case. None when the query isn't a
/// subsequence of the target.
pub fn fuzzy_match(target: &str, query: &str) -> Option<Match> {
    if query.is_empty() {
        return Some(Match::default());
    }

    // Work in chars, remembering each one's byte offset for highlighting.
    let chars: Vec<(usize, char)> = target.char_indices().collect();
    let lower: Vec<char> = chars
        .iter()
        .map(|(_, c)| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let q: Vec<char> = query
        .chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect();
    if q.len() > lower.len() {
        return None;
    }
    let last_slash = chars.iter().rposition(|(_, c)| *c == '/');
    let prev = |i: usize| (i > 0).then(|| chars[i - 1].1);

    // Fast path: a contiguous substring is always the best reading.
    if let Some(start) = lower.windows(q.len()).position(|w| w == q.as_slice()) {
        let mut score = EXACT_SUBSTRING + CONSECUTIVE * (q.len() as i32 - 1);
        if is_boundary(prev(start)) {
            score += SEGMENT_START;
        }
        score += LEADING * start as i32;
        if last_slash.is_none_or(|s| start > s) {
            score += WORD_BOUNDARY;
        }
        let positions = (start..start + q.len()).map(|i| chars[i].0).collect();
        return Some(Match { score, positions });
    }

    // Greedy subsequence walk, biased toward boundaries.
    let mut positions = Vec::with_capacity(q.len());
    let mut score = 0;
    let mut ti = 0;
    let mut last: Option<usize> = None;
    let mut first: Option<usize> = None;
    for qc in &q {
        let found = (ti..lower.len()).find(|&i| lower[i] == *qc)?;
        match last {
            Some(l) if found == l + 1 => score += CONSECUTIVE,
            Some(l) => score += GAP * ((found - l - 1).min(10) as i32),
            None => {}
        }
        if is_boundary(prev(found)) {
            score += SEGMENT_START;
        } else if chars[found].1.is_uppercase() {
            score += CAMEL;
        }
        positions.push(chars[found].0);
        first.get_or_insert(found);
        last = Some(found);
        ti = found + 1;
    }
    let first = first.unwrap_or(0);
    if last_slash.is_none_or(|s| first > s) {
        score += WORD_BOUNDARY;
    }
    score += LEADING * first as i32;
    Some(Match { score, positions })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substring_beats_subsequence() {
        let a = fuzzy_match("web/github", "git").unwrap();
        let b = fuzzy_match("google/ignite", "git").unwrap();
        assert!(a.score > b.score);
        assert_eq!(a.positions, vec![4, 5, 6]);
    }

    #[test]
    fn leaf_beats_folder() {
        let leaf = fuzzy_match("misc/aws", "aws").unwrap();
        let folder = fuzzy_match("aws/misc", "aws").unwrap();
        assert!(leaf.score > folder.score);
    }

    #[test]
    fn non_match() {
        assert!(fuzzy_match("github", "xyz").is_none());
        assert!(fuzzy_match("ab", "abc").is_none());
    }

    #[test]
    fn subsequence_positions_are_byte_offsets() {
        let m = fuzzy_match("café/menu", "cm").unwrap();
        assert_eq!(m.positions, vec![0, 6]);
    }

    #[test]
    fn case_insensitive() {
        assert!(fuzzy_match("GitHub", "github").is_some());
    }
}
