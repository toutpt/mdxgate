mod glob;
mod mdcheck;
mod mermaid;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
mdxgate: deterministic Markdown and Mermaid checks

Usage: mdxgate [OPTIONS] [PATH]...

Arguments:
  [PATH]...  Files or directories to check. Defaults to the current directory.
             Directories are searched recursively for .md, .mmd, and .mermaid
             files (case-insensitive), skipping hidden files and directories.
             Markdown files get link, box-art, and mermaid block checks;
             .mmd/.mermaid files get raw mermaid checks.

Options:
      --format <FORMAT>        Output format: stylish, json, unix [default: stylish]
  -f <FORMAT>                  Alias for --format
      --output-file <PATH>     Write the report to a file instead of stdout
  -o <PATH>                    Alias for --output-file
      --quiet                  Report errors only
      --stdin                  Read from stdin (alias: -)
      --stdin-filename <PATH>  Name the stdin input, used for display and
                               resolving relative links
      --ignore-pattern <GLOB>  Skip files matching the glob (repeatable);
                               * and ? match within a segment, ** across segments
      --max-warnings <N>       Exit 1 when warnings exceed N (default: no limit)
      --report                 Print findings but always exit 0
  -h, --help                   Print help
  -V, --version                Print version

Exit codes:
  0  no errors, warnings within --max-warnings, or --report
  1  errors found, too many warnings, or an I/O error
  2  usage error
";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Severity {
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

    /// ESLint convention: 2 is error, 1 is warning.
    fn number(self) -> u8 {
        match self {
            Severity::Error => 2,
            Severity::Warning => 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Stylish,
    Json,
    Unix,
}

struct Options {
    report: bool,
    quiet: bool,
    max_warnings: Option<usize>,
    format: Format,
    output_file: Option<PathBuf>,
    stdin: bool,
    stdin_filename: Option<String>,
    ignore_patterns: Vec<String>,
    paths: Vec<String>,
}

struct Finding {
    path: PathBuf,
    line: usize,
    column: usize,
    severity: Severity,
    rule: &'static str,
    message: String,
}

#[derive(PartialEq, Eq)]
enum InputKind {
    Markdown,
    Mermaid,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(Some(options)) => run(&options),
        Ok(None) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}

/// Parse arguments. Ok(None) means help or version was printed.
fn parse_args(args: &[String]) -> Result<Option<Options>, ExitCode> {
    let mut options = Options {
        report: false,
        quiet: false,
        max_warnings: None,
        format: Format::Stylish,
        output_file: None,
        stdin: false,
        stdin_filename: None,
        ignore_patterns: Vec::new(),
        paths: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
            _ => (arg, None),
        };
        match flag {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("mdxgate {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--report" => options.report = true,
            "--quiet" => options.quiet = true,
            "--stdin" | "-" => options.stdin = true,
            "--format" | "-f" => {
                let value = flag_value(args, &mut i, inline, flag)?;
                options.format = parse_format(&value)?;
            }
            "--output-file" | "-o" => {
                let value = flag_value(args, &mut i, inline, flag)?;
                options.output_file = Some(PathBuf::from(value));
            }
            "--stdin-filename" => {
                let value = flag_value(args, &mut i, inline, flag)?;
                options.stdin_filename = Some(value);
            }
            "--ignore-pattern" => {
                let value = flag_value(args, &mut i, inline, flag)?;
                options.ignore_patterns.push(value);
            }
            "--max-warnings" => {
                let value = flag_value(args, &mut i, inline, flag)?;
                options.max_warnings = Some(parse_count(&value)?);
            }
            s if s.starts_with('-') => {
                eprintln!("error: unexpected argument '{s}'");
                eprint!("{USAGE}");
                return Err(ExitCode::from(2));
            }
            s => options.paths.push(s.to_string()),
        }
        i += 1;
    }
    Ok(Some(options))
}

fn flag_value(
    args: &[String],
    i: &mut usize,
    inline: Option<String>,
    flag: &str,
) -> Result<String, ExitCode> {
    if let Some(value) = inline {
        return Ok(value);
    }
    *i += 1;
    if *i >= args.len() {
        eprintln!("error: {flag} requires a value");
        eprint!("{USAGE}");
        return Err(ExitCode::from(2));
    }
    Ok(args[*i].clone())
}

fn parse_format(value: &str) -> Result<Format, ExitCode> {
    match value {
        "stylish" => Ok(Format::Stylish),
        "json" => Ok(Format::Json),
        "unix" => Ok(Format::Unix),
        other => {
            eprintln!("error: unknown format '{other}' (expected stylish, json, or unix)");
            eprint!("{USAGE}");
            Err(ExitCode::from(2))
        }
    }
}

fn parse_count(value: &str) -> Result<usize, ExitCode> {
    match value.parse::<usize>() {
        Ok(n) => Ok(n),
        Err(_) => {
            eprintln!("error: invalid --max-warnings value '{value}'");
            eprint!("{USAGE}");
            Err(ExitCode::from(2))
        }
    }
}

fn run(options: &Options) -> ExitCode {
    let mut findings: Vec<Finding> = Vec::new();
    let mut checked: Vec<PathBuf> = Vec::new();
    if options.stdin {
        let mut text = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut text) {
            eprintln!("error: failed to read stdin: {e}");
            return ExitCode::FAILURE;
        }
        let name = options
            .stdin_filename
            .clone()
            .unwrap_or_else(|| "stdin".to_string());
        let path = PathBuf::from(name);
        checked.push(path.clone());
        check_stdin(&path, &text, &mut findings);
    }
    let mut paths = options.paths.clone();
    if paths.is_empty() && !options.stdin {
        paths.push(".".to_string());
    }
    for path in &paths {
        let path = Path::new(path);
        if path.is_dir() {
            match mdcheck::collect_files(path) {
                Ok(files) => {
                    for file in files {
                        if is_ignored(&file, &options.ignore_patterns) {
                            continue;
                        }
                        if let Err(e) = check_file(&file, &mut findings, &mut checked) {
                            eprintln!("error: {}: {e}", file.display());
                            return ExitCode::FAILURE;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {}: {e}", path.display());
                    return ExitCode::FAILURE;
                }
            }
        } else if path.is_file() {
            if is_ignored(path, &options.ignore_patterns) {
                continue;
            }
            if let Err(e) = check_file(path, &mut findings, &mut checked) {
                eprintln!("error: {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        } else {
            eprintln!("error: {} is not a file or directory", path.display());
            return ExitCode::FAILURE;
        }
    }
    if options.quiet {
        findings.retain(|f| f.severity == Severity::Error);
    }
    findings.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
    checked.sort();
    checked.dedup();
    let output = render(&findings, &checked, options.format);
    match &options.output_file {
        Some(path) => {
            if let Err(e) = std::fs::write(path, &output) {
                eprintln!("error: {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
        None => print!("{output}"),
    }
    if options.report {
        return ExitCode::SUCCESS;
    }
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    if errors > 0 {
        return ExitCode::FAILURE;
    }
    if let Some(max) = options.max_warnings {
        let warnings = findings.len() - errors;
        if warnings > max {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn is_ignored(path: &Path, patterns: &[String]) -> bool {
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

fn check_file(
    path: &Path,
    findings: &mut Vec<Finding>,
    checked: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    checked.push(path.to_path_buf());
    let is_raw_diagram = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mmd") || ext.eq_ignore_ascii_case("mermaid"));
    if is_raw_diagram {
        push_mermaid_warnings(path, mermaid::lint_raw(&text), findings);
    } else {
        check_markdown(path, &text, findings);
    }
    Ok(())
}

fn check_stdin(path: &Path, text: &str, findings: &mut Vec<Finding>) {
    match sniff(text) {
        InputKind::Markdown => check_markdown(path, text, findings),
        InputKind::Mermaid => push_mermaid_warnings(path, mermaid::lint_raw(text), findings),
    }
}

/// Sniff the content type of stdin: input with a mermaid code fence is
/// Markdown, input starting with a known diagram declaration or containing
/// an arrow is a raw diagram, anything else is Markdown.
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

fn display_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    s.strip_prefix("./").unwrap_or(&s).to_string()
}

fn render(findings: &[Finding], checked: &[PathBuf], format: Format) -> String {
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

/// Render the ESLint JSON shape: an array of per-file results, including
/// clean files, with severity 2 for errors and 1 for warnings.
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
