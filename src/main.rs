mod checks;
mod collect;
mod gitignore;
mod glob;
mod mdcheck;
mod mermaid;
mod report;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use report::{Finding, Format, Severity};

const USAGE: &str = "\
mdxgate: deterministic Markdown and Mermaid checks

Usage: mdxgate [OPTIONS] [PATH]...

Arguments:
  [PATH]...  Files or directories to check. Defaults to the current directory.
             Directories are searched recursively for .md, .mmd, and .mermaid
             files (case-insensitive), skipping hidden files and directories
             and paths matched by .gitignore files.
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(Some(options)) => run(&options),
        Ok(None) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}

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
        checks::check_stdin(&path, &text, &mut findings);
    }
    let mut paths = options.paths.clone();
    if paths.is_empty() && !options.stdin {
        paths.push(".".to_string());
    }
    for path in &paths {
        let path = Path::new(path);
        if path.is_dir() {
            match collect::collect_files(path) {
                Ok(files) => {
                    for file in files {
                        if checks::is_ignored(&file, &options.ignore_patterns) {
                            continue;
                        }
                        if let Err(e) = checks::check_file(&file, &mut findings, &mut checked) {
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
            if checks::is_ignored(path, &options.ignore_patterns) {
                continue;
            }
            if let Err(e) = checks::check_file(path, &mut findings, &mut checked) {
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
    let output = report::render(&findings, &checked, options.format);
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
