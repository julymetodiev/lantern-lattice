//! What git says changed: the files that differ from a commit, with their text in that commit.

use crate::error::GraphError;
use latt_types::Language;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A file that differs from the commit compared with.
pub struct ChangedFile {
    /// The file, relative to the project.
    pub path: PathBuf,
    /// Its text in that commit, if it was there, is text, and is in a language that may be parsed.
    pub before: Option<String>,
    /// It is still there.
    pub exists: bool,
}

/// What differs from a commit.
pub struct Changes {
    /// The commit.
    pub base: String,
    /// The files, by path.
    pub files: Vec<ChangedFile>,
}

/// What differs from the last commit, or from where `base` split off from it, untracked files too.
pub fn read(root: &Path, base: Option<&str>) -> Result<Changes, GraphError> {
    let head = commit(root, "HEAD")?;
    let base = match base {
        Some(base) => {
            let base = commit(root, base)?;
            text_of(git(root, &["merge-base", &base, &head])?)
                .trim()
                .to_string()
        }
        None => head,
    };
    let listed = git(
        root,
        &[
            "diff",
            "--name-status",
            "-z",
            "--no-renames",
            "--relative",
            &base,
            "--",
        ],
    )?;
    let listed = text_of(listed);
    let mut fields = listed.split('\0');
    let mut files = Vec::new();
    // The files compared by their text, and where each is among `files`.
    let (mut wanted, mut compared) = (Vec::new(), Vec::new());
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        let path = PathBuf::from(path);
        if status != "A" && Language::from_path(&path) != Language::Unknown {
            compared.push(files.len());
            wanted.push(path.clone());
        }
        files.push(ChangedFile {
            path,
            before: None,
            exists: status != "D",
        });
    }
    for (at, text) in compared.into_iter().zip(texts_in(root, &base, &wanted)?) {
        files[at].before = text;
    }
    let untracked = text_of(git(
        root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?);
    files.extend(
        untracked
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(|path| ChangedFile {
                path: PathBuf::from(path),
                before: None,
                exists: true,
            }),
    );
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Changes { base, files })
}

/// The commit a name means. `--end-of-options` keeps a name from being taken as an option.
fn commit(root: &Path, name: &str) -> Result<String, GraphError> {
    let wanted = format!("{name}^{{commit}}");
    let found = git(
        root,
        &["rev-parse", "--verify", "--end-of-options", &wanted],
    )?;
    Ok(text_of(found).trim().to_string())
}

/// The text of each file in a commit, in the order given, from one `git`: a process each is what
/// an impact on a branch of many files mostly waits for. `None` for one that is not there or not
/// text. Only a file Lantern Lattice can parse is worth asking for.
fn texts_in(
    root: &Path,
    commit: &str,
    paths: &[PathBuf],
) -> Result<Vec<Option<String>>, GraphError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut asked = String::new();
    for path in paths {
        asked.push_str(&format!("{commit}:./{}\n", path.display()));
    }
    let failed = |reason: String| GraphError::Git {
        command: "cat-file".to_string(),
        reason,
    };
    let mut git = Command::new("git")
        .current_dir(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| failed(source.to_string()))?;
    // Written from a thread: with many files, `git` answers before all are asked, and each
    // would otherwise wait for the other to let go of its pipe.
    let mut stdin = git
        .stdin
        .take()
        .ok_or_else(|| failed("no pipe to write to".to_string()))?;
    let writing = std::thread::spawn(move || stdin.write_all(asked.as_bytes()));
    let output = git
        .wait_with_output()
        .map_err(|source| failed(source.to_string()))?;
    let written = writing
        .join()
        .map_err(|_| failed("the thread asking `git` stopped".to_string()))?;
    // What `git` said comes first: a write that failed did so because `git` had ended.
    if !output.status.success() {
        return Err(failed(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    written.map_err(|source| failed(source.to_string()))?;
    // Each answer is `<object> <type> <size>` and then the object's bytes, or `<object> missing`.
    let output = output.stdout;
    let mut texts = Vec::with_capacity(paths.len());
    let mut at = 0;
    for path in paths {
        let not_an_answer = || failed(format!("no answer for {}", path.display()));
        let found = output[at..]
            .iter()
            .position(|&byte| byte == b'\n')
            .ok_or_else(not_an_answer)?;
        let end = at + found;
        let header = std::str::from_utf8(&output[at..end]).map_err(|_| not_an_answer())?;
        at = end + 1;
        let (object, rest) = header.rsplit_once(' ').ok_or_else(not_an_answer)?;
        if rest == "missing" {
            texts.push(None);
            continue;
        }
        let (_, kind) = object.rsplit_once(' ').ok_or_else(not_an_answer)?;
        let size = rest.parse::<usize>().map_err(|_| not_an_answer())?;
        let end = at
            .checked_add(size)
            .filter(|end| *end < output.len())
            .ok_or_else(not_an_answer)?;
        let text = (kind == "blob")
            .then(|| {
                std::str::from_utf8(&output[at..end])
                    .ok()
                    .map(str::to_string)
            })
            .flatten();
        at = end + 1;
        texts.push(text);
    }
    Ok(texts)
}

fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

fn git(root: &Path, arguments: &[&str]) -> Result<Vec<u8>, GraphError> {
    let command = arguments.first().copied().unwrap_or_default().to_string();
    let output = Command::new("git")
        .current_dir(root)
        .args(arguments)
        .output()
        .map_err(|source| GraphError::Git {
            command: command.clone(),
            reason: source.to_string(),
        })?;
    if !output.status.success() {
        return Err(GraphError::Git {
            command,
            reason: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Run `git` in `root` as a person's own configuration cannot change: no signing, no hooks.
    fn git(root: &Path, arguments: &[&str]) {
        let status = Command::new("git")
            .current_dir(root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(arguments)
            .status()
            .unwrap();
        assert!(status.success(), "git {arguments:?}");
    }

    /// A repository with three Rust files and one of another language, committed; `e.rs` as bytes
    /// that are not text.
    fn committed() -> TempDir {
        let dir = TempDir::new().unwrap();
        for (name, text) in [
            ("a.rs", "fn a() {}\n"),
            ("b.rs", "fn b() {}\n"),
            ("d.md", "text\n"),
        ] {
            fs::write(dir.path().join(name), text).unwrap();
        }
        fs::write(dir.path().join("e.rs"), [0xff, 0xfe, 0x00]).unwrap();
        git(dir.path(), &["init", "-q"]);
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-qm", "first"]);
        dir
    }

    #[test]
    fn the_text_of_each_changed_file_comes_from_one_git() {
        let dir = committed();
        let root = dir.path();
        fs::write(root.join("a.rs"), "fn a2() {}\n").unwrap();
        fs::remove_file(root.join("b.rs")).unwrap();
        fs::write(root.join("d.md"), "other\n").unwrap();
        fs::write(root.join("e.rs"), "fn e2() {}\n").unwrap();
        fs::write(root.join("c.rs"), "fn c() {}\n").unwrap();
        git(root, &["add", "c.rs"]);
        fs::write(root.join("u.rs"), "fn u() {}\n").unwrap();

        let changes = read(root, None).unwrap();
        let before = |name: &str| {
            changes
                .files
                .iter()
                .find(|file| file.path.to_str() == Some(name))
                .map(|file| (file.before.clone(), file.exists))
        };
        // Changed, gone, added, of no language, not text in the commit, and not tracked.
        assert_eq!(
            before("a.rs"),
            Some((Some("fn a() {}\n".to_string()), true))
        );
        assert_eq!(
            before("b.rs"),
            Some((Some("fn b() {}\n".to_string()), false))
        );
        assert_eq!(before("c.rs"), Some((None, true)));
        assert_eq!(before("d.md"), Some((None, true)));
        assert_eq!(before("e.rs"), Some((None, true)));
        assert_eq!(before("u.rs"), Some((None, true)));
        assert_eq!(changes.files.len(), 6);
        assert_eq!(changes.base, read(root, Some("HEAD")).unwrap().base);
    }
}
