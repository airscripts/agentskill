//! Git, run inside a repository that is not trusted.
//!
//! A scanned folder brings its own Git configuration, and Git runs programs that the
//! configuration names: a file system monitor, content filters, a signature checker, and
//! the transport of a remote that a partial clone fetches from on demand. The folder can
//! also point Git at the repository of somebody else, or make it wait forever. Every Git
//! command of the analyzers goes through this module, which closes each of these.

use std::collections::{BTreeSet, HashSet};
use std::fs::DirEntry;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use agentskill_core::fs::{Place, is_on_this_machine, locate};

// The settings with a path or a program that the commands here read, each without its effect.
// Made by giving every name of `git help --config` a path outside the repository, and looking
// whether an answer depends on what is there: the test `no_setting_shows_what_is_outside`
// does that, and belongs to each new command. `OUTSIDE_FILE_SETTINGS`, `PLACE_SETTINGS`, and
// the filters have rules of their own.
const SAFE_SETTINGS: &[&str] = &[
    "core.fsmonitor=false",
    "core.hooksPath=/dev/null",
    "diff.orderFile=/dev/null",
    "log.mailmap=false",
    "log.showSignature=false",
    "mailmap.blob=",
    "mailmap.file=/dev/null",
    "protocol.allow=never",
    "status.submoduleSummary=false",
    // A folder that only looks like the inside of `.git` must not be taken for a repository.
    "safe.bareRepository=explicit",
];

const FILTER_SETTINGS: &str = r"^filter\.";

// Files outside the repository whose content would show in what Git answers.
const OUTSIDE_FILE_SETTINGS: &str = r"^core\.(attributesfile|excludesfile)$";
const EXCLUDES_SETTING: &str = r"^core\.excludesfile$";

// Settings of the repository that name another place for its data.
const PLACE_SETTINGS: &str = r"^(include(if\..*)?\.path|extensions\.refstorage|core\.worktree)$";

// The folder for temporary files of a GitHub workflow, by its variable and as a container sees it.
const RUNNER_FOLDER: &str = "RUNNER_TEMP";
const RUNNER_FOLDER_IN_CONTAINERS: &str = "/github/runner_temp";

// Where a caller such as a hook tells Git which repository to use, instead of the scanned one.
const PLACE_VARIABLES: &[&str] = &[
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

// What Git reads in its folder for the commands here. Links are common among the rest, such
// as the hooks.
const GIT_FILES: &[&str] = &[
    "HEAD",
    "commondir",
    "config",
    "config.worktree",
    "gitdir",
    "index",
    "info",
    "modules",
    "objects",
    "packed-refs",
    "refs",
    "reftable",
    "shallow",
    "worktrees",
];

const GIT_FOLDERS: &[&str] = &["info", "objects", "refs", "reftable"];

// Each repository below this one takes a few commands to check. The others count as not safe.
const MAX_CHECKED_BELOW: usize = 100;

// More folders than this are not searched for repositories, and then untracked files do not count.
const MAX_FOLDERS: usize = 200_000;

const GIT_LISTS: &[&str] = &[".gitattributes", ".gitignore", ".gitmodules"];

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

    /// There is a repository, but it is not safe to ask Git about it, or Git failed.
    Refused,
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
///
/// Git also looks into the Git data of each folder with a `.git` of its own. Where that data
/// is elsewhere, the answer would tell whether it exists. So a submodule like that is left
/// out, and any other such folder is something untracked, whatever its `.git` names.
pub fn is_dirty(root: &Path) -> bool {
    try_is_dirty(root).unwrap_or(false)
}

fn try_is_dirty(root: &Path) -> Result<bool, GitFailure> {
    let top = require_own_repository(root)?;
    let submodules = submodules(&top)?;
    let below = Below::find(&top, &submodules);

    if below.has_endless_list {
        return Err(GitFailure::Refused);
    }

    let unsafe_repositories = below
        .repositories
        .iter()
        .enumerate()
        .filter(|(number, path)| {
            *number >= MAX_CHECKED_BELOW || require_own_repository(&top.join(path)).is_err()
        })
        .map(|(_, path)| path.as_str())
        .collect::<Vec<_>>();

    let (left_out, untracked) = unsafe_repositories
        .into_iter()
        .partition::<Vec<_>, _>(|path| submodules.contains(*path));

    if !untracked.is_empty() {
        let ignored = ask_ignored(command_without_outside_files(&top)?, &untracked)?;

        if untracked.iter().any(|path| !ignored.contains(*path)) {
            return Ok(true);
        }
    }

    let filters = repository_filters(root).ok_or(GitFailure::Refused)?;
    let mut command = command_without_outside_files(&top)?;

    disarm_filters(&mut command, &filters);
    command.args(["status", "--porcelain", "--ignore-submodules=dirty"]);

    if !below.is_complete {
        command.arg("--untracked-files=no");
    }

    command.args(["--", ":(top)"]).args(
        left_out
            .iter()
            .map(|path| format!(":(top,exclude,literal){path}")),
    );

    run(command).map(|output| !output.is_empty())
}

/// The folders of the submodules in the index, from the top.
fn submodules(top: &Path) -> Result<HashSet<String>, GitFailure> {
    let mut command = git(top);
    command.args(["ls-files", "--stage", "-z"]);

    // A name that is not text could not be told apart from the others here.
    run(command)?
        .split(|byte| *byte == 0)
        .filter(|entry| entry.starts_with(b"160000 "))
        .map(|entry| {
            std::str::from_utf8(entry)
                .ok()
                .and_then(|entry| entry.split_once('\t'))
                .map(|(_, path)| path.to_string())
                .ok_or(GitFailure::Refused)
        })
        .collect()
}

/// What is in the folders of a working tree that Git could follow elsewhere.
struct Below {
    /// Folders with a `.git` of their own, from the top.
    repositories: Vec<String>,
    /// Whether a list that Git reads in a folder is a pipe or a device.
    has_endless_list: bool,
    is_complete: bool,
}

impl Below {
    fn find(top: &Path, submodules: &HashSet<String>) -> Self {
        let mut below = Self {
            repositories: Vec::new(),
            has_endless_list: false,
            is_complete: true,
        };

        let mut folders = vec![String::new()];
        let mut count = 0;

        while let Some(folder) = folders.pop() {
            count += 1;

            if count > MAX_FOLDERS {
                below.is_complete = false;

                // The submodules are in the index, so Git looks at them without a search too.
                below.repositories = submodules
                    .iter()
                    .filter(|path| has_entry(&top.join(path).join(".git")))
                    .cloned()
                    .collect();

                break;
            }

            let Ok(entries) = top.join(&folder).read_dir() else {
                continue;
            };

            let entries = entries.flatten().collect::<Vec<_>>();
            let is_named = |entry: &DirEntry, name: &str| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(name)
            };

            if !folder.is_empty() && entries.iter().any(|entry| is_named(entry, ".git")) {
                below.repositories.push(folder);
                continue;
            }

            for entry in entries {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };

                let is_list = GIT_LISTS.iter().any(|name| is_named(&entry, name));

                if is_list && !kind.is_file() && !kind.is_dir() && !kind.is_symlink() {
                    below.has_endless_list = true;
                }

                if kind.is_dir() && !is_named(&entry, ".git") {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let separator = if folder.is_empty() { "" } else { "/" };

                    folders.push(format!("{folder}{separator}{name}"));
                }
            }
        }

        below.repositories.sort_unstable();
        below
    }
}

/// A command for which the lists that the repository's settings name elsewhere are empty.
fn command_without_outside_files(top: &Path) -> Result<Command, GitFailure> {
    let mut command = git(top);

    if is_set_by_repository(top, OUTSIDE_FILE_SETTINGS)? {
        command.args(["-c", "core.attributesFile=", "-c", "core.excludesFile="]);
    }

    Ok(command)
}

/// Those of the paths that Git ignores in the repository.
///
/// The repository's own settings can name any file as a list of patterns, whose content would
/// then show in the answers. Git is not asked then.
pub fn ignored_paths(root: &Path, paths: &[&str]) -> Result<HashSet<String>, GitFailure> {
    require_own_repository(root)?;

    if is_set_by_repository(root, EXCLUDES_SETTING)? {
        return Err(GitFailure::Refused);
    }

    if paths.iter().any(|path| has_endless_ignore_list(root, path)) {
        return Err(GitFailure::Refused);
    }

    ask_ignored(git(root), paths)
}

/// Whether Git would wait for a pipe or a device on the way to a path.
fn has_endless_ignore_list(root: &Path, path: &str) -> bool {
    Path::new(path).ancestors().skip(1).any(|folder| {
        root.join(folder)
            .join(".gitignore")
            .symlink_metadata()
            .is_ok_and(|kind| !kind.is_file() && !kind.is_dir() && !kind.is_symlink())
    })
}

fn ask_ignored(mut command: Command, paths: &[&str]) -> Result<HashSet<String>, GitFailure> {
    command.args(["check-ignore", "--stdin", "-z"]);

    let question = paths
        .iter()
        .map(|path| format!("{path}\0"))
        .collect::<String>();

    let (code, answer) = run_with_input(command, Some(question.into_bytes()))?;

    // 1 is the answer that none is ignored.
    if !matches!(code, Some(0 | 1)) {
        return Err(GitFailure::Refused);
    }

    Ok(String::from_utf8_lossy(&answer)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

fn is_set_by_repository(root: &Path, setting: &str) -> Result<bool, GitFailure> {
    let listing = settings(root, setting).ok_or(GitFailure::Refused)?;

    Ok(names_set_by_repository(&listing).next().is_some())
}

fn git(root: &Path) -> Command {
    let mut command = Command::new("git");

    command
        .current_dir(root)
        .args(["--no-pager", "--no-optional-locks"])
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0");

    for variable in PLACE_VARIABLES {
        command.env_remove(variable);
    }

    for setting in SAFE_SETTINGS {
        command.args(["-c", setting]);
    }

    command
}

fn run(command: Command) -> Result<Vec<u8>, GitFailure> {
    match run_with_status(command)? {
        (true, output) => Ok(output),
        (false, _) => Err(GitFailure::Refused),
    }
}

/// Whether the command succeeded, and what it printed either way.
fn run_with_status(command: Command) -> Result<(bool, Vec<u8>), GitFailure> {
    run_with_input(command, None).map(|(code, output)| (code == Some(0), output))
}

/// The exit code of the command, and what it printed.
fn run_with_input(
    mut command: Command,
    input: Option<Vec<u8>>,
) -> Result<(Option<i32>, Vec<u8>), GitFailure> {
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

    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL_INTERVAL),

            _ => {
                let _ = child.kill();
                let _ = child.wait();

                return Err(GitFailure::Refused);
            }
        }
    };

    let output = reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default();

    Ok((code, output))
}

/// The top folder of the repository that the scanned folder belongs to.
///
/// Refuses one whose data is elsewhere. A `.git` file, a link, a `commondir` file, a borrowed
/// object store, or a setting can name the data or the files of any other repository on the
/// machine, which would then be reported as this one's. All of that is looked at before Git
/// runs in the folder, because Git follows it at once.
fn require_own_repository(root: &Path) -> Result<PathBuf, GitFailure> {
    let root = root.canonicalize().map_err(|_| GitFailure::NoRepository)?;

    // A subfolder is judged by the enclosing folder that names the Git folder, as Git finds it.
    let top = root
        .ancestors()
        .find(|folder| folder.join(".git").symlink_metadata().is_ok())
        .ok_or(GitFailure::NoRepository)?;

    let marker = top.join(".git");
    let (git_dir, common_dir) = git_folders(&marker).ok_or(GitFailure::Refused)?;

    let is_own = has_own_files(&git_dir)
        && has_own_files(&common_dir)
        && !has_entry(&common_dir.join("objects/info/alternates"))
        && has_own_settings(top, &git_dir, &common_dir)
        && is_own_repository(top, &git_dir, &common_dir);

    if !is_own {
        return Err(GitFailure::Refused);
    }

    // The repository can name other files as its own, and it names this folder in return when it
    // is a linked worktree or a submodule.
    let mut command = git(&root);
    command.args(["rev-parse", "--path-format=absolute", "--show-toplevel"]);

    let output = run(command)?;
    let named = String::from_utf8_lossy(&output);

    if same_place(Path::new(named.trim_end_matches(['\n', '\r'])), top) {
        Ok(top.to_path_buf())
    } else {
        Err(GitFailure::Refused)
    }
}

fn has_entry(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// The Git folder that a `.git` names, and the one that it shares with other worktrees.
fn git_folders(marker: &Path) -> Option<(PathBuf, PathBuf)> {
    let kind = marker.symlink_metadata().ok()?;

    // Git follows a link here to wherever it leads, a pointer file of another repository's
    // worktree included, and that worktree would then seem to name this folder back.
    if kind.is_symlink() {
        return None;
    }

    if kind.is_dir() {
        return Some((marker.to_path_buf(), marker.to_path_buf()));
    }

    let pointer = read_pointer(marker)?;
    let named = pointer.strip_prefix("gitdir:")?.trim();
    let git_dir = real_place(&marker.parent()?.join(named))?;

    let shared = git_dir.join("commondir");

    let common_dir = if has_entry(&shared) {
        real_place(&git_dir.join(read_pointer(&shared)?.trim()))?
    } else {
        git_dir.clone()
    };

    Some((git_dir, common_dir))
}

/// Whether what Git reads in its folder is there itself: no link, and no pipe or device that
/// never ends.
fn has_own_files(git_dir: &Path) -> bool {
    let Ok(entries) = git_dir.read_dir() else {
        return false;
    };

    entries.flatten().all(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();

        // Some systems find `HEAD` by the name `head` too.
        let is_named = |names: &[&str]| names.iter().any(|item| item.eq_ignore_ascii_case(&name));

        if is_named(GIT_FOLDERS) {
            is_plain(&entry, true)
        } else {
            !(is_named(GIT_FILES) || name.starts_with("sharedindex.")) || is_plain(&entry, false)
        }
    })
}

fn is_plain(entry: &DirEntry, with_content: bool) -> bool {
    let Ok(kind) = entry.file_type() else {
        return false;
    };

    if !kind.is_dir() || !with_content {
        return kind.is_dir() || kind.is_file();
    }

    entry
        .path()
        .read_dir()
        .is_ok_and(|entries| entries.flatten().all(|entry| is_plain(&entry, true)))
}

/// Whether the settings of a repository are in its own files. It may include a file that belongs
/// to it and includes no other.
fn has_own_settings(top: &Path, git_dir: &Path, common_dir: &Path) -> bool {
    let Some(home) = common_dir.parent() else {
        return false;
    };

    let files = [common_dir.join("config"), git_dir.join("config.worktree")];

    files.iter().all(|file| {
        let Some(settings) = place_settings(top, file) else {
            return false;
        };

        settings.iter().all(|(name, value)| {
            if name == "extensions.refstorage" {
                return matches!(value.as_str(), "files" | "reftable");
            }

            // Whether it is this folder is asked later, and only when no other machine is named.
            if name == "core.worktree" {
                return is_on_this_machine(Path::new(value));
            }

            // Git reads `~` and `%(prefix)` as folders elsewhere.
            if value.starts_with(['~', '%']) {
                return false;
            }

            match locate(home, &file.with_file_name(value)) {
                Place::Missing => true,

                Place::Outside => {
                    let folder = std::env::var_os(RUNNER_FOLDER).map(PathBuf::from);

                    is_runner_file(Path::new(value), folder.as_deref())
                }

                Place::Inside(included) => {
                    included.is_file()
                        && place_settings(top, &included).is_some_and(|more| more.is_empty())
                }
            }
        })
    })
}

/// Whether this is the file in which GitHub's checkout keeps the token of a workflow run.
///
/// It includes that file in the settings of each repository that it checks out, so refusing it
/// would leave Agentskill without Git in every workflow. The caller names the folder and not the
/// repository, and the name fits nothing else, so it tells nothing about the machine.
fn is_runner_file(path: &Path, folder: Option<&Path>) -> bool {
    let is_credentials = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("git-credentials-"))
        .and_then(|name| name.strip_suffix(".config"))
        .is_some_and(|id| {
            !id.is_empty()
                && id
                    .chars()
                    .all(|letter| letter.is_ascii_hexdigit() || letter == '-')
        });

    let folders = [folder, Some(Path::new(RUNNER_FOLDER_IN_CONTAINERS))];

    is_credentials
        && folders
            .into_iter()
            .flatten()
            .any(|folder| folder.is_absolute() && path.parent() == Some(folder))
}

/// The names and values of the settings in one file that name another place.
fn place_settings(top: &Path, file: &Path) -> Option<Vec<(String, String)>> {
    if !has_entry(file) {
        return Some(Vec::new());
    }

    let mut command = git(top);

    command
        // Only this file matters, so Git need not look for a repository.
        .env("GIT_DIR", "/dev/null")
        .args(["config", "--file"])
        .arg(file)
        .args(["-z", "--get-regexp", PLACE_SETTINGS]);

    let listing = match run_with_input(command, None).ok()? {
        // 1 is the answer that no setting matches.
        (Some(0 | 1), listing) => String::from_utf8(listing).ok()?,
        _ => return None,
    };

    Some(
        listing
            .split('\0')
            .filter(|setting| !setting.is_empty())
            .map(|setting| {
                let (name, value) = setting.split_once('\n').unwrap_or((setting, ""));

                (name.to_string(), value.to_string())
            })
            .collect(),
    )
}

fn is_own_repository(top: &Path, git_dir: &Path, common_dir: &Path) -> bool {
    let marker = top.join(".git");

    // A linked worktree and a submodule keep their Git folder elsewhere on purpose. That
    // folder then names this one in return.
    if git_dir == marker {
        !has_entry(&git_dir.join("commondir"))
    } else {
        names_worktree(git_dir, common_dir, &marker) || names_submodule(top, git_dir, common_dir)
    }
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
            .env("GIT_DIR", "/dev/null")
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
    match (real_place(left), real_place(right)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

fn real_place(path: &Path) -> Option<PathBuf> {
    is_on_this_machine(path)
        .then(|| path.canonicalize().ok())
        .flatten()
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
    fn only_the_file_of_the_checkout_in_a_workflow_is_one_of_the_runner() {
        let folder = std::env::temp_dir();
        let name = "git-credentials-deeb3cd7-cd7a-432a-a2ee-745b46404f3e.config";
        let is_runner = |path: PathBuf| is_runner_file(&path, Some(&folder));

        assert!(is_runner(folder.join(name)));
        assert!(!is_runner_file(&folder.join(name), None));
        assert!(!is_runner_file(Path::new(name), Some(Path::new(""))));

        for other in [
            "settings",
            "git-credentials-.config",
            "git-credentials-made up.config",
            "../git-credentials-deeb3cd7.config",
            "below/git-credentials-deeb3cd7.config",
        ] {
            assert!(!is_runner(folder.join(other)), "{other}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_container_of_a_workflow_sees_the_same_file_elsewhere() {
        let path = "/github/runner_temp/git-credentials-deeb3cd7.config";

        assert!(is_runner_file(Path::new(path), None));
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
