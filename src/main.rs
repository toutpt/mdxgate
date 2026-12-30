mod mdcheck;
mod mermaid;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
mdxgate: deterministic Markdown and Mermaid checks

Usage: mdxgate <COMMAND>

Commands:
  md        Check Markdown files for broken relative links and box-art diagrams
  mermaid   Validate Mermaid diagrams in Markdown, .mmd/.mermaid files, or stdin
  help      Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
";

const MD_USAGE: &str = "\
Check Markdown files for broken relative links and box-art diagrams

Usage: mdxgate md check <PATH>...

Arguments:
  <PATH>...  Markdown files or directories (searched recursively for .md files,
             skipping hidden files and directories)

Options:
  -h, --help  Print help
";

const MERMAID_USAGE: &str = "\
Validate Mermaid diagrams in a Markdown file, a standalone diagram file,
or stdin

Usage: mdxgate mermaid validate [OPTIONS] [FILE]

Arguments:
  [FILE]  Markdown file containing mermaid code blocks, or a standalone
          diagram file (.mmd, .mermaid) linted as raw diagram text.
          Reads stdin when omitted: fenced mermaid blocks are linted when
          present, otherwise the input is treated as raw diagram text

Options:
      --strict   Exit 1 when any warning is reported
  -h, --help     Print help
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    match cmd {
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        "-V" | "--version" => {
            println!("mdxgate {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "md" => md_command(&args[1..]),
        "mermaid" => mermaid_command(&args[1..]),
        other => {
            eprintln!("error: unrecognized command '{other}'");
            eprint!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn md_command(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("-h") | Some("--help") => {
            print!("{MD_USAGE}");
            ExitCode::SUCCESS
        }
        Some("check") => md_check(&args[1..]),
        Some(other) => {
            eprintln!("error: unrecognized subcommand '{other}'");
            eprint!("{MD_USAGE}");
            ExitCode::from(2)
        }
        None => {
            eprint!("{MD_USAGE}");
            ExitCode::from(2)
        }
    }
}

fn md_check(args: &[String]) -> ExitCode {
    if args.is_empty() {
        eprintln!("error: at least one <PATH> is required");
        eprint!("{MD_USAGE}");
        return ExitCode::from(2);
    }
    let paths: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    let files = match mdcheck::collect_markdown_files(&paths) {
        Ok(files) => files,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut problems = 0usize;
    let mut files_with_problems = 0usize;
    for file in &files {
        match mdcheck::check_file(file) {
            Ok(found) => {
                if !found.is_empty() {
                    files_with_problems += 1;
                }
                for problem in found {
                    problems += 1;
                    println!(
                        "{}: line {}: {}",
                        problem.path.display(),
                        problem.line,
                        problem.message
                    );
                }
            }
            Err(e) => {
                eprintln!("error: {}: {e}", file.display());
                return ExitCode::FAILURE;
            }
        }
    }
    if problems > 0 {
        eprintln!("{problems} problem(s) in {files_with_problems} file(s)");
        ExitCode::FAILURE
    } else {
        eprintln!("{} markdown file(s) checked, no problems", files.len());
        ExitCode::SUCCESS
    }
}

fn mermaid_command(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("-h") | Some("--help") => {
            print!("{MERMAID_USAGE}");
            ExitCode::SUCCESS
        }
        Some("validate") => mermaid_validate(&args[1..]),
        Some(other) => {
            eprintln!("error: unrecognized subcommand '{other}'");
            eprint!("{MERMAID_USAGE}");
            ExitCode::from(2)
        }
        None => {
            eprint!("{MERMAID_USAGE}");
            ExitCode::from(2)
        }
    }
}

fn mermaid_validate(args: &[String]) -> ExitCode {
    let mut strict = false;
    let mut file: Option<PathBuf> = None;
    for arg in args {
        match arg.as_str() {
            "--strict" => strict = true,
            "-h" | "--help" => {
                print!("{MERMAID_USAGE}");
                return ExitCode::SUCCESS;
            }
            s if s.starts_with('-') && s != "-" => {
                eprintln!("error: unexpected argument '{s}'");
                eprint!("{MERMAID_USAGE}");
                return ExitCode::from(2);
            }
            s => {
                if file.is_some() {
                    eprintln!("error: at most one [FILE] is allowed");
                    eprint!("{MERMAID_USAGE}");
                    return ExitCode::from(2);
                }
                file = Some(PathBuf::from(s));
            }
        }
    }
    let (source_name, text) = match &file {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => (path.display().to_string(), text),
            Err(e) => {
                eprintln!("error: {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        },
        None => {
            use std::io::Read;
            let mut text = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut text) {
                eprintln!("error: failed to read stdin: {e}");
                return ExitCode::FAILURE;
            }
            ("stdin".to_string(), text)
        }
    };
    let raw_file = file
        .as_ref()
        .is_some_and(|path| mermaid::is_raw_mermaid_path(path));
    let blocks = if raw_file {
        Vec::new()
    } else {
        mermaid::extract_mermaid_blocks(&text)
    };
    // Stdin without any code fence is raw diagram text, not Markdown.
    let raw =
        raw_file || (file.is_none() && blocks.is_empty() && !mermaid::contains_code_fence(&text));
    let mut warnings: Vec<mermaid::Warning> = Vec::new();
    if raw {
        warnings.extend(mermaid::lint_raw(&text));
    } else {
        for block in &blocks {
            warnings.extend(mermaid::lint_block(block));
        }
    }
    println!("Validating Mermaid syntax in: {source_name}");
    println!("==========================================");
    println!();
    if !raw && blocks.is_empty() {
        println!("No mermaid blocks found");
        println!();
    }
    for warning in &warnings {
        println!("WARNING line {}: {}", warning.line, warning.message);
        if let Some(fix) = &warning.fix {
            println!("  Fix: {fix}");
        }
        println!();
    }
    println!("==========================================");
    if warnings.is_empty() {
        println!("No issues found");
        ExitCode::SUCCESS
    } else {
        println!("{} warning(s) found", warnings.len());
        if strict {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }
}
