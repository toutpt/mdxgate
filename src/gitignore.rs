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
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        if !meta.file_type().is_file() {
            return Ok(None);
        }
        let content = fs::read_to_string(&path)?;
        Ok(Some(Self::parse(&content, dir)))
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
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let line = strip_trailing_unescaped_spaces(line);
        if line.is_empty() {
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
        if self.anchored || self.pattern.contains('/') {
            self.matches_full_path(relative)
        } else {
            self.matches_basename(relative)
        }
    }

    fn matches_full_path(&self, relative: &Path) -> bool {
        let relative_str = normalize_separators(relative);
        if let Some(prefix) = self.pattern.strip_suffix("/**") {
            if relative_str == prefix {
                return false;
            }
        }
        glob::is_match(&self.pattern, &relative_str)
    }

    fn matches_basename(&self, relative: &Path) -> bool {
        let Some(name) = relative.file_name() else {
            return false;
        };
        glob::is_match(&self.pattern, &name.to_string_lossy())
    }
}

fn normalize_separators(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn strip_trailing_unescaped_spaces(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b' ' {
        if end >= 2 && bytes[end - 2] == b'\\' {
            break;
        }
        end -= 1;
    }
    &s[..end]
}

#[cfg(test)]
mod tests;
