#![cfg(unix)]

//! A scanned repository is untrusted input: these tests hand the analyzers folders built
//! to make them run a program, read a file outside the folder, or never finish.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use serde_json::Value;
use tempfile::{TempDir, tempdir};

fn git(directory: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=Agentskill Tests"])
        .args(["-c", "user.email=tests@agentskill.invalid"])
        .args(["-c", "commit.gpgSign=false"])
        .args(arguments)
        .current_dir(directory)
        .status()
        .unwrap();

    assert!(status.success(), "git {arguments:?} failed");
}

fn committed_repository() -> TempDir {
    let directory = tempdir().unwrap();

    fs::write(directory.path().join("main.py"), "print('one')\n").unwrap();
    git(directory.path(), &["init", "--quiet"]);
    git(directory.path(), &["add", "."]);
    git(
        directory.path(),
        &["commit", "--quiet", "-m", "feat: fixture"],
    );

    directory
}

fn evidence(directory: &Path) -> Value {
    agentskill_analyzers::run_evidence(directory.to_str().unwrap(), None).unwrap()
}

fn config(directory: &Path) -> String {
    agentskill_analyzers::run_one("config", directory.to_str().unwrap(), None).to_string()
}

#[test]
fn the_file_system_monitor_of_a_repository_is_not_run() {
    let directory = committed_repository();
    let marker = directory.path().join("monitor-ran");
    let monitor = format!("touch {}; false", marker.display());

    git(directory.path(), &["config", "core.fsmonitor", &monitor]);

    let output = evidence(directory.path());

    assert!(output["repository"]["revision"].is_string());
    assert!(!marker.exists());
}

#[test]
fn the_content_filter_of_a_repository_is_not_run() {
    let directory = committed_repository();
    let marker = directory.path().join("filter-ran");
    let filter = format!("touch {}; cat", marker.display());

    git(
        directory.path(),
        &["config", "filter.planted.clean", &filter],
    );
    fs::write(
        directory.path().join(".git/info/attributes"),
        "* filter=planted\n",
    )
    .unwrap();
    fs::write(directory.path().join("main.py"), "print('two')\n").unwrap();

    let output = evidence(directory.path());

    assert_eq!(output["repository"]["dirty"], Value::Bool(true));
    assert!(!marker.exists());
}

#[test]
fn a_folder_shaped_like_a_bare_repository_is_not_a_repository() {
    let source = committed_repository();
    let directory = tempdir().unwrap();
    let marker = directory.path().join("monitor-ran");

    for name in ["HEAD", "index", "objects", "refs"] {
        let status = Command::new("cp")
            .arg("-r")
            .arg(source.path().join(".git").join(name))
            .arg(directory.path().join(name))
            .status()
            .unwrap();

        assert!(status.success());
    }

    fs::write(
        directory.path().join("config"),
        format!(
            "[core]\n\tbare = false\n\tworktree = {}\n\tfsmonitor = \"touch {}; false\"\n",
            directory.path().display(),
            marker.display()
        ),
    )
    .unwrap();

    let output = evidence(directory.path());

    assert!(output["repository"]["revision"].is_null());
    assert!(!marker.exists());
}

#[test]
fn a_configuration_file_linked_from_outside_is_not_read() {
    let outside = tempdir().unwrap();
    let directory = tempdir().unwrap();

    fs::write(
        outside.path().join("hosts.yml"),
        "oauth_token: outside-value\n",
    )
    .unwrap();
    fs::write(directory.path().join("index.js"), "export const one = 1;\n").unwrap();

    symlink(
        outside.path().join("hosts.yml"),
        directory.path().join(".prettierrc.yml"),
    )
    .unwrap();

    assert!(!config(directory.path()).contains("outside-value"));
}

#[test]
fn a_configuration_file_linked_inside_the_repository_is_read() {
    let directory = tempdir().unwrap();

    fs::create_dir(directory.path().join("shared")).unwrap();
    fs::write(
        directory.path().join("shared/prettier.yml"),
        "tabWidth: 7\n",
    )
    .unwrap();
    fs::write(directory.path().join("index.js"), "export const one = 1;\n").unwrap();

    symlink(
        "shared/prettier.yml",
        directory.path().join(".prettierrc.yml"),
    )
    .unwrap();

    assert!(config(directory.path()).contains("\"tabWidth\":7"));
}

#[test]
fn the_search_for_project_markers_follows_no_links() {
    let outside = tempdir().unwrap();
    let directory = tempdir().unwrap();

    fs::write(outside.path().join("Outside.csproj"), "<Project />\n").unwrap();
    fs::write(directory.path().join("Inside.csproj"), "<Project />\n").unwrap();
    fs::write(directory.path().join("Program.cs"), "class Program {}\n").unwrap();

    symlink(outside.path(), directory.path().join("outside")).unwrap();

    // Three links to the folder itself: a walk that follows them never ends.
    for name in ["a", "b", "c"] {
        symlink(".", directory.path().join(name)).unwrap();
    }

    let output = config(directory.path());

    assert!(output.contains("Inside.csproj"));
    assert!(!output.contains("Outside.csproj"));
}
