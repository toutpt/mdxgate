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

#[test]
fn md_check_passes_on_clean_file() {
    let dir = TempDir::new();
    dir.write("guide.md", "# Guide\n");
    let readme = dir.write("readme.md", "# Readme\n\nsee [guide](./guide.md)\n");
    let output = mdxgate()
        .args(["md", "check"])
        .arg(&readme)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no problems"), "stderr: {stderr}");
}

#[test]
fn md_check_reports_broken_link_with_line_number() {
    let dir = TempDir::new();
    let readme = dir.write("readme.md", "# Readme\n\nsee [guide](./missing.md)\n");
    let output = mdxgate()
        .args(["md", "check"])
        .arg(&readme)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("line 3: broken link: ./missing.md"),
        "stdout: {stdout}"
    );
}

#[test]
fn md_check_reports_box_art() {
    let dir = TempDir::new();
    let readme = dir.write("readme.md", "# Readme\n\n+---+---+\n| a | b |\n+---+---+\n");
    let output = mdxgate()
        .args(["md", "check"])
        .arg(&readme)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("box-art diagram"), "stdout: {stdout}");
}

#[test]
fn md_check_skips_fenced_code_blocks() {
    let dir = TempDir::new();
    let readme = dir.write(
        "readme.md",
        "# Readme\n\n```md\n[broken](./missing.md)\n+---+\n```\n",
    );
    let output = mdxgate()
        .args(["md", "check"])
        .arg(&readme)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn md_check_skips_external_anchor_and_absolute_targets() {
    let dir = TempDir::new();
    let readme = dir.write(
        "readme.md",
        "# Readme\n\n[web](https://example.com) [mail](mailto:a@example.com) [anchor](#top) [abs](/x.md)\n",
    );
    let output = mdxgate()
        .args(["md", "check"])
        .arg(&readme)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn md_check_recurses_directories() {
    let dir = TempDir::new();
    dir.write("docs/guide.md", "# Guide\n\n[broken](./nope.md)\n");
    let output = mdxgate()
        .args(["md", "check"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("guide.md: line 3: broken link: ./nope.md"),
        "stdout: {stdout}"
    );
}

#[test]
fn md_check_skips_hidden_directories() {
    let dir = TempDir::new();
    dir.write(".hidden/bad.md", "# Bad\n\n[broken](./nope.md)\n");
    let output = mdxgate()
        .args(["md", "check"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn md_check_fails_on_missing_path() {
    let dir = TempDir::new();
    let output = mdxgate()
        .args(["md", "check"])
        .arg(dir.path().join("nope"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn md_check_requires_a_path() {
    let output = mdxgate().args(["md", "check"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn mermaid_validate_accepts_valid_diagram() {
    let dir = TempDir::new();
    let doc = dir.write(
        "doc.md",
        "# Doc\n\n```mermaid\nflowchart TD\n  A --> B\n```\n",
    );
    let output = mdxgate()
        .args(["mermaid", "validate"])
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("No issues found"), "stdout: {stdout}");
}

#[test]
fn mermaid_validate_warns_on_missing_diagram_type() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "# Doc\n\n```mermaid\nA --> B\n```\n");
    let output = mdxgate()
        .args(["mermaid", "validate"])
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("WARNING line 4: missing diagram type"),
        "stdout: {stdout}"
    );

    let strict = mdxgate()
        .args(["mermaid", "validate", "--strict"])
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(strict.status.code(), Some(1));
}

#[test]
fn mermaid_validate_warns_on_unbalanced_brackets() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "```mermaid\nflowchart TD\n  A[unclosed\n```\n");
    let output = mdxgate()
        .args(["mermaid", "validate"])
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("unbalanced brackets"), "stdout: {stdout}");
}

#[test]
fn mermaid_validate_reads_stdin() {
    let mut child = mdxgate()
        .args(["mermaid", "validate"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"```mermaid\ngraph TD\n  A --> B\n```\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("in: stdin"), "stdout: {stdout}");
    assert!(stdout.contains("No issues found"), "stdout: {stdout}");
}

#[test]
fn mermaid_validate_ignores_non_mermaid_blocks() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "```rust\nfn f() { let x = [1]; }\n```\n");
    let output = mdxgate()
        .args(["mermaid", "validate"])
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("No mermaid blocks found"),
        "stdout: {stdout}"
    );
}

#[test]
fn mermaid_validate_accepts_mmd_file() {
    let dir = TempDir::new();
    let diagram = dir.write("diagram.mmd", "flowchart TD\n  A --> B\n");
    let output = mdxgate()
        .args(["mermaid", "validate"])
        .arg(&diagram)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("No issues found"), "stdout: {stdout}");
}

#[test]
fn mermaid_validate_accepts_mermaid_extension() {
    let dir = TempDir::new();
    let diagram = dir.write("diagram.mermaid", "sequenceDiagram\n  A->>B: hi\n");
    let output = mdxgate()
        .args(["mermaid", "validate", "--strict"])
        .arg(&diagram)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn mermaid_validate_warns_on_mmd_file_missing_diagram_type() {
    let dir = TempDir::new();
    let diagram = dir.write("diagram.mmd", "A --> B\n");
    let output = mdxgate()
        .args(["mermaid", "validate"])
        .arg(&diagram)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("WARNING line 1: missing diagram type"),
        "stdout: {stdout}"
    );

    let strict = mdxgate()
        .args(["mermaid", "validate", "--strict"])
        .arg(&diagram)
        .output()
        .unwrap();
    assert_eq!(strict.status.code(), Some(1));
}

#[test]
fn mermaid_validate_lints_raw_stdin() {
    let mut child = mdxgate()
        .args(["mermaid", "validate", "--strict"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"flowchart TD\n  A --> B\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("No issues found"), "stdout: {stdout}");
}

#[test]
fn mermaid_validate_warns_on_raw_stdin_missing_diagram_type() {
    let mut child = mdxgate()
        .args(["mermaid", "validate", "--strict"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"A --> B\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("WARNING line 1: missing diagram type"),
        "stdout: {stdout}"
    );
}

#[test]
fn mermaid_validate_stdin_with_other_fences_reports_no_mermaid_blocks() {
    let mut child = mdxgate()
        .args(["mermaid", "validate"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"```rust\nfn f() {}\n```\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("No mermaid blocks found"),
        "stdout: {stdout}"
    );
}

#[test]
fn unknown_command_exits_with_usage_error() {
    let output = mdxgate().arg("nope").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn no_arguments_exits_with_usage_error() {
    let output = mdxgate().output().unwrap();
    assert_eq!(output.status.code(), Some(2));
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
