//! Git, run inside a repository that is not trusted.
//!
//! A scanned folder brings its own Git configuration, and Git runs programs that the
//! configuration names: a file system monitor, hooks, content filters, a signature checker,
//! and the transport of a remote that a partial clone fetches from on demand. Every Git
//! command of the analyzers goes through this module, which switches each of them off.

use std::path::Path;
use std::process::Command;

#[cfg(windows)]
const NO_HOOKS: &str = "core.hooksPath=NUL";

#[cfg(not(windows))]
const NO_HOOKS: &str = "core.hooksPath=/dev/null";

const SAFE_SETTINGS: &[&str] = &[
    "core.fsmonitor=false",
    NO_HOOKS,
    "log.showSignature=false",
    "protocol.allow=never",
    // A folder that only looks like the inside of `.git` must not be taken for a repository.
    "safe.bareRepository=explicit",
];

const FILTER_PROGRAMS: &str = r"^filter\..*\.(clean|smudge|process)$";

pub fn git(root: &Path) -> Command {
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

/// Whether the working tree differs from the last commit.
///
/// Comparing a file with the index runs the content filter that the attributes of the
/// repository pick for it, so the filters that the repository itself defines are emptied
/// first. Filters from the user's own configuration, such as Git LFS, stay.
pub fn is_dirty(root: &Path) -> bool {
    let mut command = git(root);

    for setting in repository_filter_settings(root) {
        command.args(["-c", &format!("{setting}=")]);
    }

    command
        .args(["status", "--porcelain", "--ignore-submodules=all"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .is_some_and(|output| !output.stdout.is_empty())
}

fn repository_filter_settings(root: &Path) -> Vec<String> {
    let output = git(root)
        .args(["config", "--show-scope", "--name-only", "--get-regexp"])
        .arg(FILTER_PROGRAMS)
        .output();

    let Ok(output) = output else {
        return Vec::new();
    };

    filter_settings_of_repository(&String::from_utf8_lossy(&output.stdout))
}

fn filter_settings_of_repository(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(scope, _)| matches!(*scope, "local" | "worktree"))
        .map(|(_, name)| name.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_filters_that_the_repository_defines() {
        let listing =
            "global\tfilter.lfs.clean\nlocal\tfilter.evil.clean\nworktree\tfilter.other.process\n";

        assert_eq!(
            filter_settings_of_repository(listing),
            ["filter.evil.clean", "filter.other.process"]
        );
    }
}
