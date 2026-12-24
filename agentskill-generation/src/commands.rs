//! Looks for the support of commands that a document names.
use std::cell::OnceCell;
use std::collections::HashSet;
use std::path::Path;

use agentskill_core::fs::MAX_FILE_BYTES;

use crate::markdown::Parts;
use crate::paths::Repository;

const MAKEFILES: &[&str] = &["GNUmakefile", "makefile", "Makefile"];

/// Files from which a build makes its Makefile.
const MAKEFILE_SOURCES: &[&str] = &[
    "CMakeLists.txt",
    "Makefile.PL",
    "Makefile.am",
    "Makefile.in",
    "configure",
    "configure.ac",
];

/// Cargo commands that need no `Cargo.toml`.
const CARGO_WITHOUT_PROJECT: &[&str] = &[
    "binstall",
    "help",
    "init",
    "install",
    "login",
    "logout",
    "new",
    "search",
    "uninstall",
    "version",
];

/// Languages of a block whose lines are commands.
const SHELLS: &[&str] = &[
    "bash",
    "console",
    "sh",
    "shell",
    "shell-session",
    "shellsession",
    "terminal",
    "zsh",
];

/// The commands of a document that the repository does not support, each once.
pub(crate) fn unsupported(repository: &Repository, folder: &Path, parts: &Parts) -> Vec<String> {
    let blocks = parts
        .blocks
        .iter()
        .filter(|block| SHELLS.contains(&block.language.as_str()))
        .flat_map(|block| simple_lines(&block.lines));

    let make = OnceCell::new();
    let mut seen = HashSet::new();

    parts
        .code
        .iter()
        .map(String::as_str)
        .chain(blocks)
        .filter_map(simple_command)
        .filter(|words| matches!(words[0], "make" | "cargo"))
        .filter(|words| seen.insert(words.join(" ")))
        .filter(|words| {
            if words[0] == "cargo" {
                return !is_supported_by_cargo(repository, words[1]);
            }

            // An option can name another folder or file.
            !words[1..].iter().any(|word| word.starts_with('-'))
                && !make
                    .get_or_init(|| Make::read(repository, folder))
                    .supports(&words[1..])
        })
        .map(|words| words.join(" "))
        .collect()
}

/// The lines of a script up to the first one after which the folder or the meaning is unclear.
fn simple_lines(lines: &[String]) -> impl Iterator<Item = &str> {
    let mut continued = false;
    let has_prompt = lines.iter().any(|line| line.trim_start().starts_with("$ "));

    lines
        .iter()
        .map(|line| line.trim())
        // Beside lines with a prompt, the others are what the commands print.
        .filter(move |line| !has_prompt || line.starts_with("$ "))
        .take_while(|line| {
            let first = line.trim_start_matches("$ ").split_whitespace().next();

            !matches!(first, Some("cd" | "pushd")) && !line.contains("<<")
        })
        .filter(move |line| {
            let is_start = !continued;
            continued = line.ends_with('\\');

            is_start
        })
}

/// The words of a command that is nothing but words.
fn simple_command(command: &str) -> Option<Vec<&str>> {
    let command = command.trim().trim_start_matches("$ ");
    let command = command.split(" #").next().unwrap_or(command);

    let is_simple = !command.contains(|character: char| {
        character.is_control() || "|&;<>$(){}[]`'\"*?=\\#%~".contains(character)
    });

    let words = command.split_whitespace().collect::<Vec<_>>();

    (is_simple && words.len() > 1).then_some(words)
}

fn is_supported_by_cargo(repository: &Repository, command: &str) -> bool {
    command.starts_with(['-', '+'])
        || CARGO_WITHOUT_PROJECT.contains(&command)
        || repository.has_ending("Cargo.toml")
}

/// What the Makefiles of a repository offer to a document.
enum Make<'a> {
    /// It cannot be told from the files.
    Unknown,
    Known {
        targets: HashSet<String>,
        repository: &'a Repository,
        folders: [&'a Path; 2],
    },
}

impl<'a> Make<'a> {
    fn read(repository: &'a Repository, folder: &'a Path) -> Self {
        // A nested document can mean its own Makefile or the one at the root.
        let folders = [folder, repository.root()];
        let mut targets = HashSet::new();
        let mut is_near = false;

        for folder in folders {
            if MAKEFILE_SOURCES
                .iter()
                .any(|name| repository.has(&folder.join(name)))
            {
                return Self::Unknown;
            }

            let makefile = MAKEFILES
                .iter()
                .map(|name| folder.join(name))
                .find(|path| repository.has(path));

            if let Some(makefile) = makefile {
                let Some(found) = targets_of(repository, &makefile) else {
                    return Self::Unknown;
                };

                is_near = true;
                targets.extend(found);
            }
        }

        // The sentence can say in which other folder the command runs.
        let others = repository.files_named(MAKEFILES);

        if !is_near && !others.is_empty() {
            return Self::Unknown;
        }

        targets.extend(
            others
                .iter()
                .filter_map(|path| targets_of(repository, path))
                .flatten(),
        );

        Self::Known {
            targets,
            repository,
            folders,
        }
    }

    fn supports(&self, wanted: &[&str]) -> bool {
        match self {
            Self::Unknown => true,
            Self::Known {
                targets,
                repository,
                folders,
            } => wanted.iter().all(|target| {
                targets.contains(*target)
                    || folders
                        .iter()
                        .any(|folder| repository.has(&folder.join(target)))
            }),
        }
    }
}

/// The targets of a Makefile in the repository, or `None` when they cannot be known: it leads
/// outside, or it is longer than what is read of a file.
fn targets_of(repository: &Repository, path: &Path) -> Option<Vec<String>> {
    let content = repository.read(path).ok()?;

    (content.len() < MAX_FILE_BYTES)
        .then(|| read_targets(&content))
        .flatten()
}

/// The targets of a Makefile, or `None` when reading it is not enough to know them.
fn read_targets(content: &str) -> Option<Vec<String>> {
    let content = content.replace("\\\n", " ");
    let mut targets = Vec::new();

    for line in content.lines() {
        if line.starts_with('\t') || line.trim_start().starts_with('#') {
            continue;
        }

        let first = line.split_whitespace().next().unwrap_or_default();
        let is_included = matches!(first, "include" | "-include" | "sinclude" | "define");

        if is_included || line.contains("$(eval") || line.contains("${eval") {
            return None;
        }

        let Some((names, after)) = line.split_once(':') else {
            continue;
        };

        if names.contains('=') || after.trim_start_matches(':').starts_with('=') {
            continue;
        }

        if names.contains(['$', '%', '*', '?']) || names.trim() == ".DEFAULT" {
            return None;
        }

        targets.extend(names.split_whitespace().map(str::to_string));

        // A phony target needs no rule.
        if names.trim() == ".PHONY" {
            if after.contains('$') {
                return None;
            }

            let phony = after.split('#').next().unwrap_or_default();

            targets.extend(phony.split_whitespace().map(str::to_string));
        }
    }

    Some(targets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_targets_of_a_plain_makefile() {
        let targets = read_targets(
            "NAME := one\nOTHER ?= a:b\n.PHONY: all \\\n  lint # both\n\nall check: build\n\techo no: yes\n\
             docs:: ; true\nprivate: X = y\n",
        );

        assert_eq!(
            targets.unwrap(),
            [".PHONY", "all", "lint", "all", "check", "docs", "private"]
        );
    }

    #[test]
    fn says_nothing_about_other_makefiles() {
        for content in [
            "include rules.mk\n",
            "-include local.mk\n",
            "$(NAME): build\n",
            "%.o: %.c\n",
            "define RULE\nx:\nendef\n",
            "$(eval $(call RULE))\n",
            ".PHONY: $(ALL)\n",
        ] {
            assert_eq!(read_targets(content), None, "{content}");
        }
    }

    #[test]
    fn only_plain_words_are_a_simple_command() {
        assert_eq!(
            simple_command("$ make test # all"),
            Some(vec!["make", "test"])
        );

        for command in [
            "make",
            "make a && make b",
            "make $TARGET",
            "make NAME=x test",
            "make \"a b\"",
        ] {
            assert_eq!(simple_command(command), None, "{command}");
        }
    }

    #[test]
    fn a_block_is_read_until_the_folder_changes() {
        let lines = ["make a", "echo \\", "make b", "cd site", "make c"].map(str::to_string);

        assert_eq!(
            simple_lines(&lines).collect::<Vec<_>>(),
            ["make a", "echo \\"]
        );
    }
}
