//! Git, run inside a repository that is not trusted.
//!
//! A scanned folder brings its own Git configuration, and Git runs programs that the
//! configuration names: a file system monitor, content filters, a signature checker, and
//! the transport of a remote that a partial clone fetches from on demand. The folder can
//! also point Git at the repository of somebody else, or make it wait forever. Every Git
//! command of the analyzers goes through this module, which closes each of these.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const SAFE_SETTINGS: &[&str] = &[
    "core.fsmonitor=false",
    "log.showSignature=false",
    "protocol.allow=never",
    // A folder that only looks like the inside of `.git` must not be taken for a repository.
    "safe.bareRepository=explicit",
];

const FILTER_SETTINGS: &str = r"^filter\.";

// Emptying the programs of a filter is not enough: a filter marked as required makes Git
// fail when its program is missing, and a failed check would read as a clean tree.
const DISARMED_FILTER: &[(&str, &str)] = &[
    ("clean", ""),
    ("smudge", ""),
    ("process", ""),
    ("required", "false"),
];

// Long enough for the history of a very large repository, short enough to end a command
// that a planted pipe keeps waiting.
const TIME_LIMIT: Duration = Duration::from_secs(60);
const POLL_INTERVAL: Duration = Duration::from_millis(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFailure {
    NoProgram,
    NoRepository,
}

/// The output of a Git command in the repository that `root` belongs to.
pub fn git_output(root: &Path, arguments: &[&str]) -> Result<Vec<u8>, GitFailure> {
    require_own_repository(root)?;

    let mut command = git(root);
    command.args(arguments);

    run(command)
}

/// Whether the working tree differs from the last commit.
///
/// Comparing a file with the index runs the content filter that the attributes of the
/// repository pick for it, so the filters that the repository itself defines are disarmed
/// first. Filters from the user's own configuration, such as Git LFS, stay.
///
/// A submodule counts when its commit moved, which Git reads from the submodule's `HEAD`.
/// Changes inside it would need Git to run there, under the submodule's own configuration.
pub fn is_dirty(root: &Path) -> bool {
    if require_own_repository(root).is_err() {
        return false;
    }

    let mut command = git(root);
    disarm_filters(&mut command, &repository_filters(root));
    command.args(["status", "--porcelain", "--ignore-submodules=dirty"]);

    run(command).is_ok_and(|output| !output.is_empty())
}

fn git(root: &Path) -> Command {
    let mut command = Command::new("git");

    command
        .current_dir(root)
        .args(["--no-pager", "--no-optional-locks"])
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0");

    for setting in SAFE_SETTINGS {
        command.args(["-c", setting]);
    }

    command
}

fn run(mut command: Command) -> Result<Vec<u8>, GitFailure> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| GitFailure::NoProgram)?;

    // Read while waiting: a child that fills the pipe would otherwise never exit.
    let reader = child.stdout.take().map(|mut stdout| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stdout.read_to_end(&mut bytes);

            bytes
        })
    });

    let deadline = Instant::now() + TIME_LIMIT;

    let succeeded = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL_INTERVAL),

            _ => {
                let _ = child.kill();
                let _ = child.wait();

                break false;
            }
        }
    };

    let output = reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default();

    if succeeded {
        Ok(output)
    } else {
        Err(GitFailure::NoRepository)
    }
}

/// Refuses a repository that the scanned folder only points at.
///
/// A `.git` file, a link, or a `commondir` file can name the Git folder of any other
/// repository on the machine, whose history would then be reported as this one's.
fn require_own_repository(root: &Path) -> Result<(), GitFailure> {
    let mut command = git(root);
    command.args([
        "rev-parse",
        "--path-format=absolute",
        "--git-dir",
        "--git-common-dir",
    ]);

    let output = run(command)?;
    let listing = String::from_utf8_lossy(&output);
    let mut folders = listing.lines().map(|line| Path::new(line).canonicalize());

    let (Some(Ok(git_dir)), Some(Ok(common_dir))) = (folders.next(), folders.next()) else {
        return Err(GitFailure::NoRepository);
    };

    let Ok(root) = root.canonicalize() else {
        return Err(GitFailure::NoRepository);
    };

    if is_own_repository(&root, &git_dir, &common_dir) {
        Ok(())
    } else {
        Err(GitFailure::NoRepository)
    }
}

fn is_own_repository(root: &Path, git_dir: &Path, common_dir: &Path) -> bool {
    let marker = root.join(".git");

    // Nothing here names a Git folder, so Git found the repository of an enclosing
    // folder, which the scanned folder has no say in.
    if marker.symlink_metadata().is_err() {
        return true;
    }

    if git_dir.starts_with(root) {
        return common_dir.starts_with(root);
    }

    // A linked worktree and a submodule keep their Git folder elsewhere on purpose. That
    // folder then names this one in return, in a place the scanned folder cannot write.
    names_worktree(git_dir, &marker) || names_submodule(root, git_dir)
}

fn names_worktree(git_dir: &Path, marker: &Path) -> bool {
    let Ok(pointer) = std::fs::read_to_string(git_dir.join("gitdir")) else {
        return false;
    };

    same_place(Path::new(pointer.trim()), marker)
}

fn names_submodule(root: &Path, git_dir: &Path) -> bool {
    let mut command = git(root);

    command
        .args(["config", "--file"])
        .arg(git_dir.join("config"))
        .args(["--get", "core.worktree"]);

    let Ok(output) = run(command) else {
        return false;
    };

    let worktree = String::from_utf8_lossy(&output);

    same_place(&git_dir.join(worktree.trim()), root)
}

fn same_place(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

// Through the environment and not `-c`, which cuts a setting at its first equals sign and
// so misses a filter whose name holds one.
fn disarm_filters(command: &mut Command, filters: &BTreeSet<String>) {
    let mut count = 0;

    for filter in filters {
        for (setting, value) in DISARMED_FILTER {
            command
                .env(
                    format!("GIT_CONFIG_KEY_{count}"),
                    format!("filter.{filter}.{setting}"),
                )
                .env(format!("GIT_CONFIG_VALUE_{count}"), value);

            count += 1;
        }
    }

    command.env("GIT_CONFIG_COUNT", count.to_string());
}

fn repository_filters(root: &Path) -> BTreeSet<String> {
    let mut command = git(root);

    command
        .args([
            "config",
            "--show-scope",
            "--name-only",
            "-z",
            "--get-regexp",
        ])
        .arg(FILTER_SETTINGS);

    let listing = run(command).unwrap_or_default();

    filters_of_repository(&String::from_utf8_lossy(&listing))
}

/// The filters in a listing of scope and setting, each ended by a zero byte.
fn filters_of_repository(listing: &str) -> BTreeSet<String> {
    let fields = listing.split('\0').collect::<Vec<_>>();

    fields
        .chunks_exact(2)
        .filter(|pair| matches!(pair[0], "local" | "worktree"))
        .filter_map(|pair| filter_name(pair[1]))
        .collect()
}

// The name of a filter may hold dots itself, so it is what stands between the first
// part of the setting and the last.
fn filter_name(setting: &str) -> Option<String> {
    let (_, rest) = setting.split_once('.')?;
    let (name, _) = rest.rsplit_once('.')?;

    Some(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_filters_that_the_repository_defines() {
        let listing = [
            "global\0filter.lfs.clean\0",
            "local\0filter.planted.clean\0",
            "local\0filter.planted.required\0",
            "worktree\0filter.with.dots=and.more.process\0",
        ]
        .concat();

        let filters = filters_of_repository(&listing);

        assert_eq!(
            filters.into_iter().collect::<Vec<_>>(),
            ["planted", "with.dots=and.more"]
        );
    }

    #[test]
    fn a_folder_without_a_repository_is_told_apart_from_a_missing_program() {
        let directory = tempfile::tempdir().unwrap();

        // A temporary folder can sit inside a repository on some machines; only the kind
        // of failure matters here, and a missing program is not it.
        assert_ne!(
            git_output(directory.path(), &["rev-parse", "HEAD"]),
            Err(GitFailure::NoProgram)
        );
    }
}
