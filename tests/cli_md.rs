mod common;

use common::*;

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
fn missing_path_fails() {
    let dir = TempDir::new();
    let output = mdxgate().arg(dir.path().join("nope")).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn ignore_pattern_skips_matching_files() {
    let dir = TempDir::new();
    dir.write("docs/keep.md", "[bad](./nope.md)\n");
    dir.write("docs/skip.md", "[bad](./nope.md)\n");
    let output = mdxgate()
        .arg("--ignore-pattern")
        .arg("**/skip.md")
        .arg(".")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("keep.md"), "stdout: {stdout}");
    assert!(!stdout.contains("skip.md"), "stdout: {stdout}");

    dir.write("alone.md", "[bad](./nope.md)\n");
    let output = mdxgate()
        .arg("--ignore-pattern")
        .arg("alone.md")
        .arg("alone.md")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
}

#[test]
fn gitignore_skips_ignored_directories() {
    let dir = TempDir::new();
    dir.write(".gitignore", "node_modules/\ntarget/\n");
    dir.write("readme.md", "[bad](./nope.md)\n");
    dir.write("node_modules/pkg/README.md", "[bad](./nope.md)\n");
    dir.write("target/generated.md", "[bad](./nope.md)\n");
    let output = mdxgate().arg(".").current_dir(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("readme.md"), "stdout: {stdout}");
    assert!(!stdout.contains("node_modules"), "stdout: {stdout}");
    assert!(!stdout.contains("target"), "stdout: {stdout}");
}

#[test]
fn gitignore_nested_files_apply_at_their_level() {
    let dir = TempDir::new();
    dir.write(".gitignore", "node_modules/\n");
    dir.write("packages/app/.gitignore", "generated/\n");
    dir.write("readme.md", "[bad](./nope.md)\n");
    dir.write("packages/app/src/app.md", "[bad](./nope.md)\n");
    dir.write("packages/app/generated/gen.md", "[bad](./nope.md)\n");
    dir.write(
        "packages/app/node_modules/dep/README.md",
        "[bad](./nope.md)\n",
    );
    let output = mdxgate().arg(".").current_dir(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("readme.md"), "stdout: {stdout}");
    assert!(stdout.contains("app.md"), "stdout: {stdout}");
    assert!(!stdout.contains("generated"), "stdout: {stdout}");
    assert!(!stdout.contains("node_modules"), "stdout: {stdout}");
}

#[test]
fn gitignore_negation_reincludes_files() {
    let dir = TempDir::new();
    dir.write(".gitignore", "*.gen.md\n!keep.gen.md\n");
    dir.write("keep.gen.md", "[bad](./nope.md)\n");
    dir.write("drop.gen.md", "[bad](./nope.md)\n");
    dir.write("readme.md", "# clean\n");
    let output = mdxgate().arg(".").current_dir(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("keep.gen.md"), "stdout: {stdout}");
    assert!(!stdout.contains("drop.gen.md"), "stdout: {stdout}");
}

#[test]
fn explicit_file_in_gitignored_dir_is_still_checked() {
    let dir = TempDir::new();
    dir.write(".gitignore", "node_modules/\n");
    let readme = dir.write("node_modules/pkg/README.md", "[bad](./nope.md)\n");
    let output = mdxgate().arg(&readme).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("broken link"), "stdout: {stdout}");
}

#[test]
fn no_gitignore_scans_everything() {
    let dir = TempDir::new();
    dir.write("readme.md", "# clean\n");
    dir.write("node_modules/pkg/README.md", "[bad](./nope.md)\n");
    let output = mdxgate().arg(".").current_dir(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("node_modules"), "stdout: {stdout}");
}

#[test]
fn gitignore_ancestor_rules_apply_when_scanning_subdirectory() {
    let dir = TempDir::new();
    dir.write(".git", "");
    dir.write(".gitignore", "node_modules/\n");
    dir.write("docs/readme.md", "[bad](./nope.md)\n");
    dir.write("docs/node_modules/pkg/README.md", "[bad](./nope.md)\n");
    let output = mdxgate()
        .arg("docs")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("readme.md"), "stdout: {stdout}");
    assert!(!stdout.contains("node_modules"), "stdout: {stdout}");
}

#[test]
fn gitignore_dir_negation_does_not_reinclude_descendants() {
    let dir = TempDir::new();
    dir.write(".gitignore", "*.gen.md\n!docs\n");
    dir.write("docs/generated.gen.md", "[bad](./nope.md)\n");
    dir.write("other.gen.md", "[bad](./nope.md)\n");
    dir.write("readme.md", "# clean\n");
    let output = mdxgate().arg(".").current_dir(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty(), "stdout was not empty");
}

#[test]
fn gitignore_trailing_double_star_allows_file_negation() {
    let dir = TempDir::new();
    dir.write(".gitignore", "docs/**\n!docs/keep.md\n");
    dir.write("docs/keep.md", "[bad](./nope.md)\n");
    dir.write("docs/drop.md", "[bad](./nope.md)\n");
    dir.write("readme.md", "# clean\n");
    let output = mdxgate().arg(".").current_dir(dir.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("keep.md"), "stdout: {stdout}");
    assert!(!stdout.contains("drop.md"), "stdout: {stdout}");
}
