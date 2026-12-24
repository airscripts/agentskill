//! Decides which words of a document are paths, and which of those lead nowhere.
//!
//! A path that is reported by mistake stops somebody whose document is right, so every doubt
//! ends without a finding. The rules are in `agentskill-docs/validation.md`.
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use crate::markdown::Parts;

/// Endings that make a word with a folder a path.
const FILE_ENDINGS: &[&str] = &[
    "astro",
    "bash",
    "c",
    "cc",
    "cfg",
    "cjs",
    "cmake",
    "conf",
    "cpp",
    "cs",
    "css",
    "csv",
    "cts",
    "dart",
    "env",
    "erl",
    "ex",
    "exs",
    "fish",
    "go",
    "gradle",
    "graphql",
    "h",
    "hpp",
    "hs",
    "html",
    "ini",
    "java",
    "jl",
    "js",
    "json",
    "jsonc",
    "jsonl",
    "jsx",
    "kt",
    "kts",
    "less",
    "lock",
    "lua",
    "m",
    "md",
    "mdx",
    "mjs",
    "ml",
    "mts",
    "nix",
    "pdf",
    "php",
    "pl",
    "png",
    "properties",
    "proto",
    "ps1",
    "py",
    "pyi",
    "r",
    "rb",
    "rs",
    "sass",
    "scala",
    "scss",
    "sh",
    "sql",
    "svelte",
    "svg",
    "swift",
    "tcl",
    "tf",
    "toml",
    "ts",
    "tsx",
    "txt",
    "vue",
    "xml",
    "yaml",
    "yml",
    "zig",
    "zsh",
];

/// Folders of a source tree. A path that starts with one belongs to the repository even when the
/// folder is gone, while `data/users.json` can be a file that a program writes elsewhere.
const SOURCE_FOLDERS: &[&str] = &[
    ".github", "app", "crates", "docs", "examples", "lib", "packages", "scripts", "src", "test",
    "tests",
];

/// Folders that tools fill, so a fresh checkout does not have them.
const GENERATED_FOLDERS: &[&str] = &[
    ".git",
    ".next",
    ".venv",
    "__pycache__",
    "build",
    "coverage",
    "dist",
    "node_modules",
    "out",
    "target",
    "vendor",
    "venv",
];

/// Words that stand for something else in the name of a file.
const PLACEHOLDERS: &[&str] = &["NNN", "X.Y", "XXX", "YYYY", "path/to/"];

/// More entries than this are not listed, and then nothing is said about them.
const MAX_ENTRIES: usize = 100_000;

pub(crate) struct Repository {
    root: PathBuf,
    entries: OnceCell<Option<BTreeSet<String>>>,
}

impl Repository {
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            entries: OnceCell::new(),
        }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Every file and folder, relative to the root. `None` when there are too many.
    fn entries(&self) -> Option<&BTreeSet<String>> {
        self.entries
            .get_or_init(|| {
                let mut entries = BTreeSet::new();

                list(&self.root, "", &mut entries).then_some(entries)
            })
            .as_ref()
    }

    /// Whether a file has this name, or a file or folder ends with these folders.
    pub(crate) fn has_ending(&self, ending: &str) -> bool {
        let suffix = format!("/{ending}");

        self.entries().is_none_or(|entries| {
            entries
                .iter()
                .any(|entry| entry == ending || entry.ends_with(&suffix))
        })
    }

    /// The part of a path below the root, or `None` when it leaves the repository.
    fn relative(&self, folder: &Path, path: &str) -> Option<String> {
        let mut parts = Vec::new();
        let start = folder.strip_prefix(&self.root).ok()?;

        for component in start.join(path).components() {
            match component {
                Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
                Component::CurDir => {}
                Component::ParentDir => {
                    parts.pop()?;
                }
                Component::RootDir | Component::Prefix(_) => return None,
            }
        }

        Some(parts.join("/"))
    }

    fn is_generated(&self, relative: &str) -> bool {
        relative
            .split('/')
            .any(|part| GENERATED_FOLDERS.contains(&part))
            || Command::new("git")
                .arg("-C")
                .arg(&self.root)
                .args(["check-ignore", "--quiet", "--", relative])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
    }
}

fn list(folder: &Path, prefix: &str, entries: &mut BTreeSet<String>) -> bool {
    let Ok(children) = std::fs::read_dir(folder) else {
        return true;
    };

    for child in children.flatten() {
        let name = child.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}{name}");
        let is_folder = child.file_type().is_ok_and(|kind| kind.is_dir());

        if is_folder && GENERATED_FOLDERS.contains(&name.as_str()) {
            continue;
        }

        entries.insert(path.clone());

        if entries.len() > MAX_ENTRIES
            || is_folder && !list(&child.path(), &format!("{path}/"), entries)
        {
            return false;
        }
    }

    true
}

/// The paths that a document names, each once and in their order.
pub(crate) fn referenced(repository: &Repository, folder: &Path, parts: &Parts) -> Vec<String> {
    let mut found = Vec::new();

    let code = parts.code.iter().filter_map(|code| {
        let word = path_word(code)?;

        is_path(repository, folder, word).then(|| word.to_string())
    });

    for path in code.chain(parts.links.iter().filter_map(|link| link_path(link))) {
        if !found.contains(&path) {
            found.push(path);
        }
    }

    found
}

/// The paths of a document that lead nowhere.
pub(crate) fn missing(repository: &Repository, folder: &Path, parts: &Parts) -> Vec<String> {
    let mut found = Vec::new();

    for code in &parts.code {
        if let Some(word) = path_word(code)
            && !found.contains(&word.to_string())
            && is_path(repository, folder, word)
            && !code_path_exists(repository, folder, word)
        {
            found.push(word.to_string());
        }
    }

    for link in parts.links.iter().filter_map(|link| link_path(link)) {
        if !found.contains(&link) && !link_exists(repository, folder, &link) {
            found.push(link);
        }
    }

    found
}

/// The one word of a code span, without the line number that can follow a file.
fn path_word(code: &str) -> Option<&str> {
    let word = code.strip_prefix("./").unwrap_or(code);

    if word.is_empty() || word.contains(char::is_whitespace) {
        return None;
    }

    let word = match word.split_once([':', '#']) {
        Some((path, line)) if line.starts_with(|first: char| first.is_ascii_digit()) => path,
        Some((path, anchor)) if word.contains('#') && !anchor.is_empty() => path,
        Some(_) => return None,
        None => word,
    };

    // Addresses, packages, variables, placeholders, and files outside the repository.
    let is_other = word.starts_with(['~', '/', '-', '!'])
        || word.contains([
            '@', '$', '%', '<', '>', '(', ')', '|', '&', ';', '=', '"', '\'', '\\', '+', '^',
        ])
        || word.contains("...")
        || PLACEHOLDERS.iter().any(|text| word.contains(text))
        || word.contains('{') && !word.contains(',');

    (!is_other).then_some(word)
}

fn is_path(repository: &Repository, folder: &Path, word: &str) -> bool {
    let name = word
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(word);

    // `config.toml` can be a file that a program reads elsewhere.
    let Some((first, _)) = word.split_once('/') else {
        return false;
    };

    // `example.com/file.md` is an address, and `owner/name.js` a project.
    let first_exists =
        is_pattern(first) || folder.join(first).exists() || repository.root.join(first).exists();

    if has_file_ending(name) {
        return first_exists || SOURCE_FOLDERS.contains(&first);
    }

    // `docs/new-page` can be a branch, and `and/or` is text.
    first_exists && (word.ends_with('/') || is_pattern(name))
}

fn has_file_ending(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ending)| FILE_ENDINGS.contains(&ending))
}

fn code_path_exists(repository: &Repository, folder: &Path, word: &str) -> bool {
    // One that leaves the repository cannot be judged.
    let Some(own) = repository.relative(folder, word) else {
        return true;
    };

    // Documents name files from their own folder and from the root.
    let mut candidates = vec![own];
    candidates.extend(repository.relative(repository.root(), word));

    if candidates
        .iter()
        .any(|path| repository.root.join(path).exists())
    {
        return true;
    }

    let word = word.trim_end_matches('/');

    let found = if is_pattern(word) {
        repository.entries().is_none_or(|entries| {
            candidates
                .iter()
                .map(String::as_str)
                .chain([word])
                .any(|pattern| {
                    entries
                        .iter()
                        .any(|entry| ends_with_pattern(pattern, entry))
                })
        })
    } else {
        // `src/lib.rs` can be the one of a package that the sentence names.
        repository.has_ending(word)
    };

    found || candidates.iter().any(|path| repository.is_generated(path))
}

/// The part of a link that names a file, or `None` for an address or a part of the page.
fn link_path(link: &str) -> Option<String> {
    let path = link.split(['#', '?']).next().unwrap_or_default();

    // `/docs/` can be a page of a website, and `[text](url)` shows how to write a link.
    let is_page = path.starts_with('/') && !has_file_ending(path);

    let is_file = path.contains(['/', '.'])
        && !is_page
        && !path.starts_with("//")
        && !path.contains([':', '<', '>', '{', '}', '$', '*', '\\'])
        && !path.contains("...")
        && !PLACEHOLDERS.iter().any(|text| path.contains(text));

    is_file.then(|| decode(path))
}

fn link_exists(repository: &Repository, folder: &Path, link: &str) -> bool {
    // GitHub reads a leading slash from the root of the repository.
    let relative = match link.strip_prefix('/') {
        Some(path) => repository.relative(repository.root(), path),
        None => repository.relative(folder, link),
    };

    relative
        .is_none_or(|path| repository.root.join(&path).exists() || repository.is_generated(&path))
}

/// Reads `%20` and the like.
fn decode(path: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = path.as_bytes();

    while let [first, after @ ..] = rest {
        let code = (*first == b'%').then(|| path_code(after)).flatten();

        bytes.push(code.unwrap_or(*first));
        rest = if code.is_some() { &after[2..] } else { after };
    }

    String::from_utf8_lossy(&bytes).into_owned()
}

fn path_code(text: &[u8]) -> Option<u8> {
    let digits = std::str::from_utf8(text.get(..2)?).ok()?;

    u8::from_str_radix(digits, 16).ok()
}

fn is_pattern(word: &str) -> bool {
    word.contains(['*', '?', '[', '{'])
}

/// Whether a pattern matches an entry, or the end of one from a folder on.
fn ends_with_pattern(pattern: &str, entry: &str) -> bool {
    let entry = entry.split('/').collect::<Vec<_>>();

    alternatives(pattern).iter().any(|pattern| {
        let pattern = pattern.split('/').collect::<Vec<_>>();

        (0..entry.len()).any(|start| matches_folders(&pattern, &entry[start..]))
    })
}

/// `src/{a,b}.rs` is `src/a.rs` and `src/b.rs`.
fn alternatives(pattern: &str) -> Vec<String> {
    let Some((before, rest)) = pattern.split_once('{') else {
        return vec![pattern.to_string()];
    };

    let Some((inside, after)) = rest.split_once('}') else {
        return vec![pattern.to_string()];
    };

    inside
        .split(',')
        .flat_map(|choice| alternatives(&format!("{before}{choice}{after}")))
        .collect()
}

fn matches_folders(pattern: &[&str], entry: &[&str]) -> bool {
    match (pattern, entry) {
        ([], []) => true,
        (["**", rest @ ..], _) => {
            matches_folders(rest, entry)
                || !entry.is_empty() && matches_folders(pattern, &entry[1..])
        }
        ([first, rest @ ..], [name, names @ ..]) => {
            let first = first.chars().collect::<Vec<_>>();
            let name = name.chars().collect::<Vec<_>>();

            matches_name(&first, &name) && matches_folders(rest, names)
        }
        _ => false,
    }
}

fn matches_name(pattern: &[char], name: &[char]) -> bool {
    match pattern {
        [] => name.is_empty(),
        ['*', rest @ ..] => (0..=name.len()).any(|start| matches_name(rest, &name[start..])),
        ['?', rest @ ..] => !name.is_empty() && matches_name(rest, &name[1..]),
        ['[', rest @ ..] => {
            // `[id].astro` is the name of a file, and `[ab].rs` a pattern.
            if name.first() == Some(&'[') && matches_name(rest, &name[1..]) {
                return true;
            }

            let Some(end) = rest.iter().position(|character| *character == ']') else {
                return false;
            };

            !name.is_empty()
                && in_class(&rest[..end], name[0])
                && matches_name(&rest[end + 1..], &name[1..])
        }
        [first, rest @ ..] => name.first() == Some(first) && matches_name(rest, &name[1..]),
    }
}

fn in_class(class: &[char], character: char) -> bool {
    let (negated, mut class) = match class {
        ['!' | '^', rest @ ..] => (true, rest),
        _ => (false, class),
    };

    let mut found = false;

    while let [first, rest @ ..] = class {
        if let ['-', last, after @ ..] = rest {
            found |= (*first..=*last).contains(&character);
            class = after;
        } else {
            found |= *first == character;
            class = rest;
        }
    }

    found != negated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_files_and_folders() {
        for (pattern, entry) in [
            ("src/*.rs", "src/lib.rs"),
            ("src/*.rs", "crates/one/src/lib.rs"),
            ("src/**/*.rs", "src/lib.rs"),
            ("src/**/*.rs", "src/a/b/lib.rs"),
            ("src/{lib,main}.rs", "src/main.rs"),
            ("app/[id].astro", "app/[id].astro"),
            ("src/[a-c]?.rs", "src/b1.rs"),
            ("packages/*", "packages/one"),
        ] {
            assert!(ends_with_pattern(pattern, entry), "{pattern} {entry}");
        }

        for (pattern, entry) in [
            ("src/*.rs", "src/a/lib.rs"),
            ("src/*.rs", "src/lib.ts"),
            ("src/[!a].rs", "src/a.rs"),
        ] {
            assert!(!ends_with_pattern(pattern, entry), "{pattern} {entry}");
        }
    }

    #[test]
    fn links_are_decoded_and_addresses_left_out() {
        assert_eq!(link_path("a%20b.md?x#y").as_deref(), Some("a b.md"));
        assert_eq!(link_path("100%.md").as_deref(), Some("100%.md"));

        for link in [
            "https://a.b/c",
            "mailto:a@b.c",
            "#part",
            "//a.b/c",
            "url",
            "{{ x.y }}",
        ] {
            assert_eq!(link_path(link), None, "{link}");
        }
    }
}
