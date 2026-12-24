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

    git(
        directory.path(),
        &["config", "filter.planted.required", "true"],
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

#[test]
fn a_content_filter_with_an_equals_sign_in_its_name_is_not_run() {
    let directory = committed_repository();
    let marker = directory.path().join("filter-ran");
    let filter = format!("touch {}; cat", marker.display());

    git(directory.path(), &["config", "filter.a=b.clean", &filter]);

    fs::write(
        directory.path().join(".git/info/attributes"),
        "* filter=a=b\n",
    )
    .unwrap();

    fs::write(directory.path().join("main.py"), "print('two')\n").unwrap();

    let output = evidence(directory.path());

    assert_eq!(output["repository"]["dirty"], Value::Bool(true));
    assert!(!marker.exists());
}

#[test]
fn a_pointer_to_the_repository_of_somebody_else_is_not_followed() {
    let other = committed_repository();

    let by_file = tempdir().unwrap();
    let pointer = format!("gitdir: {}\n", other.path().join(".git").display());
    fs::write(by_file.path().join(".git"), pointer).unwrap();

    let by_link = tempdir().unwrap();
    symlink(other.path().join(".git"), by_link.path().join(".git")).unwrap();

    let by_common_folder = committed_repository();
    let common = format!("{}\n", other.path().join(".git").display());
    fs::write(by_common_folder.path().join(".git/commondir"), common).unwrap();

    for directory in [by_file.path(), by_link.path(), by_common_folder.path()] {
        assert_eq!(history(directory)["error"], "not a git repository");
        assert!(evidence(directory)["repository"]["revision"].is_null());
    }
}

#[test]
fn a_linked_worktree_and_a_subfolder_keep_their_repository() {
    let directory = committed_repository();
    let worktrees = tempdir().unwrap();
    let linked = worktrees.path().join("linked");

    fs::create_dir(directory.path().join("nested")).unwrap();

    git(
        directory.path(),
        &["worktree", "add", "--quiet", linked.to_str().unwrap()],
    );

    let revision = evidence(directory.path())["repository"]["revision"].clone();

    assert!(revision.is_string());
    assert_eq!(evidence(&linked)["repository"]["revision"], revision);

    assert_eq!(
        evidence(&directory.path().join("nested"))["repository"]["revision"],
        revision
    );
}

#[test]
fn a_makefile_that_is_a_pipe_or_a_link_outside_is_not_read() {
    let outside = tempdir().unwrap();
    let linked = tempdir().unwrap();
    let piped = tempdir().unwrap();

    fs::write(
        outside.path().join("Makefile"),
        "test:\n\toutside-command\n",
    )
    .unwrap();

    symlink(
        outside.path().join("Makefile"),
        linked.path().join("Makefile"),
    )
    .unwrap();

    let status = Command::new("mkfifo")
        .arg(piped.path().join("Makefile"))
        .status()
        .unwrap();

    assert!(status.success());

    for directory in [linked.path(), piped.path()] {
        fs::write(directory.join("test_main.py"), "def test_one(): pass\n").unwrap();

        let output = agentskill_analyzers::run_one("tests", directory.to_str().unwrap(), None);

        assert!(!output.to_string().contains("outside-command"));
    }
}

fn history(directory: &Path) -> Value {
    agentskill_analyzers::run_one("git", directory.to_str().unwrap(), None)
}

#[test]
fn a_borrowed_object_store_is_not_read() {
    let other = committed_repository();
    let other_git = other.path().join(".git");

    let by_linked_store = tempdir().unwrap();
    let git_dir = by_linked_store.path().join(".git");

    fs::create_dir(&git_dir).unwrap();
    fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    symlink(other_git.join("refs"), git_dir.join("refs")).unwrap();
    symlink(other_git.join("objects"), git_dir.join("objects")).unwrap();

    let by_alternate = committed_repository();
    let alternate = format!("{}\n", other_git.join("objects").display());

    fs::write(
        by_alternate.path().join(".git/objects/info/alternates"),
        alternate,
    )
    .unwrap();

    let by_linked_folder = committed_repository();
    let planted = by_linked_folder.path().join(".git/objects/zz");
    symlink(other_git.join("objects/info"), planted).unwrap();

    for directory in [
        by_linked_store.path(),
        by_alternate.path(),
        by_linked_folder.path(),
    ] {
        assert_eq!(history(directory)["error"], "not a git repository");
        assert!(evidence(directory)["repository"]["revision"].is_null());
    }
}

#[test]
fn a_worktree_pointer_with_a_borrowed_common_folder_is_not_followed() {
    let other = committed_repository();
    let archive = tempdir().unwrap();
    let scanned = archive.path().join("a");
    let planted = archive.path().join("b/g");

    fs::create_dir_all(&scanned).unwrap();
    fs::create_dir_all(&planted).unwrap();

    fs::write(scanned.join(".git"), "gitdir: ../b/g\n").unwrap();
    fs::write(planted.join("HEAD"), "ref: refs/heads/main\n").unwrap();

    fs::write(
        planted.join("gitdir"),
        format!("{}\n", scanned.join(".git").display()),
    )
    .unwrap();

    fs::write(
        planted.join("commondir"),
        format!("{}\n", other.path().join(".git").display()),
    )
    .unwrap();

    assert_eq!(history(&scanned)["error"], "not a git repository");
}

#[test]
fn a_content_filter_with_a_name_that_is_not_text_is_not_run() {
    use std::io::Write;

    let directory = committed_repository();
    let marker = directory.path().join("filter-ran");

    let mut config = fs::OpenOptions::new()
        .append(true)
        .open(directory.path().join(".git/config"))
        .unwrap();

    config
        .write_all(b"[filter \"x\xffy\"]\n\tclean = touch ")
        .unwrap();
    config
        .write_all(marker.to_str().unwrap().as_bytes())
        .unwrap();
    config.write_all(b"; cat\n").unwrap();

    fs::write(
        directory.path().join(".git/info/attributes"),
        b"* filter=x\xffy\n",
    )
    .unwrap();

    fs::write(directory.path().join("main.py"), "print('two')\n").unwrap();

    evidence(directory.path());

    assert!(!marker.exists());
}

#[test]
fn a_worktree_with_a_relative_pointer_keeps_its_repository() {
    let directory = committed_repository();
    let worktrees = tempdir().unwrap();
    let linked = worktrees.path().join("linked");

    git(
        directory.path(),
        &[
            "-c",
            "worktree.useRelativePaths=true",
            "worktree",
            "add",
            "--quiet",
            linked.to_str().unwrap(),
        ],
    );

    assert!(evidence(&linked)["repository"]["revision"].is_string());
}

#[test]
fn a_subfolder_under_a_pointer_to_another_repository_is_not_read() {
    let other = committed_repository();
    let other_git = other.path().join(".git");

    let by_file = tempdir().unwrap();
    let pointer = format!("gitdir: {}\n", other_git.display());

    fs::create_dir(by_file.path().join("sub")).unwrap();
    fs::write(by_file.path().join(".git"), pointer).unwrap();

    let by_common_folder = tempdir().unwrap();
    let planted = by_common_folder.path().join(".git");

    fs::create_dir(by_common_folder.path().join("sub")).unwrap();
    fs::create_dir(&planted).unwrap();
    fs::write(planted.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(
        planted.join("commondir"),
        format!("{}\n", other_git.display()),
    )
    .unwrap();

    for directory in [by_file.path(), by_common_folder.path()] {
        let subfolder = directory.join("sub");

        assert_eq!(history(&subfolder)["error"], "not a git repository");
        assert!(evidence(&subfolder)["repository"]["revision"].is_null());
    }
}

#[test]
fn a_worktree_pointer_that_is_a_pipe_does_not_hang() {
    let directory = committed_repository();
    let worktrees = tempdir().unwrap();
    let linked = worktrees.path().join("linked");

    git(
        directory.path(),
        &["worktree", "add", "--quiet", linked.to_str().unwrap()],
    );

    let pointer = directory.path().join(".git/worktrees/linked/gitdir");
    fs::remove_file(&pointer).unwrap();

    let made = Command::new("mkfifo").arg(&pointer).status().unwrap();
    assert!(made.success());

    assert_eq!(history(&linked)["error"], "not a git repository");
}

#[test]
fn a_submodule_keeps_its_repository() {
    let inner = committed_repository();
    let outer = committed_repository();

    git(
        outer.path(),
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "--quiet",
            "add",
            inner.path().to_str().unwrap(),
            "inner",
        ],
    );

    let submodule = outer.path().join("inner");

    assert!(evidence(&submodule)["repository"]["revision"].is_string());
    assert!(history(&submodule)["error"].is_null());
}

#[test]
fn a_link_to_the_pointer_of_another_worktree_is_not_followed() {
    let other = committed_repository();
    let worktrees = tempdir().unwrap();
    let other_worktree = worktrees.path().join("linked");

    git(
        other.path(),
        &[
            "worktree",
            "add",
            "--quiet",
            other_worktree.to_str().unwrap(),
        ],
    );

    let directory = tempdir().unwrap();
    let subfolder = directory.path().join("sub");

    fs::create_dir(&subfolder).unwrap();
    symlink(other_worktree.join(".git"), directory.path().join(".git")).unwrap();

    for scanned in [directory.path(), subfolder.as_path()] {
        assert_eq!(history(scanned)["error"], "not a git repository");
        assert!(evidence(scanned)["repository"]["revision"].is_null());
    }

    let own_subfolder = other_worktree.join("src");
    fs::create_dir(&own_subfolder).unwrap();

    assert!(evidence(&own_subfolder)["repository"]["revision"].is_string());
}

#[test]
fn ignored_paths_come_only_from_the_patterns_of_the_repository() {
    let outside = tempdir().unwrap();
    let patterns = outside.path().join("patterns");

    fs::write(&patterns, "outside.txt\n").unwrap();

    let by_setting = committed_repository();
    fs::write(by_setting.path().join(".gitignore"), "own.txt\n").unwrap();

    git(
        by_setting.path(),
        &["config", "core.excludesFile", patterns.to_str().unwrap()],
    );

    let ignored =
        agentskill_analyzers::ignored_paths(by_setting.path(), &["outside.txt", "own.txt"]);

    assert_eq!(
        ignored.unwrap().into_iter().collect::<Vec<_>>(),
        ["own.txt"]
    );

    let by_link = committed_repository();
    let exclude = by_link.path().join(".git/info/exclude");

    let _ = fs::remove_file(&exclude);
    symlink(&patterns, &exclude).unwrap();

    assert!(agentskill_analyzers::ignored_paths(by_link.path(), &["outside.txt"]).is_err());
}
