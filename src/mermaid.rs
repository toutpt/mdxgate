//! Heuristic Mermaid diagram validation.
//!
//! The linter is deliberately shallow: it catches the mistakes that break
//! rendering most often (a missing diagram type declaration, unbalanced
//! brackets, empty blocks) without pulling in a full Mermaid parser.
//!
//! Diagrams come from two official sources: fenced `mermaid` code blocks
//! inside Markdown, and standalone diagram files (`.mmd`, `.mermaid`) or
//! raw diagram text on stdin, which are linted as a single block.

use std::path::Path;

/// A lint warning attached to a source line.
#[derive(Debug, PartialEq, Eq)]
pub struct Warning {
    pub line: usize,
    pub message: String,
    pub fix: Option<String>,
}

/// A mermaid code block: the line its opening fence is on, plus each
/// content line with its absolute line number.
#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub start_line: usize,
    pub lines: Vec<(usize, String)>,
}

/// Diagram type declarations recognized on the first line of a block,
/// lowercased.
const DIAGRAM_TYPES: &[&str] = &[
    "flowchart",
    "graph",
    "sequencediagram",
    "classdiagram",
    "classdiagram-v2",
    "statediagram",
    "statediagram-v2",
    "erdiagram",
    "journey",
    "gantt",
    "pie",
    "quadrantchart",
    "requirementdiagram",
    "gitgraph",
    "mindmap",
    "timeline",
    "sankey-beta",
    "xychart-beta",
    "block-beta",
    "packet-beta",
    "kanban",
    "architecture-beta",
    "radar-beta",
    "treemap-beta",
    "c4context",
    "c4container",
    "c4component",
    "c4dynamic",
    "c4deployment",
];

/// Extract every mermaid code block from a Markdown source. Blocks inside
/// other code fences are ignored, and an unclosed fence still yields the
/// block collected so far.
pub fn extract_mermaid_blocks(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    let mut current: Option<Block> = None;
    for (index, line) in source.lines().enumerate() {
        let line_number = index + 1;
        if let Some((ch, len)) = fence {
            if is_closing_fence(line, ch, len) {
                fence = None;
                if let Some(block) = current.take() {
                    blocks.push(block);
                }
            } else if let Some(block) = &mut current {
                block.lines.push((line_number, line.to_string()));
            }
        } else if let Some((ch, len, info)) = opening_fence(line) {
            fence = Some((ch, len));
            if info.eq_ignore_ascii_case("mermaid") {
                current = Some(Block {
                    start_line: line_number,
                    lines: Vec::new(),
                });
            }
        }
    }
    if let Some(block) = current.take() {
        blocks.push(block);
    }
    blocks
}

/// Whether a path is a standalone Mermaid diagram file (`.mmd` or
/// `.mermaid`, case-insensitive) whose whole content is raw diagram text.
pub fn is_raw_mermaid_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mmd") || ext.eq_ignore_ascii_case("mermaid"))
}

/// Whether the source contains any code fence opening line. Used to
/// distinguish Markdown piped through stdin from raw diagram text.
pub fn contains_code_fence(source: &str) -> bool {
    source.lines().any(|line| opening_fence(line).is_some())
}

/// Lint raw diagram text (standalone `.mmd`/`.mermaid` file or raw stdin)
/// as a single block whose lines are numbered from 1.
pub fn lint_raw(source: &str) -> Vec<Warning> {
    let block = Block {
        start_line: 1,
        lines: source
            .lines()
            .enumerate()
            .map(|(index, line)| (index + 1, line.to_string()))
            .collect(),
    };
    lint_block(&block)
}

/// Lint a single mermaid block.
pub fn lint_block(block: &Block) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let content: Vec<&(usize, String)> = block
        .lines
        .iter()
        .filter(|(_, line)| !line.trim().is_empty())
        .collect();
    let Some((first_line, first_text)) = content.first() else {
        warnings.push(Warning {
            line: block.start_line,
            message: "empty diagram: no content inside the mermaid block".to_string(),
            fix: Some("add a diagram declaration such as `flowchart TD`".to_string()),
        });
        return warnings;
    };
    let token = first_text
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    if !DIAGRAM_TYPES.contains(&token.as_str()) {
        warnings.push(Warning {
            line: *first_line,
            message: "missing diagram type: no diagram type declaration found".to_string(),
            fix: Some("start with flowchart, sequenceDiagram, etc.".to_string()),
        });
    }
    if bracket_imbalance(block).is_some() {
        warnings.push(Warning {
            line: block.start_line,
            message: "unbalanced brackets in diagram".to_string(),
            fix: Some(
                "close every opened bracket, or wrap labels containing brackets in double quotes"
                    .to_string(),
            ),
        });
    }
    warnings
}

/// Return the offending bracket when brackets are unbalanced, ignoring
/// anything inside double quotes.
fn bracket_imbalance(block: &Block) -> Option<char> {
    let mut stack: Vec<char> = Vec::new();
    let mut in_quote = false;
    for (_, line) in &block.lines {
        for c in line.chars() {
            if c == '"' {
                in_quote = !in_quote;
                continue;
            }
            if in_quote {
                continue;
            }
            match c {
                '(' | '[' | '{' => stack.push(c),
                ')' | ']' | '}' => {
                    let expected = match c {
                        ')' => '(',
                        ']' => '[',
                        '}' => '{',
                        _ => unreachable!(),
                    };
                    match stack.pop() {
                        Some(open) if open == expected => {}
                        _ => return Some(c),
                    }
                }
                _ => {}
            }
        }
    }
    stack.last().copied()
}

/// Return the fence character, length, and info string when the line opens
/// a code fence.
fn opening_fence(line: &str) -> Option<(u8, usize, String)> {
    let trimmed = line.trim_start();
    let bytes = trimmed.as_bytes();
    let ch = *bytes.first()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let len = bytes.iter().take_while(|&&b| b == ch).count();
    if len < 3 {
        return None;
    }
    let info = trimmed[len..]
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    Some((ch, len, info))
}

fn is_closing_fence(line: &str, ch: u8, len: usize) -> bool {
    let trimmed = line.trim();
    let bytes = trimmed.as_bytes();
    let count = bytes.iter().take_while(|&&b| b == ch).count();
    count >= len && bytes[count..].iter().all(|b| b.is_ascii_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(start_line: usize, lines: &[&str]) -> Block {
        Block {
            start_line,
            lines: lines
                .iter()
                .enumerate()
                .map(|(i, l)| (start_line + 1 + i, l.to_string()))
                .collect(),
        }
    }

    #[test]
    fn extracts_mermaid_block_with_absolute_lines() {
        let source = "# Title\n\n```mermaid\ngraph TD\n  A --> B\n```\n";
        let blocks = extract_mermaid_blocks(source);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].start_line, 3);
        assert_eq!(
            blocks[0].lines,
            vec![(4, "graph TD".to_string()), (5, "  A --> B".to_string())]
        );
    }

    #[test]
    fn ignores_non_mermaid_blocks() {
        let source = "```rust\nlet x = 1;\n```\n";
        assert!(extract_mermaid_blocks(source).is_empty());
    }

    #[test]
    fn ignores_mermaid_inside_other_fences() {
        let source = "````md\n```mermaid\ngraph TD\n```\n````\n";
        assert!(extract_mermaid_blocks(source).is_empty());
    }

    #[test]
    fn yields_block_from_unclosed_fence() {
        let source = "```mermaid\ngraph TD\n";
        let blocks = extract_mermaid_blocks(source);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].lines.len(), 1);
    }

    #[test]
    fn accepts_known_diagram_types() {
        for (first, expected) in [
            ("flowchart TD", true),
            ("graph TD", true),
            ("sequenceDiagram", true),
            ("stateDiagram-v2", true),
            ("sankey-beta", true),
            ("A --> B", false),
            ("this is not mermaid", false),
        ] {
            let warnings = lint_block(&block(1, &[first, "  A --> B"]));
            assert_eq!(
                warnings
                    .iter()
                    .any(|w| w.message.contains("missing diagram type")),
                !expected,
                "first line: {first}"
            );
        }
    }

    #[test]
    fn warns_on_missing_diagram_type_with_line_and_fix() {
        let warnings = lint_block(&block(10, &["A --> B"]));
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].line, 11);
        assert!(warnings[0].message.contains("missing diagram type"));
        assert!(warnings[0].fix.is_some());
    }

    #[test]
    fn warns_on_empty_block() {
        let warnings = lint_block(&block(3, &[]));
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].line, 3);
        assert!(warnings[0].message.contains("empty diagram"));
    }

    #[test]
    fn warns_on_unbalanced_brackets() {
        let warnings = lint_block(&block(1, &["flowchart TD", "  A[unclosed"]));
        assert!(warnings
            .iter()
            .any(|w| w.message.contains("unbalanced brackets")));
    }

    #[test]
    fn accepts_brackets_inside_quotes() {
        let warnings = lint_block(&block(
            1,
            &["flowchart TD", "  A[\"label (with) [brackets]\"] --> B"],
        ));
        assert!(warnings.is_empty());
    }

    #[test]
    fn accepts_balanced_braces() {
        let warnings = lint_block(&block(1, &["flowchart TD", "  A{x} --> B[y] --> C(z)"]));
        assert!(warnings.is_empty());
    }

    #[test]
    fn recognizes_raw_mermaid_extensions() {
        assert!(is_raw_mermaid_path(Path::new("diagram.mmd")));
        assert!(is_raw_mermaid_path(Path::new("diagram.mermaid")));
        assert!(is_raw_mermaid_path(Path::new("diagram.MMD")));
        assert!(is_raw_mermaid_path(Path::new("docs/diagram.mmd")));
        assert!(!is_raw_mermaid_path(Path::new("doc.md")));
        assert!(!is_raw_mermaid_path(Path::new("diagram")));
        assert!(!is_raw_mermaid_path(Path::new("diagram.mmd.txt")));
    }

    #[test]
    fn detects_code_fences() {
        assert!(contains_code_fence("# Doc\n\n```mermaid\ngraph TD\n```\n"));
        assert!(contains_code_fence("~~~\ncontent\n~~~\n"));
        assert!(!contains_code_fence("flowchart TD\n  A --> B\n"));
        assert!(!contains_code_fence(""));
    }

    #[test]
    fn lints_raw_diagram_text() {
        let warnings = lint_raw("flowchart TD\n  A --> B\n");
        assert!(warnings.is_empty());

        let warnings = lint_raw("A --> B\n");
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].line, 1);
        assert!(warnings[0].message.contains("missing diagram type"));

        let warnings = lint_raw("flowchart TD\n  A[unclosed\n");
        assert!(warnings
            .iter()
            .any(|w| w.message.contains("unbalanced brackets")));
    }

    #[test]
    fn lints_empty_raw_diagram_text() {
        let warnings = lint_raw("");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].message.contains("empty diagram"));
    }
}
