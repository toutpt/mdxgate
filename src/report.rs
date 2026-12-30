use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }

    fn capitalized(self) -> &'static str {
        match self {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
        }
    }

    fn number(self) -> u8 {
        match self {
            Severity::Error => 2,
            Severity::Warning => 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Stylish,
    Json,
    Unix,
}

pub struct Finding {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub severity: Severity,
    pub rule: &'static str,
    pub message: String,
}

fn display_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    s.strip_prefix("./").unwrap_or(&s).to_string()
}

pub fn render(findings: &[Finding], checked: &[PathBuf], format: Format) -> String {
    match format {
        Format::Stylish => render_stylish(findings),
        Format::Unix => render_unix(findings),
        Format::Json => render_json(findings, checked),
    }
}

fn render_stylish(findings: &[Finding]) -> String {
    let mut out = String::new();
    let mut current: Option<&Path> = None;
    for finding in findings {
        if current != Some(finding.path.as_path()) {
            out.push_str(&display_path(&finding.path));
            out.push('\n');
            current = Some(finding.path.as_path());
        }
        out.push_str(&format!(
            "  {}:{}  {:<7}  {}  {}\n",
            finding.line,
            finding.column,
            finding.severity.as_str(),
            finding.message,
            finding.rule
        ));
    }
    if !findings.is_empty() {
        let errors = findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count();
        let warnings = findings.len() - errors;
        out.push('\n');
        out.push_str(&format!(
            "{} problem(s) ({} error(s), {} warning(s))\n",
            findings.len(),
            errors,
            warnings
        ));
    }
    out
}

fn render_unix(findings: &[Finding]) -> String {
    let mut out = String::new();
    for finding in findings {
        out.push_str(&format!(
            "{}:{}:{}: {} [{}/{}]\n",
            display_path(&finding.path),
            finding.line,
            finding.column,
            finding.message,
            finding.severity.capitalized(),
            finding.rule
        ));
    }
    out
}

fn render_json(findings: &[Finding], checked: &[PathBuf]) -> String {
    let mut out = String::from("[\n");
    for (index, file) in checked.iter().enumerate() {
        let file_findings: Vec<&Finding> = findings.iter().filter(|f| f.path == *file).collect();
        let errors = file_findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count();
        let warnings = file_findings.len() - errors;
        out.push_str("  {\n");
        out.push_str(&format!(
            "    \"filePath\": \"{}\",\n",
            json_escape(&display_path(file))
        ));
        out.push_str("    \"messages\": [");
        if file_findings.is_empty() {
            out.push_str("],\n");
        } else {
            out.push('\n');
            for (i, finding) in file_findings.iter().enumerate() {
                out.push_str("      {\n");
                out.push_str(&format!(
                    "        \"ruleId\": \"{}\",\n",
                    json_escape(finding.rule)
                ));
                out.push_str(&format!(
                    "        \"severity\": {},\n",
                    finding.severity.number()
                ));
                out.push_str(&format!(
                    "        \"message\": \"{}\",\n",
                    json_escape(&finding.message)
                ));
                out.push_str(&format!("        \"line\": {},\n", finding.line));
                out.push_str(&format!("        \"column\": {}\n", finding.column));
                out.push_str("      }");
                if i + 1 < file_findings.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str("    ],\n");
        }
        out.push_str(&format!("    \"errorCount\": {errors},\n"));
        out.push_str(&format!("    \"warningCount\": {warnings}\n"));
        out.push_str("  }");
        if index + 1 < checked.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("]\n");
    out
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(
        path: &str,
        line: usize,
        column: usize,
        severity: Severity,
        rule: &'static str,
    ) -> Finding {
        Finding {
            path: PathBuf::from(path),
            line,
            column,
            severity,
            rule,
            message: "some message".to_string(),
        }
    }

    #[test]
    fn json_escape_handles_special_characters() {
        assert_eq!(json_escape("a\"b\\c\nd\te"), "a\\\"b\\\\c\\nd\\te");
        assert_eq!(json_escape("plain"), "plain");
    }

    #[test]
    fn render_stylish_groups_and_summarizes() {
        let findings = vec![
            finding("a.md", 3, 5, Severity::Error, "md/broken-link"),
            finding("a.md", 9, 1, Severity::Warning, "mermaid/empty-diagram"),
        ];
        let out = render_stylish(&findings);
        assert!(out.starts_with("a.md\n  3:5  error    some message  md/broken-link\n"));
        assert!(out.contains("  9:1  warning  some message  mermaid/empty-diagram\n"));
        assert!(out.ends_with("2 problem(s) (1 error(s), 1 warning(s))\n"));
        assert!(render_stylish(&[]).is_empty());
    }

    #[test]
    fn render_unix_one_line_per_finding() {
        let findings = vec![finding("a.md", 3, 5, Severity::Error, "md/broken-link")];
        assert_eq!(
            render_unix(&findings),
            "a.md:3:5: some message [Error/md/broken-link]\n"
        );
    }

    #[test]
    fn render_json_includes_clean_files() {
        let findings = vec![finding("a.md", 3, 5, Severity::Error, "md/broken-link")];
        let checked = vec![PathBuf::from("a.md"), PathBuf::from("b.md")];
        let out = render_json(&findings, &checked);
        assert!(out.contains("\"filePath\": \"a.md\""));
        assert!(out.contains("\"filePath\": \"b.md\""));
        assert!(out.contains("\"ruleId\": \"md/broken-link\""));
        assert!(out.contains("\"severity\": 2"));
        assert!(out.contains("\"errorCount\": 1"));
        assert!(out.contains("\"warningCount\": 0"));
        assert!(out.contains("\"messages\": []"));
    }

    #[test]
    fn render_json_uses_warning_severity_one() {
        let findings = vec![finding(
            "a.md",
            1,
            1,
            Severity::Warning,
            "mermaid/empty-diagram",
        )];
        let checked = vec![PathBuf::from("a.md")];
        let out = render_json(&findings, &checked);
        assert!(out.contains("\"severity\": 1"));
        assert!(out.contains("\"warningCount\": 1"));
    }
}
