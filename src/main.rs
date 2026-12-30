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
             Directories are searched recursively for .md and .mmd files,
             skipping hidden files and directories. Markdown files get link,
             box-art, and mermaid block checks; .mmd files get mermaid checks.
             Use - to read from stdin (the content type is sniffed).

Options:
      --report            Print findings but always exit 0
      --max-warnings <N>  Exit 1 when warnings exceed N (default: no limit)
  -h, --help              Print help
  -V, --version           Print version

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
    let mut report = false;
    let mut max_warnings: Option<usize> = None;
    let mut paths: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("mdxgate {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--report" => report = true,
            "--max-warnings" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: --max-warnings requires a value");
                    eprint!("{USAGE}");
                    return ExitCode::from(2);
                }
                match args[i].parse::<usize>() {
                    Ok(n) => max_warnings = Some(n),
                    Err(_) => {
                        eprintln!("error: invalid --max-warnings value '{}'", args[i]);
                        eprint!("{USAGE}");
                        return ExitCode::from(2);
                    }
                }
            }
            s if s.starts_with("--max-warnings=") => {
                match s["--max-warnings=".len()..].parse::<usize>() {
                    Ok(n) => max_warnings = Some(n),
                    Err(_) => {
                        eprintln!("error: invalid --max-warnings value '{s}'");
                        eprint!("{USAGE}");
                        return ExitCode::from(2);
                    }
                }
            }
            "-" => paths.push(arg.to_string()),
            s if s.starts_with('-') => {
                eprintln!("error: unexpected argument '{s}'");
                eprint!("{USAGE}");
                return ExitCode::from(2);
            }
            s => paths.push(s.to_string()),
        }
        i += 1;
    }
    if paths.is_empty() {
        paths.push(".".to_string());
    }
    run(&paths, report, max_warnings)
}

fn run(paths: &[String], report: bool, max_warnings: Option<usize>) -> ExitCode {
    let mut findings: Vec<Finding> = Vec::new();
    for path in paths {
        if path == "-" {
            let mut text = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut text) {
                eprintln!("error: failed to read stdin: {e}");
                return ExitCode::FAILURE;
            }
            check_stdin(&text, &mut findings);
            continue;
        }
        let path = Path::new(path);
        if path.is_dir() {
            match mdcheck::collect_files(path) {
                Ok(files) => {
                    for file in files {
                        if let Err(e) = check_file(&file, &mut findings) {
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
            if let Err(e) = check_file(path, &mut findings) {
                eprintln!("error: {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        } else {
            eprintln!("error: {} is not a file or directory", path.display());
            return ExitCode::FAILURE;
        }
    }
    findings.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
    print_findings(&findings);
    if report {
        return ExitCode::SUCCESS;
    }
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    if errors > 0 {
        return ExitCode::FAILURE;
    }
    if let Some(max) = max_warnings {
        let warnings = findings.len() - errors;
        if warnings > max {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn check_file(path: &Path, findings: &mut Vec<Finding>) -> std::io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let is_raw_diagram = path
        .extension()
        .is_some_and(|ext| ext == "mmd" || ext == "mermaid");
    if is_raw_diagram {
        push_mermaid_warnings(path, mermaid::lint_raw(&text), findings);
    } else {
        check_markdown(path, &text, findings);
    }
    Ok(())
}

fn check_stdin(text: &str, findings: &mut Vec<Finding>) {
    let path = Path::new("stdin");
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

fn print_findings(findings: &[Finding]) {
    let mut current: Option<&Path> = None;
    for finding in findings {
        if current != Some(finding.path.as_path()) {
            println!("{}", display_path(&finding.path));
            current = Some(finding.path.as_path());
        }
        println!(
            "  {}:{}  {:<7}  {}  {}",
            finding.line,
            finding.column,
            finding.severity.as_str(),
            finding.message,
            finding.rule
        );
    }
    if !findings.is_empty() {
        let errors = findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count();
        let warnings = findings.len() - errors;
        println!();
        println!(
            "{} problem(s) ({} error(s), {} warning(s))",
            findings.len(),
            errors,
            warnings
        );
    }
}
