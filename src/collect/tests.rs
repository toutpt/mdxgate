use super::*;
use std::fs;
use std::path::PathBuf;

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mdxgate-{}-{}", prefix, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn file_names(files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
        .collect()
}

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
    let dir = temp_dir("collect");
    fs::create_dir_all(dir.join("sub")).unwrap();
    for name in ["a.MD", "b.mmd", "c.Mermaid", "sub/d.md", "sub/e.MMD"] {
        fs::write(dir.join(name), "# x").unwrap();
    }
    fs::write(dir.join("f.txt"), "x").unwrap();
    fs::write(dir.join(".hidden.md"), "x").unwrap();
    let files = collect_files(&dir).unwrap();
    assert_eq!(
        file_names(&files),
        vec!["a.MD", "b.mmd", "c.Mermaid", "d.md", "e.MMD"]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_respects_gitignore() {
    let dir = temp_dir("gi");
    fs::create_dir_all(dir.join("node_modules/pkg")).unwrap();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(dir.join("readme.md"), "# x").unwrap();
    fs::write(dir.join("src/app.md"), "# x").unwrap();
    fs::write(dir.join("node_modules/pkg/README.md"), "# x").unwrap();
    let files = collect_files(&dir).unwrap();
    assert_eq!(file_names(&files), vec!["readme.md", "app.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_respects_nested_gitignore() {
    let dir = temp_dir("gi-nested");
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
    assert_eq!(file_names(&files), vec!["app.md", "readme.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_respects_gitignore_negation() {
    let dir = temp_dir("gi-neg");
    fs::create_dir_all(dir.join("docs")).unwrap();
    fs::write(dir.join(".gitignore"), "*.gen.md\n!keep.gen.md\n").unwrap();
    fs::write(dir.join("docs/keep.gen.md"), "# x").unwrap();
    fs::write(dir.join("docs/drop.gen.md"), "# x").unwrap();
    fs::write(dir.join("readme.md"), "# x").unwrap();
    let files = collect_files(&dir).unwrap();
    assert_eq!(file_names(&files), vec!["keep.gen.md", "readme.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_prunes_ignored_dirs_before_negation() {
    let dir = temp_dir("gi-prune");
    fs::create_dir_all(dir.join("docs")).unwrap();
    fs::write(dir.join(".gitignore"), "docs/\n!docs/keep.md\n").unwrap();
    fs::write(dir.join("docs/keep.md"), "# x").unwrap();
    fs::write(dir.join("readme.md"), "# x").unwrap();
    let files = collect_files(&dir).unwrap();
    assert_eq!(file_names(&files), vec!["readme.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_without_gitignore_behaves_as_before() {
    let dir = temp_dir("gi-none");
    fs::create_dir_all(dir.join("node_modules/pkg")).unwrap();
    fs::write(dir.join("readme.md"), "# x").unwrap();
    fs::write(dir.join("node_modules/pkg/README.md"), "# x").unwrap();
    let files = collect_files(&dir).unwrap();
    assert_eq!(file_names(&files), vec!["README.md", "readme.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_loads_ancestor_gitignore() {
    let dir = temp_dir("gi-ancestor");
    fs::create_dir_all(dir.join(".git")).unwrap();
    fs::create_dir_all(dir.join("docs/node_modules/pkg")).unwrap();
    fs::create_dir_all(dir.join("docs/src")).unwrap();
    fs::write(dir.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(dir.join("docs/readme.md"), "# x").unwrap();
    fs::write(dir.join("docs/src/app.md"), "# x").unwrap();
    fs::write(dir.join("docs/node_modules/pkg/README.md"), "# x").unwrap();
    let files = collect_files(&dir.join("docs")).unwrap();
    assert_eq!(file_names(&files), vec!["readme.md", "app.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_ancestor_and_local_gitignore_compose() {
    let dir = temp_dir("gi-ancestor-compose");
    fs::create_dir_all(dir.join(".git")).unwrap();
    fs::create_dir_all(dir.join("packages/app/node_modules/dep")).unwrap();
    fs::create_dir_all(dir.join("packages/app/generated")).unwrap();
    fs::create_dir_all(dir.join("packages/app/src")).unwrap();
    fs::write(dir.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(dir.join("packages/app/.gitignore"), "generated/\n").unwrap();
    fs::write(dir.join("packages/app/src/app.md"), "# x").unwrap();
    fs::write(dir.join("packages/app/generated/gen.md"), "# x").unwrap();
    fs::write(dir.join("packages/app/node_modules/dep/README.md"), "# x").unwrap();
    let files = collect_files(&dir.join("packages/app")).unwrap();
    assert_eq!(file_names(&files), vec!["app.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_without_git_repo_skips_ancestor_loading() {
    let dir = temp_dir("gi-no-repo");
    fs::create_dir_all(dir.join("sub/node_modules/pkg")).unwrap();
    fs::write(dir.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(dir.join("sub/readme.md"), "# x").unwrap();
    fs::write(dir.join("sub/node_modules/pkg/README.md"), "# x").unwrap();
    let files = collect_files(&dir.join("sub")).unwrap();
    assert_eq!(file_names(&files), vec!["README.md", "readme.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_trailing_double_star_allows_negation() {
    let dir = temp_dir("gi-trailing-star");
    fs::create_dir_all(dir.join("docs")).unwrap();
    fs::write(dir.join(".gitignore"), "docs/**\n!docs/keep.md\n").unwrap();
    fs::write(dir.join("docs/keep.md"), "# x").unwrap();
    fs::write(dir.join("docs/drop.md"), "# x").unwrap();
    fs::write(dir.join("readme.md"), "# x").unwrap();
    let files = collect_files(&dir).unwrap();
    assert_eq!(file_names(&files), vec!["keep.md", "readme.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_files_negation_does_not_reinclude_descendants() {
    let dir = temp_dir("gi-neg-desc");
    fs::create_dir_all(dir.join("docs")).unwrap();
    fs::write(dir.join(".gitignore"), "*.gen.md\n!docs\n").unwrap();
    fs::write(dir.join("docs/generated.gen.md"), "# x").unwrap();
    fs::write(dir.join("readme.md"), "# x").unwrap();
    fs::write(dir.join("other.gen.md"), "# x").unwrap();
    let files = collect_files(&dir).unwrap();
    assert_eq!(file_names(&files), vec!["readme.md"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn normalize_path_removes_curdir_components() {
    assert_eq!(normalize_path(Path::new("/a/./b")), PathBuf::from("/a/b"));
    assert_eq!(normalize_path(Path::new("./a")), PathBuf::from("a"));
    assert_eq!(normalize_path(Path::new("a/b")), PathBuf::from("a/b"));
    assert_eq!(normalize_path(Path::new("/a/b")), PathBuf::from("/a/b"));
}

#[test]
fn ancestor_dirs_finds_git_root() {
    let dir = temp_dir("ancestor-dirs");
    fs::create_dir_all(dir.join(".git")).unwrap();
    fs::create_dir_all(dir.join("a/b/c")).unwrap();
    let result = ancestor_dirs(&dir.join("a/b/c"));
    assert_eq!(result, vec![dir.clone(), dir.join("a"), dir.join("a/b")]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ancestor_dirs_returns_empty_at_git_root() {
    let dir = temp_dir("ancestor-root");
    fs::create_dir_all(dir.join(".git")).unwrap();
    assert!(ancestor_dirs(&dir).is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ancestor_dirs_returns_empty_without_git() {
    let dir = temp_dir("ancestor-nogit");
    fs::create_dir_all(dir.join("a/b")).unwrap();
    assert!(ancestor_dirs(&dir.join("a/b")).is_empty());
    let _ = fs::remove_dir_all(&dir);
}
