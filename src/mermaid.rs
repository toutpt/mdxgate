//! Heuristic Mermaid diagram validation.
//!
//! The linter is deliberately shallow: it catches the mistakes that break
//! rendering most often (a missing diagram type declaration, unbalanced
//! brackets, empty blocks) without pulling in a full Mermaid parser.

/// A lint warning attached to a source position.
#[derive(Debug, PartialEq, Eq)]
pub struct Warning {
    pub line: usize,
    pub column: usize,
    pub rule: &'static str,
    pub message: String,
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

/// Return true when the token is a recognized diagram type declaration.
pub fn is_diagram_type(token: &str) -> bool {
    DIAGRAM_TYPES.contains(&token.to_lowercase().as_str())
}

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
            column: 1,
            rule: "mermaid/empty-diagram",
            message: "empty diagram: no content inside the mermaid block".to_string(),
        });
        return warnings;
    };
    let token = first_text.split_whitespace().next().unwrap_or("");
    if !is_diagram_type(token) {
        let column = first_text.chars().take_while(|c| c.is_whitespace()).count() + 1;
        warnings.push(Warning {
            line: *first_line,
            column,
            rule: "mermaid/missing-diagram-type",
            message: "missing diagram type: no diagram type declaration found".to_string(),
        });
    }
    if let Some((line, column)) = bracket_imbalance(block) {
        warnings.push(Warning {
            line,
            column,
            rule: "mermaid/unbalanced-brackets",
            message: "unbalanced brackets in diagram".to_string(),
        });
    }
    warnings
}

/// Lint raw diagram text (a `.mmd` file or stdin) as a single block.
pub fn lint_raw(text: &str) -> Vec<Warning> {
    let block = Block {
        start_line: 1,
        lines: text
            .lines()
            .enumerate()
            .map(|(i, line)| (i + 1, line.to_string()))
            .collect(),
    };
    lint_block(&block)
}

/// Return the position of the offending bracket when brackets are
/// unbalanced, ignoring anything inside double quotes.
fn bracket_imbalance(block: &Block) -> Option<(usize, usize)> {
    let mut stack: Vec<(char, usize, usize)> = Vec::new();
    let mut in_quote = false;
    for (line_number, line) in &block.lines {
        for (byte_index, c) in line.char_indices() {
            if c == '"' {
                in_quote = !in_quote;
                continue;
            }
            if in_quote {
                continue;
            }
            let column = line[..byte_index].chars().count() + 1;
            match c {
                '(' | '[' | '{' => stack.push((c, *line_number, column)),
                ')' | ']' | '}' => {
                    let expected = match c {
                        ')' => '(',
                        ']' => '[',
                        '}' => '{',
                        _ => unreachable!(),
                    };
                    match stack.pop() {
                        Some((open, _, _)) if open == expected => {}
                        _ => return Some((*line_number, column)),
                    }
                }
                _ => {}
            }
        }
    }
    stack.last().map(|(_, line, column)| (*line, *column))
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
    fn recognizes_diagram_types_case_insensitively() {
        assert!(is_diagram_type("flowchart"));
        assert!(is_diagram_type("sequenceDiagram"));
        assert!(is_diagram_type("stateDiagram-v2"));
        assert!(!is_diagram_type("A"));
        assert!(!is_diagram_type(""));
    }

    #[test]
    fn accepts_known_diagram_types() {
        for (first, expect_warning) in [
            ("flowchart TD", false),
            ("graph TD", false),
            ("sequenceDiagram", false),
            ("stateDiagram-v2", false),
            ("sankey-beta", false),
            ("A --> B", true),
            ("this is not mermaid", true),
        ] {
            let warnings = lint_block(&block(1, &[first, "  A --> B"]));
            assert_eq!(
                warnings
                    .iter()
                    .any(|w| w.rule == "mermaid/missing-diagram-type"),
                expect_warning,
                "first line: {first}"
            );
        }
    }

    #[test]
    fn warns_on_missing_diagram_type_with_position() {
        let warnings = lint_block(&block(10, &["  A --> B"]));
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].line, 11);
        assert_eq!(warnings[0].column, 3);
        assert_eq!(warnings[0].rule, "mermaid/missing-diagram-type");
    }

    #[test]
    fn warns_on_empty_block() {
        let warnings = lint_block(&block(3, &[]));
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].line, 3);
        assert_eq!(warnings[0].rule, "mermaid/empty-diagram");
    }

    #[test]
    fn warns_on_unclosed_bracket_at_its_position() {
        let warnings = lint_block(&block(1, &["flowchart TD", "  A[unclosed"]));
        let warning = warnings
            .iter()
            .find(|w| w.rule == "mermaid/unbalanced-brackets")
            .unwrap();
        assert_eq!(warning.line, 3);
        assert_eq!(warning.column, 4);
    }

    #[test]
    fn warns_on_mismatched_closer_at_its_position() {
        let warnings = lint_block(&block(1, &["flowchart TD", "  A]"]));
        let warning = warnings
            .iter()
            .find(|w| w.rule == "mermaid/unbalanced-brackets")
            .unwrap();
        assert_eq!(warning.line, 3);
        assert_eq!(warning.column, 4);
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
    fn lint_raw_treats_whole_text_as_one_block() {
        let warnings = lint_raw("flowchart TD\n  A --> B\n");
        assert!(warnings.is_empty());
        let warnings = lint_raw("A --> B\n");
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].line, 1);
        assert_eq!(warnings[0].rule, "mermaid/missing-diagram-type");
    }
}
