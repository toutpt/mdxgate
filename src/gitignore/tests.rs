use super::*;
use std::fs;
use std::path::{Path, PathBuf};

fn base() -> PathBuf {
    PathBuf::from("/project")
}

fn entry(line: &str) -> Entry {
    Entry::parse(line, &base()).unwrap()
}

#[test]
fn parses_simple_name() {
    let e = entry("node_modules");
    assert!(!e.negated);
    assert!(!e.dir_only);
    assert!(!e.anchored);
    assert_eq!(e.pattern, "node_modules");
}

#[test]
fn parses_dir_only() {
    let e = entry("build/");
    assert!(e.dir_only);
    assert_eq!(e.pattern, "build");
}

#[test]
fn parses_anchored() {
    let e = entry("/dist");
    assert!(e.anchored);
    assert_eq!(e.pattern, "dist");
}

#[test]
fn parses_negated() {
    let e = entry("!keep.md");
    assert!(e.negated);
    assert_eq!(e.pattern, "keep.md");
}

#[test]
fn parses_combined_flags() {
    let e = entry("!/build/");
    assert!(e.negated);
    assert!(e.dir_only);
    assert!(e.anchored);
    assert_eq!(e.pattern, "build");
}

#[test]
fn skips_comments_and_empty_lines() {
    assert!(Entry::parse("", &base()).is_none());
    assert!(Entry::parse("# comment", &base()).is_none());
    assert!(Entry::parse("#node_modules", &base()).is_none());
}

#[test]
fn whitespace_only_line_is_skipped() {
    assert!(Entry::parse("   ", &base()).is_none());
}

#[test]
fn leading_whitespace_is_preserved() {
    let e = entry("  indented");
    assert_eq!(e.pattern, "  indented");
}

#[test]
fn leading_whitespace_before_comment_is_not_a_comment() {
    let e = entry("  # not-a-comment");
    assert_eq!(e.pattern, "  # not-a-comment");
}

#[test]
fn trailing_unescaped_spaces_are_stripped() {
    let e = entry("foo   ");
    assert_eq!(e.pattern, "foo");
}

#[test]
fn trailing_escaped_space_is_preserved() {
    let e = entry("foo\\ ");
    assert_eq!(e.pattern, "foo\\ ");
}

#[test]
fn trailing_spaces_stripped_before_flag_parsing() {
    let e = entry("build/ ");
    assert!(e.dir_only);
    assert_eq!(e.pattern, "build");
}

#[test]
fn skips_bare_flag_lines() {
    assert!(Entry::parse("!", &base()).is_none());
    assert!(Entry::parse("/", &base()).is_none());
}

#[test]
fn segment_pattern_matches_basename_at_any_depth() {
    let e = entry("node_modules");
    assert!(e.matches(&base().join("node_modules"), true));
    assert!(e.matches(&base().join("a/b/node_modules"), true));
    assert!(!e.matches(&base().join("node_modules/pkg"), true));
    assert!(!e.matches(&base().join("src/app.md"), false));
}

#[test]
fn segment_pattern_matches_files() {
    let e = entry("*.log");
    assert!(e.matches(&base().join("app.log"), false));
    assert!(e.matches(&base().join("logs/app.log"), false));
    assert!(!e.matches(&base().join("app.md"), false));
}

#[test]
fn dir_only_skips_files() {
    let e = entry("build/");
    assert!(e.matches(&base().join("build"), true));
    assert!(!e.matches(&base().join("build"), false));
    assert!(e.matches(&base().join("a/build"), true));
    assert!(!e.matches(&base().join("a/build"), false));
}

#[test]
fn anchored_matches_only_at_base() {
    let e = entry("/dist");
    assert!(e.matches(&base().join("dist"), true));
    assert!(!e.matches(&base().join("a/dist"), true));
    assert!(!e.matches(&base().join("dist/sub"), true));
}

#[test]
fn slash_pattern_matches_full_relative_path() {
    let e = entry("docs/*.md");
    assert!(e.matches(&base().join("docs/readme.md"), false));
    assert!(!e.matches(&base().join("other/readme.md"), false));
    assert!(!e.matches(&base().join("docs/sub/readme.md"), false));
}

#[test]
fn double_star_crosses_segments() {
    let e = entry("**/temp");
    assert!(e.matches(&base().join("temp"), true));
    assert!(e.matches(&base().join("a/b/temp"), true));

    let e = entry("a/**/b");
    assert!(e.matches(&base().join("a/b"), true));
    assert!(e.matches(&base().join("a/x/y/b"), true));
    assert!(!e.matches(&base().join("x/a/b"), true));
}

#[test]
fn trailing_double_star_matches_descendants() {
    let e = entry("temp/**");
    assert!(e.matches(&base().join("temp/a.md"), false));
    assert!(e.matches(&base().join("temp/x/y/a.md"), false));
    assert!(!e.matches(&base().join("other/a.md"), false));
}

#[test]
fn trailing_double_star_does_not_match_prefix_dir_itself() {
    let e = entry("docs/**");
    assert!(!e.matches(&base().join("docs"), true));
    assert!(e.matches(&base().join("docs/a.md"), false));
    assert!(e.matches(&base().join("docs/sub/a.md"), false));
}

#[test]
fn trailing_double_star_allows_sibling_negation() {
    let gi = Gitignore::parse("docs/**\n!docs/keep.md\n", &base());
    assert!(!gi.is_ignored(&base().join("docs"), true));
    assert!(!gi.is_ignored(&base().join("docs/keep.md"), false));
    assert!(gi.is_ignored(&base().join("docs/drop.md"), false));
}

#[test]
fn negation_does_not_apply_to_descendants() {
    let gi = Gitignore::parse("*.md\n!docs\n", &base());
    assert!(!gi.is_ignored(&base().join("docs"), true));
    assert!(gi.is_ignored(&base().join("docs/generated.md"), false));
    assert!(gi.is_ignored(&base().join("other.md"), false));
}

#[test]
fn path_outside_base_does_not_match() {
    let e = entry("node_modules");
    assert!(!e.matches(Path::new("/other/node_modules"), true));
}

#[test]
fn last_match_wins() {
    let gi = Gitignore::parse("*.md\n!readme.md\n", &base());
    assert!(gi.is_ignored(&base().join("app.md"), false));
    assert!(!gi.is_ignored(&base().join("readme.md"), false));
}

#[test]
fn negation_reincludes() {
    let gi = Gitignore::parse("*.gen.md\n!keep.gen.md\n", &base());
    assert!(gi.is_ignored(&base().join("drop.gen.md"), false));
    assert!(!gi.is_ignored(&base().join("keep.gen.md"), false));
    assert!(!gi.is_ignored(&base().join("readme.md"), false));
}

#[test]
fn merge_combines_entries() {
    let mut gi = Gitignore::parse("node_modules\n", &base());
    let deeper = Gitignore::parse("*.log\n", &base().join("sub"));
    gi.merge(deeper);
    assert!(gi.is_ignored(&base().join("node_modules"), true));
    assert!(gi.is_ignored(&base().join("sub/app.log"), false));
    assert!(!gi.is_ignored(&base().join("app.log"), false));
}

#[test]
fn normalize_separators_joins_with_forward_slashes() {
    let path = Path::new("a").join("b").join("c.md");
    assert_eq!(normalize_separators(&path), "a/b/c.md");
    let single = Path::new("readme.md");
    assert_eq!(normalize_separators(single), "readme.md");
}

#[test]
fn load_returns_none_when_missing() {
    let dir = std::env::temp_dir().join(format!("mdxgate-gi-missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    assert!(Gitignore::load(&dir).unwrap().is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn load_reads_file() {
    let dir = std::env::temp_dir().join(format!("mdxgate-gi-load-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".gitignore"), "node_modules\n*.log\n").unwrap();
    let gi = Gitignore::load(&dir).unwrap().unwrap();
    assert!(gi.is_ignored(&dir.join("node_modules"), true));
    assert!(gi.is_ignored(&dir.join("app.log"), false));
    assert!(!gi.is_ignored(&dir.join("readme.md"), false));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn load_ignores_symlinked_gitignore() {
    let dir = std::env::temp_dir().join(format!("mdxgate-gi-symlink-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let target = dir.join("real-ignore");
    fs::write(&target, "node_modules\n").unwrap();
    let link = dir.join(".gitignore");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(&target, &link).unwrap();
    assert!(Gitignore::load(&dir).unwrap().is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn load_ignores_directory_named_gitignore() {
    let dir = std::env::temp_dir().join(format!("mdxgate-gi-dir-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".gitignore")).unwrap();
    assert!(Gitignore::load(&dir).unwrap().is_none());
    let _ = fs::remove_dir_all(&dir);
}
