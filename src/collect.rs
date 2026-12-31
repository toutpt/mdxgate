use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::gitignore::Gitignore;

pub fn collect_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let cwd = std::env::current_dir()?;
    let abs_dir = if dir.is_absolute() {
        normalize_path(dir)
    } else {
        normalize_path(&cwd.join(dir))
    };
    let mut gitignore = Gitignore::default();
    for ancestor in ancestor_dirs(&abs_dir) {
        if let Some(gi) = Gitignore::load(&ancestor)? {
            gitignore.merge(gi);
        }
    }
    let mut files = Vec::new();
    collect_from_dir(&abs_dir, &mut files, &gitignore)?;
    let mut results: Vec<PathBuf> = if dir.is_absolute() {
        files
    } else {
        files
            .iter()
            .map(|p| {
                p.strip_prefix(&cwd)
                    .map(|r| r.to_path_buf())
                    .unwrap_or_else(|_| p.clone())
            })
            .collect()
    };
    results.sort();
    results.dedup();
    Ok(results)
}

fn collect_from_dir(
    dir: &Path,
    files: &mut Vec<PathBuf>,
    parent_gitignore: &Gitignore,
) -> io::Result<()> {
    let mut gitignore = parent_gitignore.clone();
    if let Some(gi) = Gitignore::load(dir)? {
        gitignore.merge(gi);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let is_dir = path.is_dir();
        if gitignore.is_ignored(&path, is_dir) {
            continue;
        }
        if is_dir {
            collect_from_dir(&path, files, &gitignore)?;
        } else if is_checkable_file(&path) {
            files.push(path);
        }
    }
    Ok(())
}

fn is_checkable_file(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        ext.eq_ignore_ascii_case("md")
            || ext.eq_ignore_ascii_case("mmd")
            || ext.eq_ignore_ascii_case("mermaid")
    })
}

fn normalize_path(path: &Path) -> PathBuf {
    path.components()
        .filter(|c| !matches!(c, std::path::Component::CurDir))
        .collect()
}

fn ancestor_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut current = dir;
    loop {
        if current.join(".git").exists() {
            dirs.reverse();
            return dirs;
        }
        match current.parent() {
            Some(parent) => {
                dirs.push(parent.to_path_buf());
                current = parent;
            }
            None => return Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
