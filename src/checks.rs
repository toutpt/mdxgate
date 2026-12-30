use std::path::{Path, PathBuf};

use crate::glob;
use crate::mdcheck;
use crate::mermaid;
use crate::report::{Finding, Severity};

#[derive(PartialEq, Eq)]
enum InputKind {
    Markdown,
    Mermaid,
}

pub fn is_ignored(path: &Path, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return false;
    }
    let given = path.to_string_lossy().to_string();
    let stripped = given.strip_prefix("./").unwrap_or(&given).to_string();
    let mut candidates = vec![given, stripped];
    if let Ok(cwd) = std::env::current_dir() {
        if let Ok(relative) = path.strip_prefix(cwd) {
            candidates.push(relative.to_string_lossy().to_string());
        }
    }
    patterns
        .iter()
        .any(|pattern| candidates.iter().any(|c| glob::is_match(pattern, c)))
}

pub fn check_file(
    path: &Path,
    findings: &mut Vec<Finding>,
    checked: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    checked.push(path.to_path_buf());
    if is_raw_diagram_path(path) {
        push_mermaid_warnings(path, mermaid::lint_raw(&text), findings);
    } else {
        check_markdown(path, &text, findings);
    }
    Ok(())
}

fn is_raw_diagram_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mmd") || ext.eq_ignore_ascii_case("mermaid"))
}

pub fn check_stdin(path: &Path, text: &str, findings: &mut Vec<Finding>) {
    match sniff(text) {
        InputKind::Markdown => check_markdown(path, text, findings),
        InputKind::Mermaid => push_mermaid_warnings(path, mermaid::lint_raw(text), findings),
    }
}

fn sniff(text: &str) -> InputKind {
    if !mermaid::extract_mermaid_blocks(text).is_empty() {
        return InputKind::Markdown;
    }
    if let Some(line) = text.lines().find(|l| !l.trim().is_empty()) {
        let token = line.split_whitespace().next().unwrap_or("");
        if mermaid::is_diagram_type(token) {
            return InputKind::Mermaid;
        }
    }
    if text.contains("-->") {
        return InputKind::Mermaid;
    }
    InputKind::Markdown
}

fn check_markdown(path: &Path, text: &str, findings: &mut Vec<Finding>) {
    for problem in mdcheck::check_source(path, text) {
        findings.push(Finding {
            path: problem.path,
            line: problem.line,
            column: problem.column,
            severity: Severity::Error,
            rule: problem.rule,
            message: problem.message,
        });
    }
    for block in mermaid::extract_mermaid_blocks(text) {
        push_mermaid_warnings(path, mermaid::lint_block(&block), findings);
    }
}

fn push_mermaid_warnings(
    path: &Path,
    warnings: Vec<mermaid::Warning>,
    findings: &mut Vec<Finding>,
) {
    for warning in warnings {
        findings.push(Finding {
            path: path.to_path_buf(),
            line: warning.line,
            column: warning.column,
            severity: Severity::Warning,
            rule: warning.rule,
            message: warning.message,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_diagram_extensions_are_case_insensitive() {
        for name in ["d.mmd", "d.MMD", "d.mermaid", "d.Mermaid", "d.MERMAID"] {
            assert!(is_raw_diagram_path(Path::new(name)), "file: {name}");
        }
        for name in ["d.md", "d.MD", "d.txt", "d", "d.mmd.bak"] {
            assert!(!is_raw_diagram_path(Path::new(name)), "file: {name}");
        }
    }
}
