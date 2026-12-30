mod lint;

pub use lint::{lint_block, lint_raw};

#[derive(Debug, PartialEq, Eq)]
pub struct Warning {
    pub line: usize,
    pub column: usize,
    pub rule: &'static str,
    pub message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub start_line: usize,
    pub lines: Vec<(usize, String)>,
}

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

pub fn is_diagram_type(token: &str) -> bool {
    DIAGRAM_TYPES.contains(&token.to_lowercase().as_str())
}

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
}
