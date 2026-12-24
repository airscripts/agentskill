//! Git, run inside a repository that is not trusted.
//!
//! A scanned folder brings its own Git configuration, and Git runs programs that the
//! configuration names: a file system monitor, content filters, a signature checker, and
//! the transport of a remote that a partial clone fetches from on demand. The folder can
//! also point Git at the repository of somebody else, or make it wait forever. Every Git
//! command of the analyzers goes through this module, which closes each of these.

use std::collections::{BTreeSet, HashSet};
use std::io::{Read, Write};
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
const EXCLUDES_SETTING: &str = r"^core\.excludesfile$";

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
const MAX_POINTER_BYTES: u64 = 4096;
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
/// first. Filters from the user's own configuration, such as Git LFS, stay. When the
/// filters cannot be listed, nothing is compared and the tree counts as clean.
///
/// A submodule counts when its commit moved, which Git reads from the submodule's `HEAD`.
/// Changes inside it would need Git to run there, under the submodule's own configuration.
pub fn is_dirty(root: &Path) -> bool {
    if require_own_repository(root).is_err() {
        return false;
    }

    let Some(filters) = repository_filters(root) else {
        return false;
    };

    let mut command = git(root);
    disarm_filters(&mut command, &filters);
    command.args(["status", "--porcelain", "--ignore-submodules=dirty"]);

    run(command).is_ok_and(|output| !output.is_empty())
}

/// Those of the paths that Git ignores in the repository.
///
/// The repository's own settings can name any file as a list of patterns, whose content would
/// then show in the answers. That setting is dropped, and one of the user stays.
pub fn ignored_paths(root: &Path, paths: &[&str]) -> Result<HashSet<String>, GitFailure> {
    require_own_repository(root)?;
    require_own_exclusions(root)?;

    let mut command = git(root);

    if is_set_by_repository(root, EXCLUDES_SETTING)? {
        command.args(["-c", "core.excludesFile="]);
    }

    command.args(["check-ignore", "--stdin", "-z"]);

    let question = paths
        .iter()
        .map(|path| format!("{path}\0"))
        .collect::<String>();

    // Git also ends with a failure when none of them is ignored.
    let (_, answer) = run_with_input(command, Some(question.into_bytes()))?;

    Ok(String::from_utf8_lossy(&answer)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

/// Refuses a list of patterns in the Git folder that is a link, for the same reason.
fn require_own_exclusions(root: &Path) -> Result<(), GitFailure> {
    let mut command = git(root);

    command.args(["rev-parse", "--path-format=absolute", "--git-common-dir"]);

    let output = run(command)?;
    let folder = Path::new(String::from_utf8_lossy(&output).trim_end()).join("info");

    if folder.is_symlink() || folder.join("exclude").is_symlink() {
        return Err(GitFailure::NoRepository);
    }

    Ok(())
}

fn is_set_by_repository(root: &Path, setting: &str) -> Result<bool, GitFailure> {
    let listing = settings(root, setting).ok_or(GitFailure::NoRepository)?;

    Ok(names_set_by_repository(&listing).next().is_some())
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

fn run(command: Command) -> Result<Vec<u8>, GitFailure> {
    match run_with_status(command)? {
        (true, output) => Ok(output),
        (false, _) => Err(GitFailure::NoRepository),
    }
}

/// Whether the command succeeded, and what it printed either way.
fn run_with_status(command: Command) -> Result<(bool, Vec<u8>), GitFailure> {
    run_with_input(command, None)
}

fn run_with_input(
    mut command: Command,
    input: Option<Vec<u8>>,
) -> Result<(bool, Vec<u8>), GitFailure> {
    let stdin = if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    };

    let mut child = command
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| GitFailure::NoProgram)?;

    // Git answers while it reads, so both have to go on at the same time.
    if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
        thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
    }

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

                return Err(GitFailure::NoRepository);
            }
        }
    };

    let output = reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default();

    Ok((succeeded, output))
}

/// Refuses a repository that the scanned folder only points at.
///
/// A `.git` file, a link, a `commondir` file, or a borrowed object store can name the Git
/// folder of any other repository on the machine, whose history would then be reported as
/// this one's.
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

    if is_own_repository(&root, &git_dir, &common_dir) && has_own_objects(&common_dir) {
        Ok(())
    } else {
        Err(GitFailure::NoRepository)
    }
}

fn is_own_repository(root: &Path, git_dir: &Path, common_dir: &Path) -> bool {
    // A subfolder is judged by the enclosing folder that names the Git folder, as Git
    // finds it. Without one, Git was sent elsewhere by its environment.
    let Some(root) = root
        .ancestors()
        .find(|folder| folder.join(".git").symlink_metadata().is_ok())
    else {
        return false;
    };

    let marker = root.join(".git");

    // Git follows a link here to wherever it leads, a pointer file of another repository's
    // worktree included, and that worktree would then seem to name this folder back.
    if marker.is_symlink() {
        return false;
    }

    if git_dir == marker {
        return common_dir == marker;
    }

    // A linked worktree and a submodule keep their Git folder elsewhere on purpose. That
    // folder then names this one in return.
    names_worktree(git_dir, common_dir, &marker) || names_submodule(root, git_dir, common_dir)
}

fn names_worktree(git_dir: &Path, common_dir: &Path, marker: &Path) -> bool {
    if !git_dir.starts_with(common_dir.join("worktrees")) {
        return false;
    }

    let Some(pointer) = read_pointer(&git_dir.join("gitdir")) else {
        return false;
    };

    same_place(&git_dir.join(pointer.trim()), marker)
}

// Only a small regular file: a pipe in its place would never end, and a device would
// never stop giving bytes.
fn read_pointer(path: &Path) -> Option<String> {
    let metadata = path.symlink_metadata().ok()?;

    if !metadata.is_file() || metadata.len() > MAX_POINTER_BYTES {
        return None;
    }

    std::fs::read_to_string(path).ok()
}

fn names_submodule(root: &Path, git_dir: &Path, common_dir: &Path) -> bool {
    if git_dir != common_dir {
        return false;
    }

    // A sparse checkout moves the setting to the second file.
    ["config", "config.worktree"].iter().any(|name| {
        let mut command = git(root);

        command
            .args(["config", "--file"])
            .arg(git_dir.join(name))
            .args(["--get", "core.worktree"]);

        run(command).is_ok_and(|output| {
            let worktree = String::from_utf8_lossy(&output);

            same_place(&git_dir.join(worktree.trim()), root)
        })
    })
}

// A relative path is joined to a folder before it comes here; an absolute one replaces
// that folder in the join.
fn same_place(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

/// Whether the objects of a repository are its own.
///
/// History is read from the object store. One that is a link, holds links, or lists the
/// store of another repository as an alternate would show that repository's history.
fn has_own_objects(common_dir: &Path) -> bool {
    let objects = common_dir.join("objects");

    if objects.join("info/alternates").symlink_metadata().is_ok() {
        return false;
    }

    is_folder_without_links(&objects) && is_folder_without_links(&objects.join("pack"))
}

fn is_folder_without_links(folder: &Path) -> bool {
    let is_real_folder = folder
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.is_dir());

    let Ok(entries) = folder.read_dir() else {
        return false;
    };

    is_real_folder
        && entries
            .flatten()
            .all(|entry| entry.file_type().is_ok_and(|kind| !kind.is_symlink()))
}

// Through the environment and not `-c`, which cuts a setting at its first equals sign and
// so misses a filter whose name holds one. Settings that the user passes the same way keep
// their numbers, and these follow them.
fn disarm_filters(command: &mut Command, filters: &BTreeSet<String>) {
    let mut count = std::env::var("GIT_CONFIG_COUNT")
        .ok()
        .and_then(|count| count.parse::<usize>().ok())
        .unwrap_or(0);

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

/// The filters that the repository defines, or nothing when they cannot be told for sure:
/// the listing failed, or a name is not text and could not be passed back to Git intact.
fn repository_filters(root: &Path) -> Option<BTreeSet<String>> {
    settings(root, FILTER_SETTINGS).map(|listing| filters_of_repository(&listing))
}

/// The scope and name of each setting whose name matches, each ended by a zero byte.
fn settings(root: &Path, pattern: &str) -> Option<String> {
    let mut command = git(root);

    command
        .args([
            "config",
            "--show-scope",
            "--name-only",
            "-z",
            "--get-regexp",
        ])
        .arg(pattern);

    let listing = match run_with_status(command) {
        Ok((true, listing)) => listing,

        // Git ends with a failure of its own when no setting matches.
        Ok((false, listing)) if listing.is_empty() => listing,
        _ => return None,
    };

    String::from_utf8(listing).ok()
}

fn filters_of_repository(listing: &str) -> BTreeSet<String> {
    names_set_by_repository(listing)
        .filter_map(filter_name)
        .collect()
}

fn names_set_by_repository(listing: &str) -> impl Iterator<Item = &str> {
    let mut fields = listing.split('\0');

    std::iter::from_fn(move || Some((fields.next()?, fields.next()?)))
        .filter(|(scope, _)| matches!(*scope, "local" | "worktree"))
        .map(|(_, name)| name)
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
