mod common;

use common::*;
use std::fs;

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
fn format_json_outputs_eslint_shaped_report() {
    let dir = TempDir::new();
    dir.write("clean.md", "# Clean\n");
    dir.write("bad.md", "[bad](./nope.md)\n");
    let output = mdxgate()
        .args(["--format", "json"])
        .arg(".")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\"filePath\": \"bad.md\""),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("\"filePath\": \"clean.md\""),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("\"ruleId\": \"md/broken-link\""),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("\"severity\": 2"), "stdout: {stdout}");
    assert!(stdout.contains("\"line\": 1"), "stdout: {stdout}");
    assert!(stdout.contains("\"errorCount\": 1"), "stdout: {stdout}");
    assert!(stdout.contains("\"messages\": []"), "stdout: {stdout}");
}

#[test]
fn format_json_flag_and_alias_work() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "[bad](./nope.md)\n");
    for args in [vec!["--format=json"], vec!["-f", "json"]] {
        let output = mdxgate().args(&args).arg(&doc).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "args: {args:?}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.starts_with("[\n"), "stdout: {stdout}");
    }
}

#[test]
fn format_unix_outputs_one_line_per_finding() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "# T\n\n[bad](./nope.md)\n");
    let output = mdxgate()
        .args(["--format", "unix"])
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(":3:1: broken link: ./nope.md [Error/md/broken-link]"),
        "stdout: {stdout}"
    );
}

#[test]
fn unknown_format_is_a_usage_error() {
    let output = mdxgate().args(["--format", "xml"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn quiet_reports_errors_only() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "[bad](./nope.md)\n\n```mermaid\nA --> B\n```\n");
    let output = mdxgate().arg("--quiet").arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("md/broken-link"), "stdout: {stdout}");
    assert!(
        !stdout.contains("mermaid/missing-diagram-type"),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("1 problem(s) (1 error(s), 0 warning(s))"),
        "stdout: {stdout}"
    );

    let warnings_only = dir.write("warnings.md", "```mermaid\nA --> B\n```\n");
    let output = mdxgate()
        .arg("--quiet")
        .arg(&warnings_only)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
}

#[test]
fn output_file_writes_report_instead_of_stdout() {
    let dir = TempDir::new();
    let doc = dir.write("doc.md", "[bad](./nope.md)\n");
    let report = dir.path().join("report.txt");
    let output = mdxgate()
        .arg("--output-file")
        .arg(&report)
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let written = fs::read_to_string(&report).unwrap();
    assert!(written.contains("md/broken-link"), "file: {written}");

    let report2 = dir.path().join("report2.txt");
    let output = mdxgate()
        .arg("-o")
        .arg(&report2)
        .arg(&doc)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(fs::read_to_string(&report2)
        .unwrap()
        .contains("md/broken-link"));
}
