use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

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
    let resolved = path.canonicalize()?;
    let resolved_root = root.canonicalize()?;

    if !resolved.starts_with(&resolved_root) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path leaves the repository",
        ));
    }

    if !fs::metadata(&resolved)?.is_file() {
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
    let Ok(real_root) = root.canonicalize() else {
        return Place::Missing;
    };

    let Some(mut pending) = inner_names(root, &real_root, path) else {
        return Place::Outside;
    };

    let mut current = real_root.clone();
    let mut links = 0;

    while let Some(name) = pending.pop() {
        if name == ".." {
            if current == real_root {
                return Place::Outside;
            }

            current.pop();
            continue;
        }

        current.push(&name);

        let Ok(metadata) = current.symlink_metadata() else {
            return Place::Missing;
        };

        if !metadata.is_symlink() {
            continue;
        }

        links += 1;

        let Ok(target) = current.read_link() else {
            return Place::Missing;
        };

        if links > MAX_LINKS {
            return Place::Missing;
        }

        // An absolute target starts again at the root, and any other beside the link.
        if target.is_absolute() {
            current.clone_from(&real_root);
        } else {
            current.pop();
        }

        let Some(names) = inner_names(root, &real_root, &target) else {
            return Place::Outside;
        };

        pending.extend(names);
    }

    Place::Inside(current)
}

/// The parts of a path below the root, the first one last. `None` for an absolute path to
/// somewhere else.
fn inner_names(root: &Path, real_root: &Path, path: &Path) -> Option<Vec<OsString>> {
    let path = path
        .strip_prefix(root)
        .or_else(|_| path.strip_prefix(real_root))
        .unwrap_or(path);

    let mut names = Vec::new();

    for component in path.components() {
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

pub fn collect_files(repo: &Path) -> Vec<RepoFile> {
    let mut files = Vec::new();
    collect_into(repo, repo, &mut files);
    files.sort_by(|left, right| left.relative.cmp(&right.relative));
    files
}

fn collect_into(repo: &Path, current: &Path, files: &mut Vec<RepoFile>) {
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
        if path.is_symlink() {
            continue;
        }

        if path.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) {
                collect_into(repo, &path, files);
            }
            continue;
        }

        if !path.is_file() {
            continue;
        }

        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };

        let relative = path
            .strip_prefix(repo)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");

        let text = read_text(&path);
        let language = language_for_content(&path, &text, Some(repo));
        let lines = line_count(&path);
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
    let Ok(mut file) = fs::File::open(path) else {
        return 0;
    };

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
