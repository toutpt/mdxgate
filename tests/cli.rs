use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("mdxgate-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, content).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mdxgate() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mdxgate"))
}

fn run_with_stdin(args: &[&str], input: &str) -> std::process::Output {
    let mut child = mdxgate()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn reports_broken_link_as_error_with_position() {
    let dir = TempDir::new();
    let readme = dir.write("readme.md", "# Readme\n\nsee [guide](./missing.md)\n");
    let output = mdxgate().arg(&readme).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("  3:5  error    broken link: ./missing.md  md/broken-link"),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("1 problem(s) (1 error(s), 0 warning(s))"),
        "stdout: {stdout}"
    );
}

#[test]
fn reports_box_art_as_error_with_position() {
    let dir = TempDir::new();
    let readme = dir.write("readme.md", "# Readme\n\n+---+---+\n| a | b |\n+---+---+\n");
    let output = mdxgate().arg(&readme).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout
            .contains("  3:1  error    box-art diagram: use a mermaid diagram instead  md/box-art"),
        "stdout: {stdout}"
    );
}

#[test]
fn mermaid_warnings_do_not_fail_by_default() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "# Doc\n\n```mermaid\nA --> B\n```\n");
    let output = mdxgate().arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(
            "  4:1  warning  missing diagram type: no diagram type declaration found  mermaid/missing-diagram-type"
        ),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("1 problem(s) (0 error(s), 1 warning(s))"),
        "stdout: {stdout}"
    );
}

#[test]
fn max_warnings_zero_fails_on_warnings() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "```mermaid\nA --> B\n```\n");
    for args in [vec!["--max-warnings", "0"], vec!["--max-warnings=0"]] {
        let output = mdxgate().args(&args).arg(&doc).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "args: {args:?}");
    }
    let output = mdxgate()
        .args(["--max-warnings", "5"])
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn report_prints_findings_but_never_fails() {
    let dir = TempDir::new();
    let readme = dir.write("readme.md", "[bad](./nope.md)\n");
    let output = mdxgate().arg("--report").arg(&readme).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("md/broken-link"), "stdout: {stdout}");
}

#[test]
fn clean_run_is_silent() {
    let dir = TempDir::new();
    dir.write("guide.md", "# Guide\n");
    let readme = dir.write(
        "readme.md",
        "# Readme\n\nsee [guide](./guide.md)\n\n```mermaid\nflowchart TD\n  A --> B\n```\n",
    );
    let output = mdxgate().arg(&readme).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty(), "stdout was not empty");
}

#[test]
fn default_path_is_current_directory() {
    let dir = TempDir::new();
    dir.write("readme.md", "[bad](./nope.md)\n");
    let output = mdxgate().current_dir(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("readme.md\n"), "stdout: {stdout}");
}

#[test]
fn recurses_directories_and_skips_hidden_entries() {
    let dir = TempDir::new();
    dir.write("docs/guide.md", "[bad](./nope.md)\n");
    dir.write(".hidden/bad.md", "[bad](./nope.md)\n");
    let output = mdxgate().arg(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("guide.md"), "stdout: {stdout}");
    assert!(!stdout.contains(".hidden"), "stdout: {stdout}");
}

#[test]
fn mmd_files_are_linted_as_raw_diagrams() {
    let dir = TempDir::new();
    let good = dir.write("good.mmd", "flowchart TD\n  A --> B\n");
    let output = mdxgate().arg(&good).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());

    let bad = dir.write("bad.mmd", "A --> B\n");
    let output = mdxgate().arg(&bad).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("  1:1  warning  missing diagram type"),
        "stdout: {stdout}"
    );
}

#[test]
fn unbalanced_brackets_report_the_offending_position() {
    let dir = TempDir::new();
    let doc = dir.write(
        "doc.md",
        "# Doc\n\n```mermaid\nflowchart TD\n  A[unclosed\n```\n",
    );
    let output = mdxgate().arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(
            "  5:4  warning  unbalanced brackets in diagram  mermaid/unbalanced-brackets"
        ),
        "stdout: {stdout}"
    );
}

#[test]
fn findings_are_grouped_by_file_and_sorted() {
    let dir = TempDir::new();
    let a = dir.write("a.md", "[bad](./nope.md)\n");
    let b = dir.write("b.md", "+---+\n[bad](./nope.md)\n");
    let output = mdxgate().arg(&b).arg(&a).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let a_pos = stdout.find("a.md").unwrap();
    let b_pos = stdout.find("b.md").unwrap();
    assert!(a_pos < b_pos, "stdout: {stdout}");
    assert!(
        stdout.contains("3 problem(s) (3 error(s), 0 warning(s))"),
        "stdout: {stdout}"
    );
}

#[test]
fn stdin_sniffs_markdown_with_fences() {
    let output = run_with_stdin(&["-"], "# T\n\n```mermaid\ngraph TD\n  A --> B\n```\n");
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());

    let output = run_with_stdin(&["-"], "# T\n\n[bad](./nope.md)\n");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("stdin\n"), "stdout: {stdout}");
    assert!(stdout.contains("md/broken-link"), "stdout: {stdout}");
}

#[test]
fn stdin_sniffs_raw_diagrams() {
    let output = run_with_stdin(&["-"], "flowchart TD\n  A[unclosed\n");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("mermaid/unbalanced-brackets"),
        "stdout: {stdout}"
    );

    let output = run_with_stdin(&["-"], "A --> B\n");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("mermaid/missing-diagram-type"),
        "stdout: {stdout}"
    );
}

#[test]
fn missing_path_fails() {
    let dir = TempDir::new();
    let output = mdxgate().arg(dir.path().join("nope")).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn usage_errors_exit_with_code_2() {
    for args in [
        vec!["--nope"],
        vec!["--max-warnings"],
        vec!["--max-warnings", "abc"],
        vec!["--max-warnings=abc"],
    ] {
        let output = mdxgate().args(&args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    }
}

#[test]
fn help_and_version_succeed() {
    let help = mdxgate().arg("--help").output().unwrap();
    assert_eq!(help.status.code(), Some(0));
    let version = mdxgate().arg("--version").output().unwrap();
    assert_eq!(version.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&version.stdout);
    assert!(stdout.contains("mdxgate 0.1.0"), "stdout: {stdout}");
}
