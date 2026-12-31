use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::glob;

#[derive(Clone, Default)]
pub(crate) struct Gitignore {
    entries: Vec<Entry>,
}

#[derive(Clone)]
struct Entry {
    negated: bool,
    dir_only: bool,
    anchored: bool,
    pattern: String,
    base: PathBuf,
}

impl Gitignore {
    pub(crate) fn load(dir: &Path) -> io::Result<Option<Gitignore>> {
        let path = dir.join(".gitignore");
        match fs::read_to_string(&path) {
            Ok(content) => Ok(Some(Self::parse(&content, dir))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub(crate) fn parse(content: &str, base: &Path) -> Gitignore {
        let entries = content
            .lines()
            .filter_map(|line| Entry::parse(line, base))
            .collect();
        Gitignore { entries }
    }

    pub(crate) fn merge(&mut self, other: Gitignore) {
        self.entries.extend(other.entries);
    }

    pub(crate) fn is_ignored(&self, path: &Path, is_dir: bool) -> bool {
        let mut ignored = false;
        for entry in &self.entries {
            if entry.matches(path, is_dir) {
                ignored = !entry.negated;
            }
        }
        ignored
    }
}

impl Entry {
    fn parse(line: &str, base: &Path) -> Option<Entry> {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let (negated, rest) = match line.strip_prefix('!') {
            Some(r) => (true, r),
            None => (false, line),
        };
        let (dir_only, rest) = match rest.strip_suffix('/') {
            Some(r) => (true, r),
            None => (false, rest),
        };
        let (anchored, pattern) = match rest.strip_prefix('/') {
            Some(r) => (true, r),
            None => (false, rest),
        };
        if pattern.is_empty() {
            return None;
        }
        Some(Entry {
            negated,
            dir_only,
            anchored,
            pattern: pattern.to_string(),
            base: base.to_path_buf(),
        })
    }

    fn matches(&self, path: &Path, is_dir: bool) -> bool {
        if self.dir_only && !is_dir {
            return false;
        }
        let Ok(relative) = path.strip_prefix(&self.base) else {
            return false;
        };
        let relative_str = relative.to_string_lossy();
        if self.anchored || self.pattern.contains('/') {
            glob::is_match(&self.pattern, &relative_str)
        } else {
            relative_str
                .split('/')
                .any(|seg| glob::is_match(&self.pattern, seg))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(Entry::parse("   ", &base()).is_none());
        assert!(Entry::parse("# comment", &base()).is_none());
        assert!(Entry::parse("#node_modules", &base()).is_none());
    }

    #[test]
    fn skips_bare_flag_lines() {
        assert!(Entry::parse("!", &base()).is_none());
        assert!(Entry::parse("/", &base()).is_none());
    }

    #[test]
    fn segment_pattern_matches_any_depth() {
        let e = entry("node_modules");
        assert!(e.matches(&base().join("node_modules"), true));
        assert!(e.matches(&base().join("a/b/node_modules"), true));
        assert!(e.matches(&base().join("node_modules/pkg"), true));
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

        let e = entry("temp/**");
        assert!(e.matches(&base().join("temp/a.md"), false));
        assert!(e.matches(&base().join("temp/x/y/a.md"), false));
        assert!(!e.matches(&base().join("other/a.md"), false));

        let e = entry("a/**/b");
        assert!(e.matches(&base().join("a/b"), true));
        assert!(e.matches(&base().join("a/x/y/b"), true));
        assert!(!e.matches(&base().join("x/a/b"), true));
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
}
