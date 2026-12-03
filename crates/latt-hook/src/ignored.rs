//! What git ignores, asked of git: Lantern Lattice's tools do not show those files, so the shell is
//! the one way left to search them.

use crate::HookError;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Whether git ignores every one of `targets`, which lie in `project`. Asked by the patterns alone,
/// with `--no-index`, as Lantern Lattice skips a file a pattern names even when git tracks it. None is
/// not all ignored.
pub fn all_ignored(project: &Path, targets: &[PathBuf]) -> Result<bool, HookError> {
    let targets: BTreeSet<&Path> = targets.iter().map(PathBuf::as_path).collect();
    if targets.is_empty() {
        return Ok(false);
    }
    let unavailable = |source| HookError::GitUnavailable {
        project: project.to_path_buf(),
        source,
    };
    let mut input = Vec::new();
    for target in &targets {
        input.extend_from_slice(target.as_os_str().as_encoded_bytes());
        input.push(0);
    }
    let mut git = Command::new("git")
        .current_dir(project)
        .args(["check-ignore", "--no-index", "--stdin", "-z"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(unavailable)?;
    if let Some(mut stdin) = git.stdin.take() {
        stdin.write_all(&input).map_err(unavailable)?;
    }
    let output = git.wait_with_output().map_err(unavailable)?;
    // 0: some are ignored, 1: none is.
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(HookError::GitFailed {
            project: project.to_path_buf(),
            message: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    let ignored = output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .count();
    Ok(ignored == targets.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn only_what_git_ignores_counts_as_ignored() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(root)
            .status()
            .unwrap();
        fs::write(root.join(".gitignore"), "skipped/\n").unwrap();
        fs::create_dir(root.join("skipped")).unwrap();
        fs::write(root.join("skipped/a.txt"), "x\n").unwrap();
        fs::write(root.join("a.rs"), "x\n").unwrap();
        let skipped = root.join("skipped/a.txt");
        let shown = root.join("a.rs");

        assert!(all_ignored(root, &[skipped.clone(), root.join("skipped")]).unwrap());
        assert!(all_ignored(root, &[skipped.clone(), skipped.clone()]).unwrap());
        assert!(!all_ignored(root, &[skipped, shown.clone()]).unwrap());
        assert!(!all_ignored(root, &[shown]).unwrap());
        assert!(!all_ignored(root, &[]).unwrap());
    }

    #[test]
    fn git_failing_is_an_error() {
        let dir = TempDir::new().unwrap();
        let error = all_ignored(dir.path(), &[dir.path().join("a.rs")]).unwrap_err();
        assert!(matches!(error, HookError::GitFailed { .. }), "{error}");
    }
}
