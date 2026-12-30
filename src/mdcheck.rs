//! Markdown checks: broken relative links and box-art diagrams.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A single problem found in a Markdown source.
#[derive(Debug, PartialEq, Eq)]
pub struct Problem {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub rule: &'static str,
    pub message: String,
}

/// Collect the checkable files under a directory: `.md`, `.mmd`, and
/// `.mermaid` files (case-insensitive), searched recursively, skipping
/// hidden files and directories. The result is sorted and deduplicated so
/// output is deterministic.
pub fn collect_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect_from_dir(dir, &mut files)?;
    files.sort();
    files.dedup();
    Ok(files)
}

fn collect_from_dir(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_from_dir(&path, files)?;
        } else if path.extension().is_some_and(|ext| {
            ext.eq_ignore_ascii_case("md")
                || ext.eq_ignore_ascii_case("mmd")
                || ext.eq_ignore_ascii_case("mermaid")
        }) {
            files.push(path);
        }
    }
    Ok(())
}

/// Check Markdown source text and return every problem found.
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

/// Return the fence character and length when the line opens a code fence.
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

/// Return the column of the first box-art character when the line contains
/// a box-art diagram: Unicode box-drawing characters or ASCII boxes such
/// as `+---+`.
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

fn char_column(line: &str, byte_index: usize) -> usize {
    line[..byte_index].chars().count() + 1
}

/// Extract the link targets of inline links, images, and reference
/// definitions found on a single line, each with the column of its opening
/// bracket. Code spans delimited by backticks are ignored.
pub fn extract_link_targets(line: &str) -> Vec<(String, usize)> {
    let bytes = line.as_bytes();
    let mut targets = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'`' => {
                let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
                i += run;
                while i < bytes.len() {
                    if bytes[i] == b'`' {
                        let close = bytes[i..].iter().take_while(|&&b| b == b'`').count();
                        i += close;
                        if close >= run {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'[' => {
                let column = char_column(line, i);
                if let Some((target, next)) = parse_link(bytes, i) {
                    if let Some(target) = target {
                        targets.push((target, column));
                    }
                    i = next;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    targets
}

/// Parse a link starting at `bytes[start]` (which must be `b'['`).
/// Returns the target when the link carries one on this line, and the
/// index just past the construct.
fn parse_link(bytes: &[u8], start: usize) -> Option<(Option<String>, usize)> {
    let mut depth = 0usize;
    let mut i = start;
    let mut close = None;
    while i < bytes.len() {
        match bytes[i] {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let close = close?;
    let after = close + 1;
    match bytes.get(after) {
        Some(b'(') => {
            let mut depth = 0usize;
            let mut j = after;
            while j < bytes.len() {
                match bytes[j] {
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            if j >= bytes.len() {
                return None;
            }
            let inner = String::from_utf8_lossy(&bytes[after + 1..j]).to_string();
            Some((Some(first_token(&inner)), j + 1))
        }
        Some(b':') => {
            let rest = String::from_utf8_lossy(&bytes[after + 1..]).to_string();
            Some((Some(first_token(rest.trim_start())), bytes.len()))
        }
        _ => Some((None, after)),
    }
}

/// Extract the target from link inner text: `<target>` or the first
/// whitespace-delimited token (dropping an optional title).
fn first_token(inner: &str) -> String {
    let inner = inner.trim();
    if let Some(rest) = inner.strip_prefix('<') {
        if let Some(end) = rest.find('>') {
            return rest[..end].to_string();
        }
    }
    inner.split_whitespace().next().unwrap_or("").to_string()
}

/// Return the target when it is a relative link whose destination does not
/// exist, or None when the target is external, an anchor, absolute, or
/// resolves to an existing path.
fn broken_relative_target(file: &Path, target: &str) -> Option<String> {
    let target = target.trim();
    if target.is_empty()
        || target.starts_with('#')
        || target.starts_with('/')
        || target.starts_with("//")
    {
        return None;
    }
    if has_uri_scheme(target) {
        return None;
    }
    let path_part = target.split(['#', '?']).next().unwrap_or("");
    if path_part.is_empty() {
        return None;
    }
    let base = file.parent().unwrap_or_else(|| Path::new("."));
    if base.join(path_part).exists() {
        None
    } else {
        Some(target.to_string())
    }
}

fn has_uri_scheme(target: &str) -> bool {
    let Some(colon) = target.find(':') else {
        return false;
    };
    let scheme = &target[..colon];
    scheme.len() > 1
        && scheme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_inline_link_target_with_column() {
        assert_eq!(
            extract_link_targets("see [the guide](./docs/guide.md) now"),
            vec![("./docs/guide.md".to_string(), 5)]
        );
    }

    #[test]
    fn extracts_image_target() {
        assert_eq!(
            extract_link_targets("![arch](./img/arch.png)"),
            vec![("./img/arch.png".to_string(), 2)]
        );
    }

    #[test]
    fn drops_optional_link_title() {
        assert_eq!(
            extract_link_targets("[guide](./guide.md \"The Guide\")"),
            vec![("./guide.md".to_string(), 1)]
        );
    }

    #[test]
    fn supports_angle_bracket_targets() {
        assert_eq!(
            extract_link_targets("[a](<./my file.md>)"),
            vec![("./my file.md".to_string(), 1)]
        );
    }

    #[test]
    fn extracts_reference_definition_target() {
        assert_eq!(
            extract_link_targets("[guide]: ./docs/guide.md"),
            vec![("./docs/guide.md".to_string(), 1)]
        );
    }

    #[test]
    fn ignores_links_inside_code_spans() {
        assert!(extract_link_targets("use `[x](./missing.md)` literally").is_empty());
    }

    #[test]
    fn ignores_reference_usages_without_target() {
        assert!(extract_link_targets("see [the guide][guide]").is_empty());
    }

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
    fn skips_external_and_anchor_targets() {
        let file = Path::new("/nonexistent-dir-xyz/readme.md");
        assert_eq!(broken_relative_target(file, "https://example.com"), None);
        assert_eq!(broken_relative_target(file, "mailto:a@example.com"), None);
        assert_eq!(broken_relative_target(file, "#section"), None);
        assert_eq!(broken_relative_target(file, "/absolute/path.md"), None);
        assert_eq!(broken_relative_target(file, "//example.com/x"), None);
    }

    #[test]
    fn reports_missing_relative_target() {
        let file = Path::new("/nonexistent-dir-xyz/readme.md");
        assert_eq!(
            broken_relative_target(file, "./missing.md"),
            Some("./missing.md".to_string())
        );
        assert_eq!(
            broken_relative_target(file, "docs/missing.md#section"),
            Some("docs/missing.md#section".to_string())
        );
    }

    #[test]
    fn strips_fragment_and_query_before_resolving() {
        let dir = std::env::temp_dir().join(format!("mdxgate-unit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("exists.md"), "# ok").unwrap();
        let file = dir.join("readme.md");
        fs::write(&file, "# readme").unwrap();
        assert_eq!(broken_relative_target(&file, "exists.md#top"), None);
        assert_eq!(broken_relative_target(&file, "exists.md?v=2"), None);
        let _ = fs::remove_dir_all(&dir);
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
