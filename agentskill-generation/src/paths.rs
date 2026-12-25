//! Decides which words of a document are paths, and which of those lead nowhere.
//!
//! A path that is reported by mistake stops somebody whose document is right, so what can mean
//! something else gives no finding. The rules are in `agentskill-docs/validation.md`.
use std::cell::{Cell, OnceCell};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use agentskill_analyzers::{GitFailure, git_output, ignored_paths};
use agentskill_core::error::{AgentskillError, Result};
use agentskill_core::fs::{
    MAX_FILE_BYTES, Place, entries, has_file, locate, locate_with_steps, read_repo_text,
};

use crate::markdown::Parts;

/// Endings of common kinds of files.
const FILE_ENDINGS: &[&str] = &[
    "adoc",
    "asm",
    "astro",
    "avif",
    "awk",
    "bash",
    "bat",
    "bazel",
    "bib",
    "bicep",
    "bzl",
    "c",
    "cc",
    "cfg",
    "cjs",
    "clj",
    "cljc",
    "cljs",
    "cmake",
    "cmd",
    "coffee",
    "conf",
    "cpp",
    "cr",
    "cs",
    "csproj",
    "css",
    "csv",
    "cts",
    "cue",
    "cxx",
    "dart",
    "diff",
    "edn",
    "ejs",
    "el",
    "elm",
    "erb",
    "erl",
    "ex",
    "exs",
    "f90",
    "fish",
    "frag",
    "fs",
    "fsx",
    "gd",
    "gemspec",
    "gif",
    "glsl",
    "go",
    "gradle",
    "graphql",
    "h",
    "haml",
    "hbs",
    "hcl",
    "hh",
    "hpp",
    "hrl",
    "hs",
    "html",
    "hxx",
    "ico",
    "inc",
    "ini",
    "ipynb",
    "java",
    "jinja",
    "jl",
    "jpeg",
    "jpg",
    "js",
    "json",
    "json5",
    "jsonc",
    "jsonl",
    "jsonnet",
    "jsx",
    "kt",
    "kts",
    "less",
    "liquid",
    "lisp",
    "lock",
    "lua",
    "m",
    "md",
    "mdx",
    "mjs",
    "mk",
    "ml",
    "mli",
    "mm",
    "move",
    "mp3",
    "mp4",
    "mts",
    "mustache",
    "nim",
    "nix",
    "njk",
    "odt",
    "org",
    "pas",
    "patch",
    "pdf",
    "php",
    "pl",
    "plist",
    "pm",
    "png",
    "podspec",
    "prisma",
    "properties",
    "proto",
    "ps1",
    "psd1",
    "psm1",
    "pug",
    "py",
    "pyi",
    "pyx",
    "qmd",
    "r",
    "rake",
    "rb",
    "rego",
    "rmd",
    "rs",
    "rst",
    "s",
    "sass",
    "sbt",
    "scala",
    "scm",
    "scss",
    "sh",
    "sln",
    "snap",
    "sol",
    "sql",
    "styl",
    "sv",
    "svelte",
    "svg",
    "swift",
    "tcl",
    "tex",
    "tf",
    "tfvars",
    "thrift",
    "toml",
    "ts",
    "tsv",
    "tsx",
    "ttf",
    "twig",
    "txt",
    "v",
    "vb",
    "vert",
    "vhd",
    "vue",
    "wasm",
    "wat",
    "wav",
    "webm",
    "webp",
    "wgsl",
    "woff",
    "woff2",
    "xml",
    "xsd",
    "yaml",
    "yml",
    "zig",
    "zon",
    "zsh",
];

/// Endings that an import can write for a file of another kind: `index.js` for `index.ts`.
const SOURCES_OF_SCRIPTS: &[(&str, &[&str])] = &[
    ("js", &["ts", "tsx", "jsx"]),
    ("jsx", &["tsx"]),
    ("mjs", &["mts"]),
    ("cjs", &["cts"]),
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

/// Words that only an example has in the name of a file or folder.
const EXAMPLE_WORDS: &[&str] = &["baz", "example", "foo", "foobar", "qux"];

/// The same, but only at the start: `my-app` is an example, and `nav-bar` is not.
const FIRST_EXAMPLE_WORDS: &[&str] = &["bar", "my", "some", "your"];

/// No path that somebody writes in a document is longer.
const MAX_LENGTH: usize = 500;

/// More entries than this are not listed, and then nothing is said about them.
const MAX_ENTRIES: usize = 100_000;

/// How much work goes into the paths of all documents, counted in names that are compared. After
/// that, nothing more is said about them.
const MAX_WORK: usize = 20_000_000;

/// Looking at one part of a path on the disk takes about as long as this many comparisons.
const WORK_OF_A_STEP: usize = 100;

const WITHOUT_GIT: &str = "missing paths are not reported, because Git is not installed and \
    cannot tell which of them it ignores";

const WITHOUT_SAFE_GIT: &str = "missing paths are not reported, because Git failed or cannot be \
    asked safely which of them it ignores, such as in a repository that keeps its Git data elsewhere";

/// The files and folders below the root.
#[derive(Default)]
struct Listing {
    /// Their paths, by the last part.
    entries: HashMap<String, Vec<String>>,
    /// The links to folders, whose content is not listed, in the same way.
    links: HashMap<String, Vec<String>>,
    link_paths: HashSet<String>,
    count: usize,
}

pub(crate) struct Repository {
    root: PathBuf,
    listing: OnceCell<Option<Listing>>,
    submodules: OnceCell<HashSet<String>>,
    work: Cell<usize>,
    git_failure: Cell<Option<GitFailure>>,
    is_failure_told: Cell<bool>,
}

impl Repository {
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            listing: OnceCell::new(),
            submodules: OnceCell::new(),
            work: Cell::new(0),
            git_failure: Cell::new(None),
            is_failure_told: Cell::new(false),
        }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Whether something is at this path. One that leads out of the repository counts as there,
    /// whatever is outside, because it cannot be judged from here.
    pub(crate) fn has(&self, path: &Path) -> bool {
        self.place(path) != Place::Missing
    }

    /// Like `locate`, until the work is used up. Then nothing can be judged any more.
    fn place(&self, path: &Path) -> Place {
        if !self.spend(0) {
            return Place::Outside;
        }

        let (place, steps) = locate_with_steps(&self.root, path);

        self.spend(steps * WORK_OF_A_STEP);
        place
    }

    /// Whether there is work left after this.
    fn spend(&self, work: usize) -> bool {
        self.work.set(self.work.get().saturating_add(work));
        self.work.get() < MAX_WORK
    }

    /// Why missing paths are not reported, for the first document in which that matters.
    pub(crate) fn take_unchecked_reason(&self) -> Option<&'static str> {
        let failure = self.git_failure.get()?;

        (!self.is_failure_told.replace(true)).then_some(match failure {
            GitFailure::NoProgram => WITHOUT_GIT,
            _ => WITHOUT_SAFE_GIT,
        })
    }

    /// Whether there is a document to read. A link out of the repository counts, so that reading
    /// it says what is wrong.
    pub(crate) fn has_document(&self, path: &Path) -> bool {
        has_file(&self.root, path) || locate(&self.root, path) == Place::Outside
    }

    fn is_file_inside(&self, path: &Path) -> bool {
        matches!(self.place(path), Place::Inside(path) if has_file(&self.root, &path))
    }

    pub(crate) fn read(&self, path: &Path) -> Result<String> {
        match locate(&self.root, path) {
            Place::Inside(path) => Ok(read_repo_text(&self.root, &path, MAX_FILE_BYTES)?),

            Place::Outside => Err(AgentskillError::InvalidPath(format!(
                "{} leads out of the repository",
                path.strip_prefix(&self.root).unwrap_or(path).display()
            ))),

            Place::Missing => Err(std::io::Error::from(std::io::ErrorKind::NotFound).into()),
        }
    }

    /// `None` when there are too many files.
    fn listing(&self) -> Option<&Listing> {
        self.listing
            .get_or_init(|| {
                let mut listing = Listing::default();

                listing.add(self, &self.root, "").then_some(listing)
            })
            .as_ref()
    }

    /// Whether a file or folder somewhere has this path at its end, or may have it.
    pub(crate) fn has_ending(&self, ending: &str) -> bool {
        self.listing().is_none_or(|listing| {
            !self.spend(listing.count_of(ending))
                || listing.matching(ending).next().is_some()
                || self.is_behind_link(listing, ending)
        })
    }

    /// Whether `src/a.rs` is in a link such as `crates/src`, whose content is not listed.
    fn is_behind_link(&self, listing: &Listing, ending: &str) -> bool {
        folders_of(ending).any(|folder| {
            let name = folder.rsplit('/').next().unwrap_or(folder);
            let rest = ending[folder.len()..].trim_start_matches('/');
            let links = listing.links.get(name).map_or(&[][..], Vec::as_slice);

            !self.spend(links.len())
                || links
                    .iter()
                    .filter(|link| is_ending(link, folder))
                    .any(|link| self.has(&self.root.join(link).join(rest)))
        })
    }

    /// The files with one of these names, from the root.
    pub(crate) fn files_named(&self, names: &[&str]) -> Vec<PathBuf> {
        let Some(listing) = self.listing() else {
            return Vec::new();
        };

        names
            .iter()
            .flat_map(|name| listing.matching(name))
            .map(|path| self.root.join(path))
            .collect()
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

    /// The folders of other repositories in this one, also without their files.
    fn submodules(&self) -> &HashSet<String> {
        self.submodules.get_or_init(|| {
            let named = self
                .read(&self.root.join(".gitmodules"))
                .unwrap_or_default();

            let named = named
                .lines()
                .filter_map(|line| {
                    line.trim()
                        .strip_prefix("path")?
                        .trim_start()
                        .strip_prefix('=')
                })
                .map(|path| path.trim().trim_matches('"').to_string());

            // One can be in the index without a line in that file.
            let index = git_output(&self.root, &["ls-files", "--stage", "-z"])
                .map(|output| String::from_utf8_lossy(&output).into_owned())
                .unwrap_or_default();

            let linked = index
                .split('\0')
                .filter(|entry| entry.starts_with("160000 "))
                .filter_map(|entry| entry.split_once('\t'))
                .map(|(_, path)| path.to_string());

            named.chain(linked).collect()
        })
    }

    /// Whether the files of this path can be missing here, and be there for others.
    fn is_elsewhere(&self, path: &str) -> bool {
        if path
            .split('/')
            .any(|part| GENERATED_FOLDERS.contains(&part))
        {
            return true;
        }

        let Some(listing) = self.listing() else {
            return true;
        };

        folders_of(path).any(|folder| {
            self.submodules().contains(folder)
                || listing.is_link(folder)
                || self.has(&self.root.join(folder).join(".git"))
        })
    }

    /// The paths that Git ignores, or `None` when there is a repository and Git cannot tell.
    fn ignored(&self, paths: &[&str]) -> Option<HashSet<String>> {
        if paths.is_empty() {
            return Some(HashSet::new());
        }

        if self.git_failure.get().is_some() {
            return None;
        }

        match ignored_paths(&self.root, paths) {
            Ok(ignored) => Some(ignored),
            Err(GitFailure::NoRepository) => Some(HashSet::new()),

            Err(failure) => {
                self.git_failure.set(Some(failure));
                None
            }
        }
    }
}

impl Listing {
    fn add(&mut self, repository: &Repository, folder: &Path, prefix: &str) -> bool {
        for child in entries(&repository.root, folder) {
            let name = child.file_name().to_string_lossy().into_owned();
            let path = format!("{prefix}{name}");
            let kind = child.file_type();
            let is_folder = kind.as_ref().is_ok_and(|kind| kind.is_dir());

            if is_folder && GENERATED_FOLDERS.contains(&name.as_str()) {
                continue;
            }

            // Only a link to a file in the repository is known to hold nothing.
            let is_open_link = kind.is_ok_and(|kind| kind.is_symlink())
                && !repository.is_file_inside(&child.path());

            if is_open_link {
                self.links
                    .entry(name.clone())
                    .or_default()
                    .push(path.clone());

                self.link_paths.insert(path.clone());
            }

            self.entries.entry(name).or_default().push(path.clone());
            self.count += 1;

            if self.count > MAX_ENTRIES
                || is_folder && !self.add(repository, &child.path(), &format!("{path}/"))
            {
                return false;
            }
        }

        true
    }

    fn is_link(&self, path: &str) -> bool {
        self.link_paths.contains(path)
    }

    /// How many entries have the same last part.
    fn count_of(&self, ending: &str) -> usize {
        let name = ending.rsplit('/').next().unwrap_or(ending);

        self.entries.get(name).map_or(0, Vec::len)
    }

    fn matching<'a>(&'a self, ending: &'a str) -> impl Iterator<Item = &'a str> {
        let name = ending.rsplit('/').next().unwrap_or(ending);

        self.entries
            .get(name)
            .into_iter()
            .flatten()
            .map(String::as_str)
            .filter(move |entry| is_ending(entry, ending))
    }
}

fn is_ending(path: &str, ending: &str) -> bool {
    path.strip_suffix(ending)
        .is_some_and(|before| before.is_empty() || before.ends_with('/'))
}

/// `a`, `a/b`, and `a/b/c` for `a/b/c`.
fn folders_of(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/')
        .map(|(end, _)| &path[..end])
        .chain([path])
}

/// The paths that a document names, each once and in their order.
pub(crate) fn referenced(repository: &Repository, folder: &Path, parts: &Parts) -> Vec<String> {
    let code = code_paths(repository, folder, parts).map(|word| word.to_string());
    let links = parts
        .links
        .iter()
        .filter_map(|link| link_path(repository, folder, link))
        .map(|(link, _)| link);

    let mut seen = HashSet::new();

    code.chain(links)
        .filter(|path| seen.insert(path.clone()))
        .collect()
}

/// The paths of a document that lead nowhere, each once and in their order.
pub(crate) fn missing(repository: &Repository, folder: &Path, parts: &Parts) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut reported = HashSet::new();

    // Each path as it is written, and what it can be from the root.
    let mut suspects = Vec::<(String, Vec<String>)>::new();

    for word in code_paths(repository, folder, parts) {
        if seen.insert(word.to_string())
            && let Some(candidates) = missing_code_path(repository, folder, word)
        {
            reported.insert(word.to_string());
            suspects.push((word.to_string(), candidates));
        }
    }

    for link in &parts.links {
        if let Some((link, target)) = link_path(repository, folder, link)
            && !reported.contains(&link)
            && !repository.has(&repository.root.join(&target))
            && !repository.is_elsewhere(&target)
        {
            reported.insert(link.clone());
            suspects.push((link, vec![target]));
        }
    }

    let questions = suspects
        .iter()
        .flat_map(|(_, candidates)| candidates)
        .map(String::as_str)
        .collect::<Vec<_>>();

    // Without the answer of Git, each of them can be right.
    let Some(ignored) = repository.ignored(&questions) else {
        return Vec::new();
    };

    suspects
        .into_iter()
        .filter(|(_, candidates)| !candidates.iter().any(|path| ignored.contains(path)))
        .map(|(path, _)| path)
        .collect()
}

fn code_paths<'a>(
    repository: &'a Repository,
    folder: &'a Path,
    parts: &'a Parts,
) -> impl Iterator<Item = &'a str> {
    parts
        .code
        .iter()
        .filter_map(|code| path_word(code))
        .filter(move |word| is_path(repository, folder, word))
}

/// The one word of a code span, without the line number that can follow a file.
fn path_word(code: &str) -> Option<&str> {
    let word = code.strip_prefix("./").unwrap_or(code);

    if word.is_empty() || word.len() > MAX_LENGTH || word.contains(char::is_whitespace) {
        return None;
    }

    let word = match word.split_once([':', '#']) {
        Some((path, line)) if line.starts_with(|first: char| first.is_ascii_digit()) => path,
        Some((path, anchor)) if word.contains('#') && !anchor.is_empty() => path,
        Some(_) => return None,
        None => word,
    };

    // Addresses, packages, variables, patterns, placeholders, and files outside the repository.
    // A pattern often names what must not be there: "Never commit `**/*.pem`".
    let is_other = word.starts_with(['~', '/', '-', '!'])
        || word.contains([
            '@', '$', '%', '<', '>', '(', ')', '|', '&', ';', '=', '"', '\'', '\\', '+', '^', '*',
            '?', '[', ']', '{', '}', ',',
        ])
        || word.contains("...")
        || PLACEHOLDERS.iter().any(|text| word.contains(text))
        || word.split('/').any(is_example);

    (!is_other).then_some(word)
}

/// Whether a file or folder is called like one in an example, such as `foo.ts` or `MyApp.tsx`.
fn is_example(name: &str) -> bool {
    let mut words = vec![String::new()];
    let mut after_small = false;

    for character in name.chars() {
        if !character.is_alphanumeric() || after_small && character.is_uppercase() {
            words.push(String::new());
        }

        if character.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.extend(character.to_lowercase());
        }

        after_small = character.is_lowercase();
    }

    words.retain(|word| !word.is_empty());

    words
        .iter()
        .any(|word| EXAMPLE_WORDS.contains(&word.as_str()))
        || words
            .first()
            .is_some_and(|word| FIRST_EXAMPLE_WORDS.contains(&word.as_str()))
}

fn is_path(repository: &Repository, folder: &Path, word: &str) -> bool {
    // `config.toml` can be a file that a program reads elsewhere.
    let Some((first, _)) = word.split_once('/') else {
        return false;
    };

    // `example.com/file.md` is an address, and `owner/name.js` a project.
    let first_exists =
        repository.has(&folder.join(first)) || repository.has(&repository.root.join(first));

    if has_file_ending(word) {
        return first_exists || SOURCE_FOLDERS.contains(&first);
    }

    // `docs/new-page` can be a branch, and `and/or` is text.
    first_exists && word.ends_with('/')
}

fn has_file_ending(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ending)| FILE_ENDINGS.contains(&ending))
}

/// What a path can be from the root, when it is nowhere. `None` when it is there or may be.
fn missing_code_path(repository: &Repository, folder: &Path, word: &str) -> Option<Vec<String>> {
    // One that leaves the repository cannot be judged.
    let own = repository.relative(folder, word)?;

    // Documents name files from their own folder and from the root.
    let mut candidates = vec![own];

    if let Some(path) = repository.relative(repository.root(), word)
        && !candidates.contains(&path)
    {
        candidates.push(path);
    }

    let word = word.trim_end_matches('/');

    // `src/lib.rs` can be the one of a package that the sentence names.
    let is_there = |ending: Option<&str>| {
        let other = |path: &str| match (ending, path.rsplit_once('.')) {
            (Some(ending), Some((stem, _))) => format!("{stem}.{ending}"),
            _ => path.to_string(),
        };

        candidates
            .iter()
            .any(|path| repository.has(&repository.root.join(other(path))))
            || repository.has_ending(&other(word))
    };

    let sources = SOURCES_OF_SCRIPTS
        .iter()
        .find(|(script, _)| {
            word.rsplit_once('.')
                .is_some_and(|(_, ending)| ending == *script)
        })
        .map_or(&[][..], |(_, sources)| sources);

    let is_found = is_there(None)
        || sources.iter().any(|source| is_there(Some(source)))
        || candidates.iter().any(|path| repository.is_elsewhere(path));

    (!is_found).then_some(candidates)
}

/// The path of a link as it is written, and from the root. `None` for everything else.
fn link_path(repository: &Repository, folder: &Path, link: &str) -> Option<(String, String)> {
    let path = link.split(['#', '?']).next().unwrap_or_default();

    let is_other = path.is_empty()
        || path.len() > MAX_LENGTH
        || path.starts_with("//")
        || path.contains([':', '<', '>', '{', '}', '$', '*', '\\'])
        || path.contains("...")
        || PLACEHOLDERS.iter().any(|text| path.contains(text))
        || path.split('/').any(is_example);

    if is_other {
        return None;
    }

    let path = decode(path);

    // GitHub reads a leading slash from the root of the repository.
    let target = match path.strip_prefix('/') {
        Some(rest) => repository.relative(repository.root(), rest)?,
        None => repository.relative(folder, &path)?,
    };

    // `/docs/` can be a page of a website, `../../issues` one of GitHub, and `[0](a.b)` code.
    let is_folder = !path.starts_with('/')
        && path.contains('/')
        && target
            .split_once('/')
            .is_some_and(|(first, _)| repository.has(&repository.root.join(first)));

    (has_file_ending(&path) || is_folder).then_some((path, target))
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

    String::from_utf8_lossy(&bytes).replace('\0', "")
}

fn path_code(text: &[u8]) -> Option<u8> {
    let digits = std::str::from_utf8(text.get(..2)?).ok()?;

    u8::from_str_radix(digits, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_are_known_by_their_name() {
        for name in [
            "foo.test.ts",
            "FooBar.tsx",
            "MyComponent.tsx",
            "my-app",
            "example.md",
            "bar.rs",
        ] {
            assert!(is_example(name), "{name}");
        }

        for name in ["nav-bar.tsx", "examples", "mysql.rs", "food.ts"] {
            assert!(!is_example(name), "{name}");
        }
    }

    #[test]
    fn links_are_decoded() {
        assert_eq!(decode("a%20b.md"), "a b.md");
        assert_eq!(decode("100%.md"), "100%.md");
    }
}
