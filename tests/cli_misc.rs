mod common;

use common::*;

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
    let expected = format!("mdxgate {}", env!("CARGO_PKG_VERSION"));
    assert!(stdout.contains(&expected), "stdout: {stdout}");
}

#[test]
fn stdin_flag_reads_stdin() {
    let output = run_with_stdin(&["--stdin"], "[bad](./nope.md)\n");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("stdin\n"), "stdout: {stdout}");
}

#[test]
fn stdin_filename_names_the_input_and_resolves_relative_links() {
    let dir = TempDir::new();
    dir.write("docs/real.md", "# Real\n");
    let output = run_with_stdin_at(
        Some(dir.path()),
        &["--stdin", "--stdin-filename", "docs/virtual.md"],
        "[ok](./real.md)\n",
    );
    assert_eq!(output.status.code(), Some(0));

    let output = run_with_stdin_at(
        Some(dir.path()),
        &["--stdin", "--stdin-filename", "docs/virtual.md"],
        "[bad](./nope.md)\n",
    );
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("docs/virtual.md\n"), "stdout: {stdout}");
    assert!(
        stdout.contains("broken link: ./nope.md"),
        "stdout: {stdout}"
    );
}
