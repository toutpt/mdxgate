mod links;

use std::path::{Path, PathBuf};

use links::{broken_relative_target, extract_link_targets};

#[derive(Debug, PartialEq, Eq)]
pub struct Problem {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub rule: &'static str,
    pub message: String,
}

pub fn check_source(path: &Path, text: &str) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        if let Some((ch, len)) = fence {
            if is_closing_fence(line, ch, len) {
                fence = None;
            }
            continue;
        }
        if let Some((ch, len)) = opening_fence(line) {
            fence = Some((ch, len));
            continue;
        }
        if let Some(column) = box_art_column(line) {
            problems.push(Problem {
                path: path.to_path_buf(),
                line: line_number,
                column,
                rule: "md/box-art",
                message: "box-art diagram: use a mermaid diagram instead".to_string(),
            });
        }
        for (target, column) in extract_link_targets(line) {
            if let Some(broken) = broken_relative_target(path, &target) {
                problems.push(Problem {
                    path: path.to_path_buf(),
                    line: line_number,
                    column,
                    rule: "md/broken-link",
                    message: format!("broken link: {broken}"),
                });
            }
        }
    }
    problems
}

fn opening_fence(line: &str) -> Option<(u8, usize)> {
    let trimmed = line.trim_start();
    let bytes = trimmed.as_bytes();
    let ch = *bytes.first()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let len = bytes.iter().take_while(|&&b| b == ch).count();
    (len >= 3).then_some((ch, len))
}

fn is_closing_fence(line: &str, ch: u8, len: usize) -> bool {
    let trimmed = line.trim();
    let bytes = trimmed.as_bytes();
    let count = bytes.iter().take_while(|&&b| b == ch).count();
    count >= len && bytes[count..].iter().all(|b| b.is_ascii_whitespace())
}

fn box_art_column(line: &str) -> Option<usize> {
    for (byte_index, c) in line.char_indices() {
        if ('\u{2500}'..='\u{257F}').contains(&c) {
            return Some(char_column(line, byte_index));
        }
    }
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] == b'-' {
                j += 1;
            }
            if j - i >= 3 && j < bytes.len() && bytes[j] == b'+' {
                return Some(char_column(line, i));
            }
        }
        i += 1;
    }
    None
}

pub(crate) fn char_column(line: &str, byte_index: usize) -> usize {
    line[..byte_index].chars().count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_ascii_box_art_with_column() {
        assert_eq!(box_art_column("+---+---+"), Some(1));
        assert_eq!(box_art_column("  +---+"), Some(3));
        assert_eq!(box_art_column("a + b = c"), None);
        assert_eq!(box_art_column("ordinary text"), None);
    }

    #[test]
    fn detects_unicode_box_art_with_column() {
        assert_eq!(box_art_column("┌───┐"), Some(1));
        assert_eq!(box_art_column("text │ cell │"), Some(6));
        assert_eq!(box_art_column("ordinary text"), None);
    }

    #[test]
    fn check_source_skips_fenced_code() {
        let path = Path::new("readme.md");
        let text = "# T\n\n```md\n[broken](./missing.md)\n+---+\n```\n";
        assert!(check_source(path, text).is_empty());
    }

    #[test]
    fn check_source_reports_line_and_column() {
        let path = Path::new("readme.md");
        let text = "# T\n\nsee [guide](./missing.md)\n";
        let problems = check_source(path, text);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].line, 3);
        assert_eq!(problems[0].column, 5);
        assert_eq!(problems[0].rule, "md/broken-link");
    }

    #[test]
    fn fence_helpers_open_and_close() {
        assert_eq!(opening_fence("```mermaid"), Some((b'`', 3)));
        assert_eq!(opening_fence("~~~"), Some((b'~', 3)));
        assert_eq!(opening_fence("``"), None);
        assert_eq!(opening_fence("text"), None);
        assert!(is_closing_fence("```", b'`', 3));
        assert!(is_closing_fence("````", b'`', 3));
        assert!(!is_closing_fence("``` rust", b'`', 3));
        assert!(!is_closing_fence("~~~", b'`', 3));
    }
}
