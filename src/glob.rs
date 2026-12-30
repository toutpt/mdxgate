//! Minimal glob matching for `--ignore-pattern`: `*` and `?` match within
//! a path segment, `**` matches across segments.

/// Return true when the path matches the glob pattern. Leading `./` is
/// stripped from both before matching.
pub fn is_match(pattern: &str, path: &str) -> bool {
    let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
    let path = path.strip_prefix("./").unwrap_or(path);
    let pattern_segments: Vec<&str> = pattern.split('/').collect();
    let path_segments: Vec<&str> = path.split('/').collect();
    match_segments(&pattern_segments, &path_segments)
}

fn match_segments(pattern: &[&str], path: &[&str]) -> bool {
    let Some((first, rest)) = pattern.split_first() else {
        return path.is_empty();
    };
    if *first == "**" {
        return (0..=path.len()).any(|skip| match_segments(rest, &path[skip..]));
    }
    let Some((segment, remaining)) = path.split_first() else {
        return false;
    };
    match_segment(first, segment) && match_segments(rest, remaining)
}

fn match_segment(pattern: &str, segment: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let segment: Vec<char> = segment.chars().collect();
    match_chars(&pattern, &segment)
}

fn match_chars(pattern: &[char], segment: &[char]) -> bool {
    let Some((first, rest)) = pattern.split_first() else {
        return segment.is_empty();
    };
    match first {
        '*' => (0..=segment.len()).any(|skip| match_chars(rest, &segment[skip..])),
        '?' => !segment.is_empty() && match_chars(rest, &segment[1..]),
        c => !segment.is_empty() && segment[0] == *c && match_chars(rest, &segment[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_matches_within_a_segment() {
        assert!(is_match("*.md", "README.md"));
        assert!(is_match("*.md", "readme.md"));
        assert!(!is_match("*.md", "docs/README.md"));
        assert!(!is_match("*.md", "README.mmd"));
    }

    #[test]
    fn double_star_matches_across_segments() {
        assert!(is_match("**/*.md", "README.md"));
        assert!(is_match("**/*.md", "docs/deep/README.md"));
        assert!(is_match("docs/**", "docs/a/b.md"));
        assert!(is_match("**/skip.md", "a/b/skip.md"));
        assert!(!is_match("**/*.md", "README.mmd"));
    }

    #[test]
    fn question_mark_matches_one_character() {
        assert!(is_match("?.md", "a.md"));
        assert!(!is_match("?.md", "ab.md"));
    }

    #[test]
    fn exact_patterns_match() {
        assert!(is_match("docs/skip.md", "docs/skip.md"));
        assert!(!is_match("docs/skip.md", "docs/keep.md"));
        assert!(is_match("./docs/skip.md", "./docs/skip.md"));
    }

    #[test]
    fn leading_dot_slash_is_stripped() {
        assert!(is_match("docs/*.md", "./docs/a.md"));
        assert!(is_match("./docs/*.md", "docs/a.md"));
    }
}
