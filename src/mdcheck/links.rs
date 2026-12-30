use std::path::Path;

use super::char_column;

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

fn first_token(inner: &str) -> String {
    let inner = inner.trim();
    if let Some(rest) = inner.strip_prefix('<') {
        if let Some(end) = rest.find('>') {
            return rest[..end].to_string();
        }
    }
    inner.split_whitespace().next().unwrap_or("").to_string()
}

pub fn broken_relative_target(file: &Path, target: &str) -> Option<String> {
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
    use std::fs;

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
}
