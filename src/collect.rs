use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::gitignore::Gitignore;

pub fn collect_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut gitignore = Gitignore::default();
    if let Some(gi) = Gitignore::load(dir)? {
        gitignore.merge(gi);
    }
    collect_from_dir(dir, &mut files, &gitignore)?;
    files.sort();
    files.dedup();
    Ok(files)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkable_extensions_are_case_insensitive() {
        for name in [
            "a.md",
            "a.MD",
            "a.mmd",
            "a.MMD",
            "a.mermaid",
            "a.Mermaid",
            "a.MERMAID",
        ] {
            assert!(is_checkable_file(Path::new(name)), "file: {name}");
        }
        for name in ["a.txt", "a", "a.md.bak", "a.mmdx"] {
            assert!(!is_checkable_file(Path::new(name)), "file: {name}");
        }
    }

    #[test]
    fn collect_files_discovers_extensions_case_insensitively() {
        let dir = std::env::temp_dir().join(format!("mdxgate-unit-collect-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        for name in ["a.MD", "b.mmd", "c.Mermaid", "sub/d.md", "sub/e.MMD"] {
            fs::write(dir.join(name), "# x").unwrap();
        }
        fs::write(dir.join("f.txt"), "x").unwrap();
        fs::write(dir.join(".hidden.md"), "x").unwrap();
        let files = collect_files(&dir).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["a.MD", "b.mmd", "c.Mermaid", "d.md", "e.MMD"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_files_respects_gitignore() {
        let dir = std::env::temp_dir().join(format!("mdxgate-unit-gi-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("node_modules/pkg")).unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join(".gitignore"), "node_modules/\n").unwrap();
        fs::write(dir.join("readme.md"), "# x").unwrap();
        fs::write(dir.join("src/app.md"), "# x").unwrap();
        fs::write(dir.join("node_modules/pkg/README.md"), "# x").unwrap();
        let files = collect_files(&dir).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["readme.md", "app.md"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_files_respects_nested_gitignore() {
        let dir =
            std::env::temp_dir().join(format!("mdxgate-unit-gi-nested-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("packages/app/node_modules/dep")).unwrap();
        fs::create_dir_all(dir.join("packages/app/src")).unwrap();
        fs::create_dir_all(dir.join("packages/app/generated")).unwrap();
        fs::write(dir.join(".gitignore"), "node_modules/\n").unwrap();
        fs::write(dir.join("packages/app/.gitignore"), "generated/\n").unwrap();
        fs::write(dir.join("readme.md"), "# x").unwrap();
        fs::write(dir.join("packages/app/src/app.md"), "# x").unwrap();
        fs::write(dir.join("packages/app/generated/gen.md"), "# x").unwrap();
        fs::write(dir.join("packages/app/node_modules/dep/README.md"), "# x").unwrap();
        let files = collect_files(&dir).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["app.md", "readme.md"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_files_respects_gitignore_negation() {
        let dir = std::env::temp_dir().join(format!("mdxgate-unit-gi-neg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("docs")).unwrap();
        fs::write(dir.join(".gitignore"), "*.gen.md\n!keep.gen.md\n").unwrap();
        fs::write(dir.join("docs/keep.gen.md"), "# x").unwrap();
        fs::write(dir.join("docs/drop.gen.md"), "# x").unwrap();
        fs::write(dir.join("readme.md"), "# x").unwrap();
        let files = collect_files(&dir).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["keep.gen.md", "readme.md"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_files_prunes_ignored_dirs_before_negation() {
        let dir =
            std::env::temp_dir().join(format!("mdxgate-unit-gi-prune-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("docs")).unwrap();
        fs::write(dir.join(".gitignore"), "docs/\n!docs/keep.md\n").unwrap();
        fs::write(dir.join("docs/keep.md"), "# x").unwrap();
        fs::write(dir.join("readme.md"), "# x").unwrap();
        let files = collect_files(&dir).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["readme.md"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_files_without_gitignore_behaves_as_before() {
        let dir = std::env::temp_dir().join(format!("mdxgate-unit-gi-none-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("node_modules/pkg")).unwrap();
        fs::write(dir.join("readme.md"), "# x").unwrap();
        fs::write(dir.join("node_modules/pkg/README.md"), "# x").unwrap();
        let files = collect_files(&dir).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["README.md", "readme.md"]);
        let _ = fs::remove_dir_all(&dir);
    }
}
