//! Looks for the support of commands that a document names.
use std::path::Path;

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

/// The commands of a document that the repository does not support, each once.
pub(crate) fn unsupported(repository: &Repository, folder: &Path, parts: &Parts) -> Vec<String> {
    let mut found = Vec::new();

    let blocks = parts
        .blocks
        .iter()
        .filter(|block| matches!(block.language.as_str(), "bash" | "sh"))
        .flat_map(|block| simple_lines(&block.lines));

    for command in parts.code.iter().map(String::as_str).chain(blocks) {
        let Some(words) = simple_command(command) else {
            continue;
        };

        let command = words.join(" ");

        if !found.contains(&command) && !is_supported(repository, folder, &words) {
            found.push(command);
        }
    }

    found
}

/// The lines of a script up to the first one after which the folder or the meaning is unclear.
fn simple_lines(lines: &[String]) -> impl Iterator<Item = &str> {
    let mut continued = false;

    lines
        .iter()
        .map(|line| line.trim())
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

fn is_supported(repository: &Repository, folder: &Path, words: &[&str]) -> bool {
    match words[0] {
        "make" => {
            // An option can name another folder or file.
            words[1..].iter().any(|word| word.starts_with('-'))
                || make_targets_exist(repository, folder, &words[1..])
        }
        "cargo" => {
            words[1].starts_with(['-', '+'])
                || CARGO_WITHOUT_PROJECT.contains(&words[1])
                || repository.has_ending("Cargo.toml")
        }
        _ => true,
    }
}

fn make_targets_exist(repository: &Repository, folder: &Path, targets: &[&str]) -> bool {
    // A nested document can mean its own Makefile or the one at the root.
    [folder, repository.root()].into_iter().any(|folder| {
        if MAKEFILE_SOURCES
            .iter()
            .any(|name| folder.join(name).exists())
        {
            return true;
        }

        let content = MAKEFILES
            .iter()
            .find_map(|name| std::fs::read_to_string(folder.join(name)).ok());

        content.is_some_and(|content| {
            read_targets(&content).is_none_or(|known| {
                targets.iter().all(|target| {
                    known.iter().any(|name| name == target) || folder.join(target).exists()
                })
            })
        })
    })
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
