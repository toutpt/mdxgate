use super::{is_diagram_type, Block, Warning};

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
