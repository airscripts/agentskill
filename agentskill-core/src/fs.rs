use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf, Prefix};

use crate::language::{
    LanguageRole, LanguageSpec, is_test_path, language_for_content, language_role,
};

const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "vendor",
    "third_party",
    ".tox",
    ".nox",
    ".eggs",
    "site-packages",
    "htmlcov",
    "coverage",
    "out",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    "dist",
    "build",
    ".agentskill",
];

const MAX_FILES_TO_PARSE: usize = 10_000;
pub const MAX_FILE_BYTES: usize = 1_000_000;

/// As many links as Linux follows for one path.
const MAX_LINKS: usize = 40;

/// More names than any real path has, all its links included.
const MAX_STEPS: usize = 2_000;

/// How much is read to count the lines of one file, and of all files together. After that,
/// only the part of a file counts that the analyzers read.
const MAX_COUNTED_BYTES: u64 = 64_000_000;
const MAX_COUNTED_BYTES_OF_ALL: u64 = 1_000_000_000;

#[derive(Clone, Debug)]
pub struct RepoFile {
    pub path: PathBuf,
    pub relative: String,
    pub language: Option<&'static LanguageSpec>,
    pub bytes: u64,
    pub lines: usize,
    pub role: FileRole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileRole {
    Source,
    Test,
    Example,
    Documentation,
    Generated,
    Configuration,
    Auxiliary,
}

impl FileRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Test => "test",
            Self::Example => "example",
            Self::Documentation => "documentation",
            Self::Generated => "generated",
            Self::Configuration => "configuration",
            Self::Auxiliary => "auxiliary",
        }
    }
}

/// Reads a file that `collect_files` listed, which is never a link. A path built from a
/// name goes through `read_repo_text` instead.
pub fn read_text(path: &Path) -> String {
    fs::File::open(path)
        .and_then(|file| {
            let mut bytes = Vec::new();
            file.take(MAX_FILE_BYTES as u64).read_to_end(&mut bytes)?;
            Ok(bytes)
        })
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

/// Reads a file that a scanned repository names, for callers that open a path directly
/// instead of going through `collect_files`.
///
/// A repository is untrusted input: a link may point at a file outside it, at a device that
/// never ends, or at a pipe that never answers. So the path must resolve to a regular file
/// inside `root`, and at most `limit` bytes are read.
pub fn read_repo_text(root: &Path, path: &Path, limit: usize) -> io::Result<String> {
    let resolved = match locate(root, path) {
        Place::Inside(resolved) => resolved,
        Place::Missing => return Err(io::ErrorKind::NotFound.into()),

        Place::Outside => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the path leaves the repository",
            ));
        }
    };

    if !resolved.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path is not a regular file",
        ));
    }

    let mut bytes = Vec::new();

    fs::File::open(&resolved)?
        .take(limit as u64)
        .read_to_end(&mut bytes)?;

    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Where a path in a scanned repository leads.
#[derive(Debug, PartialEq, Eq)]
pub enum Place {
    /// To a file or folder at this place, which is no link.
    Inside(PathBuf),
    /// To nothing.
    Missing,
    /// Out of the repository, to something that may be there or not.
    Outside,
}

/// Follows a path link by link, and stops where it leaves the repository.
///
/// Asking the system whether such a path exists would tell what is on the machine around the
/// repository. So nothing outside is looked at, and the answer is the same either way.
pub fn locate(root: &Path, path: &Path) -> Place {
    locate_with_steps(root, path).0
}

/// The same, with the number of names that were looked at, for callers that limit their work.
pub fn locate_with_steps(root: &Path, path: &Path) -> (Place, usize) {
    let Some(mut pending) = inner_names(root, path) else {
        return (Place::Outside, path.components().count());
    };

    let mut current = root.to_path_buf();
    let mut links = 0;
    let mut steps = 0;

    while let Some(name) = pending.pop() {
        steps += 1;

        if steps > MAX_STEPS {
            return (Place::Missing, steps);
        }

        if name == ".." {
            if current == root {
                return (Place::Outside, steps);
            }

            current.pop();
            continue;
        }

        current.push(&name);

        let Ok(metadata) = current.symlink_metadata() else {
            return (Place::Missing, steps);
        };

        if !metadata.is_symlink() {
            continue;
        }

        links += 1;

        let Ok(target) = current.read_link() else {
            return (Place::Missing, steps);
        };

        if links > MAX_LINKS {
            return (Place::Missing, steps);
        }

        let Some(names) = inner_names(root, &target) else {
            return (Place::Outside, steps + target.components().count());
        };

        // An absolute target starts again at the root, and any other beside the link.
        if target.is_absolute() {
            current = root.to_path_buf();
        } else {
            current.pop();
        }

        pending.extend(names);
    }

    (Place::Inside(current), steps)
}

/// The parts of a path below the root, the first one last. `None` for an absolute path to
/// somewhere else.
fn inner_names(root: &Path, path: &Path) -> Option<Vec<OsString>> {
    let below = if path.is_absolute() {
        path.strip_prefix(root)
            .ok()
            .or_else(|| below_another_name(root, path))?
    } else {
        path
    };

    let mut names = Vec::new();

    for component in below.components() {
        match component {
            Component::Normal(_) | Component::ParentDir => {
                names.push(component.as_os_str().to_os_string());
            }

            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    names.reverse();

    Some(names)
}

/// The rest of an absolute path after a folder that is the root under another name, such as
/// `/tmp` for `/private/tmp`.
///
/// The shortest such folder counts, so that no link in the repository is followed here. A
/// path with `..` before it is refused, because it would tell whether the folders exist that
/// it goes through.
fn below_another_name<'a>(root: &Path, path: &'a Path) -> Option<&'a Path> {
    if !is_on_this_machine(path) {
        return None;
    }

    let real_root = root.canonicalize().ok()?;
    let mut folder = PathBuf::new();

    for component in path.components().take(MAX_STEPS) {
        if component == Component::ParentDir {
            return None;
        }

        folder.push(component);

        // `C:` alone is the current folder of that drive.
        if matches!(component, Component::Prefix(_)) {
            continue;
        }

        if folder.canonicalize().is_ok_and(|real| real == real_root) {
            return path.strip_prefix(&folder).ok();
        }
    }

    None
}

/// Whether a path names a place on a drive, and not on another machine or a device.
///
/// Windows reads `//host/share` as the folder of another machine, and only asking for it
/// connects to that machine.
pub fn is_on_this_machine(path: &Path) -> bool {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => {
            matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        }

        _ => true,
    }
}

/// The place of something in the repository. What a link outside leads to counts as absent.
pub fn find(root: &Path, path: &Path) -> Option<PathBuf> {
    match locate(root, path) {
        Place::Inside(path) => Some(path),
        Place::Missing | Place::Outside => None,
    }
}

pub fn has(root: &Path, path: &Path) -> bool {
    find(root, path).is_some()
}

pub fn has_file(root: &Path, path: &Path) -> bool {
    find(root, path).is_some_and(|path| path.is_file())
}

pub fn has_folder(root: &Path, path: &Path) -> bool {
    find(root, path).is_some_and(|path| path.is_dir())
}

/// The entries of a folder in the repository, or none.
pub fn entries(root: &Path, folder: &Path) -> impl Iterator<Item = fs::DirEntry> {
    find(root, folder)
        .and_then(|folder| folder.read_dir().ok())
        .into_iter()
        .flatten()
        .flatten()
}

pub fn collect_files(repo: &Path) -> Vec<RepoFile> {
    let mut files = Vec::new();
    let mut counted = 0;

    collect_into(repo, repo, &mut files, &mut counted);
    files.sort_by(|left, right| left.relative.cmp(&right.relative));
    files
}

fn collect_into(repo: &Path, current: &Path, files: &mut Vec<RepoFile>, counted: &mut u64) {
    if files.len() >= MAX_FILES_TO_PARSE {
        return;
    }

    let Ok(entries) = fs::read_dir(current) else {
        return;
    };

    let mut entries = entries.flatten().collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        if files.len() >= MAX_FILES_TO_PARSE {
            return;
        }

        let path = entry.path();

        let name = entry.file_name().to_string_lossy().into_owned();

        // The type of the entry itself, not of what a link points at.
        let Ok(kind) = entry.file_type() else {
            continue;
        };

        if kind.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) {
                collect_into(repo, &path, files, counted);
            }
            continue;
        }

        if !kind.is_file() {
            continue;
        }

        let Ok(metadata) = entry.metadata() else {
            continue;
        };

        let relative = path
            .strip_prefix(repo)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");

        let text = read_text(&path);
        let language = language_for_content(&path, &text, Some(repo));

        let limit = if *counted < MAX_COUNTED_BYTES_OF_ALL {
            MAX_COUNTED_BYTES
        } else {
            MAX_FILE_BYTES as u64
        };

        let lines = line_count_up_to(&path, limit);
        *counted += metadata.len().min(limit);

        let role = classify_role(&relative, &path, language);
        files.push(RepoFile {
            path,
            relative,
            language,
            bytes: metadata.len(),
            lines,
            role,
        });
    }
}

fn classify_role(relative: &str, path: &Path, language: Option<&'static LanguageSpec>) -> FileRole {
    let components = relative
        .split('/')
        .map(|item| item.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let name = path
        .file_name()
        .and_then(|item| item.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    if components.iter().any(|item| {
        matches!(
            item.as_str(),
            "generated" | "gen" | "dist" | "build" | "out" | "target"
        )
    }) || name.contains("generated")
    {
        return FileRole::Generated;
    }

    if components.iter().any(|item| {
        matches!(
            item.as_str(),
            "examples" | "example" | "fixtures" | "fixture" | "testdata" | "samples"
        )
    }) {
        return FileRole::Example;
    }

    if components
        .iter()
        .any(|item| matches!(item.as_str(), "docs" | "documentation"))
        || matches!(name.as_str(), "readme.md" | "changelog.md" | "license")
    {
        return FileRole::Documentation;
    }

    if matches!(
        name.as_str(),
        ".editorconfig"
            | ".gitignore"
            | "cargo.toml"
            | "cargo.lock"
            | "package.json"
            | "pyproject.toml"
            | "makefile"
            | "cmakelists.txt"
            | "dockerfile"
            | "go.mod"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
    ) {
        return FileRole::Configuration;
    }

    if let Some(language) = language {
        if is_test_path(path, language) {
            return FileRole::Test;
        }

        if language_role(language.id) == Some(LanguageRole::Auxiliary) {
            return FileRole::Auxiliary;
        }
    }

    FileRole::Source
}

pub fn line_count(path: &Path) -> usize {
    line_count_up_to(path, MAX_COUNTED_BYTES)
}

fn line_count_up_to(path: &Path, limit: u64) -> usize {
    let Ok(file) = fs::File::open(path) else {
        return 0;
    };

    let mut file = file.take(limit);

    let mut count = 0;
    let mut buffer = [0; 65_536];

    loop {
        let Ok(bytes) = std::io::Read::read(&mut file, &mut buffer) else {
            return count;
        };

        if bytes == 0 {
            return count;
        }

        count += buffer[..bytes]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count();
    }
}
