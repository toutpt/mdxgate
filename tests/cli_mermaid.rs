mod common;

use common::*;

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
fn mermaid_extensions_are_case_insensitive() {
    let dir = TempDir::new();
    for name in ["diagram.MMD", "diagram.mermaid", "diagram.Mermaid"] {
        let diagram = dir.write(name, "A --> B\n");
        let output = mdxgate().arg(&diagram).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "file: {name}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("mermaid/missing-diagram-type"),
            "file: {name}, stdout: {stdout}"
        );
    }
}

#[test]
fn recursion_discovers_mermaid_extension_files() {
    let dir = TempDir::new();
    dir.write("docs/diagram.mermaid", "A --> B\n");
    let output = mdxgate().arg(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("diagram.mermaid"), "stdout: {stdout}");
    assert!(
        stdout.contains("mermaid/missing-diagram-type"),
        "stdout: {stdout}"
    );
}
