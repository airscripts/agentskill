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

    let ignored = |directory: &Path| {
        agentskill_analyzers::ignored_paths(directory, &["outside.txt", "own.txt"])
            .map(|paths| paths.into_iter().collect::<Vec<_>>())
    };

    assert_eq!(ignored(by_setting.path()).unwrap(), ["own.txt"]);

    git(
        by_setting.path(),
        &["config", "core.excludesFile", patterns.to_str().unwrap()],
    );

    assert!(ignored(by_setting.path()).is_err());

    let by_link = committed_repository();
    let exclude = by_link.path().join(".git/info/exclude");

    let _ = fs::remove_file(&exclude);
    symlink(&patterns, &exclude).unwrap();

    assert!(ignored(by_link.path()).is_err());
}

/// The analyzers say the same about a folder with something outside and without it.
fn assert_silent_about_outside(name: &str, directory: &Path, outside: &Path, content: &str) {
    let folder = directory.to_str().unwrap();

    let answers = || {
        [
            agentskill_analyzers::run_evidence(folder, None).unwrap(),
            agentskill_analyzers::run_all(folder, None),
            agentskill_analyzers::run_scopes(folder, None).unwrap(),
        ]
    };

    let without = answers();

    fs::write(outside, content).unwrap();
    assert_eq!(answers(), without, "{name}: a file");

    fs::remove_file(outside).unwrap();
    fs::create_dir_all(outside.join("outside-one")).unwrap();
    fs::create_dir_all(outside.join("outside-two")).unwrap();
    assert_eq!(answers(), without, "{name}: a folder");

    fs::remove_dir_all(outside).unwrap();
}

#[test]
fn links_with_a_known_name_tell_nothing_about_outside() {
    let around = tempdir().unwrap();
    let outside = around.path().join("outside");

    let names = [
        "agentskill.toml",
        "AGENTS.md",
        "AGENTS.reference.md",
        "ruff.toml",
        "black.toml",
        "mypy.ini",
        ".flake8",
        "pyrightconfig.json",
        "tsconfig.json",
        "package.json",
        ".prettierrc",
        "go.mod",
        "Cargo.toml",
        "rustfmt.toml",
        "Gemfile",
        "CMakeLists.txt",
        "Makefile",
        "Podfile",
        "src",
        "packages",
        "services",
        "apps",
        ".editorconfig",
    ];

    for name in names {
        let directory = tempdir().unwrap();

        for file in ["main.py", "main.rb", "main.c", "main.m", "index.ts"] {
            fs::write(directory.path().join(file), "// text\n").unwrap();
        }

        symlink(&outside, directory.path().join(name)).unwrap();
        assert_silent_about_outside(name, directory.path(), &outside, "signature = false\n");
    }
}

#[test]
fn a_linked_service_tells_nothing_about_outside() {
    let around = tempdir().unwrap();
    let outside = around.path().join("outside");
    let directory = tempdir().unwrap();

    fs::create_dir_all(directory.path().join("packages/one")).unwrap();
    fs::create_dir_all(directory.path().join("packages/two")).unwrap();
    symlink("one", directory.path().join("packages/alias")).unwrap();
    symlink(&outside, directory.path().join("packages/linked")).unwrap();

    assert_silent_about_outside("a service", directory.path(), &outside, "text\n");

    let graph = agentskill_analyzers::run_one("graph", directory.path().to_str().unwrap(), None);

    assert_eq!(
        graph["monorepo_boundaries"]["services"],
        serde_json::json!(["alias", "one", "two"])
    );
}

fn assert_no_git(name: &str, directory: &Path) {
    let metadata = &evidence(directory)["repository"];

    assert!(metadata["revision"].is_null(), "{name}");
    assert_eq!(metadata["dirty"], Value::Bool(false), "{name}");
    assert_eq!(
        history(directory)["error"],
        "not a git repository",
        "{name}"
    );

    assert_eq!(
        agentskill_analyzers::ignored_paths(directory, &["a.txt"]),
        Err(agentskill_analyzers::GitFailure::Refused),
        "{name}"
    );
}

#[test]
fn the_files_of_another_folder_are_not_taken_for_the_working_tree() {
    let other = committed_repository();
    fs::write(other.path().join(".gitignore"), "a.txt\n").unwrap();

    let by_setting = committed_repository();
    fs::create_dir(by_setting.path().join("nested")).unwrap();

    git(
        by_setting.path(),
        &["config", "core.worktree", other.path().to_str().unwrap()],
    );

    let by_worktree_setting = committed_repository();
    let place = other.path().to_str().unwrap();

    git(
        by_worktree_setting.path(),
        &["config", "extensions.worktreeConfig", "true"],
    );

    git(
        by_worktree_setting.path(),
        &["config", "--worktree", "core.worktree", place],
    );

    assert_no_git("core.worktree", by_setting.path());
    assert_no_git("a subfolder", &by_setting.path().join("nested"));
    assert_no_git("config.worktree", by_worktree_setting.path());
}

#[test]
fn settings_are_included_only_from_the_repository() {
    let around = tempdir().unwrap();
    let outside = around.path().join("settings");

    fs::write(&outside, "[core]\n\tbare = false\n").unwrap();

    for (name, setting, value) in [
        ("include", "include.path", outside.to_str().unwrap()),
        ("home", "include.path", "~/agentskill-made-up"),
        ("condition", "includeIf.gitdir:/.path", "../../settings"),
        ("references", "extensions.refStorage", "reftable:///made-up"),
    ] {
        let directory = committed_repository();

        git(directory.path(), &["config", setting, value]);
        assert_no_git(name, directory.path());
    }

    let shared = committed_repository();
    fs::write(shared.path().join("shared.cfg"), "[user]\n\tname = One\n").unwrap();
    git(shared.path(), &["config", "include.path", "../shared.cfg"]);

    assert!(evidence(shared.path())["repository"]["revision"].is_string());

    let link = shared.path().join("more.cfg");
    symlink(&outside, &link).unwrap();
    git(shared.path(), &["config", "include.path", "../more.cfg"]);

    assert_no_git("a linked file", shared.path());

    fs::remove_file(&link).unwrap();
    fs::write(&link, "[include]\n\tpath = /made-up\n").unwrap();

    assert_no_git("a file that includes another", shared.path());
}

#[test]
fn a_git_folder_with_links_or_pipes_is_not_read() {
    let other = committed_repository();
    let other_git = other.path().join(".git");

    for name in ["HEAD", "config", "index", "refs", "info"] {
        let directory = committed_repository();
        let path = directory.path().join(".git").join(name);

        fs::rename(&path, directory.path().join("moved")).unwrap();
        symlink(other_git.join(name), &path).unwrap();
        assert_no_git(name, directory.path());
    }

    let by_branch = committed_repository();
    let branch = by_branch.path().join(".git/refs/heads/linked");
    symlink(other_git.join("HEAD"), branch).unwrap();
    assert_no_git("a branch", by_branch.path());

    let by_pipe = committed_repository();
    let head = by_pipe.path().join(".git/HEAD");
    fs::remove_file(&head).unwrap();

    let made = Command::new("mkfifo").arg(&head).status().unwrap();
    assert!(made.success());

    let start = std::time::Instant::now();
    assert_no_git("a pipe", by_pipe.path());
    assert!(start.elapsed().as_secs() < 20);

    let with_hooks = committed_repository();
    let hooks = with_hooks.path().join(".git/hooks");
    let _ = fs::remove_dir_all(&hooks);
    symlink("../main.py", &hooks).unwrap();

    assert!(evidence(with_hooks.path())["repository"]["revision"].is_string());
}

#[test]
fn a_submodule_that_points_elsewhere_does_not_show_in_dirty() {
    let inner = committed_repository();
    let outer = committed_repository();
    let inner_place = inner.path().to_str().unwrap();

    git(
        outer.path(),
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "--quiet",
            "add",
            inner_place,
            "inner",
        ],
    );
    git(outer.path(), &["commit", "--quiet", "-m", "feat: add"]);

    let dirty = || evidence(outer.path())["repository"]["dirty"] == Value::Bool(true);
    let submodule = outer.path().join("inner");

    assert!(!dirty());

    git(
        &submodule,
        &["commit", "--quiet", "--allow-empty", "-m", "feat: move"],
    );
    assert!(dirty());

    let pointer = format!("gitdir: {}\n", inner.path().join(".git").display());
    fs::write(submodule.join(".git"), pointer).unwrap();
    assert!(!dirty());

    git(
        inner.path(),
        &["commit", "--quiet", "--allow-empty", "-m", "feat: other"],
    );
    assert!(!dirty());
}

#[test]
fn patterns_from_outside_do_not_show_in_dirty() {
    let outside = tempdir().unwrap();
    let patterns = outside.path().join("patterns");
    let directory = committed_repository();

    fs::write(directory.path().join("new.txt"), "text\n").unwrap();
    fs::write(&patterns, "new.txt\n").unwrap();

    let place = patterns.to_str().unwrap();
    git(directory.path(), &["config", "core.excludesFile", place]);

    assert_eq!(
        evidence(directory.path())["repository"]["dirty"],
        Value::Bool(true)
    );
}

#[test]
fn a_huge_file_does_not_hold_the_scan_up() {
    let directory = tempdir().unwrap();
    let file = fs::File::create(directory.path().join("main.py")).unwrap();

    file.set_len(40_000_000_000).unwrap();

    let start = std::time::Instant::now();
    evidence(directory.path());

    assert!(start.elapsed().as_secs() < 10);
}

/// A repository in which Git has something to do: changes, new files, filters, two commits, and
/// a submodule.
fn busy_repository() -> TempDir {
    let inner = committed_repository();
    let directory = committed_repository();
    let place = inner.path().to_str().unwrap();

    fs::write(directory.path().join(".gitattributes"), "*.py diff=x\n").unwrap();
    fs::write(directory.path().join(".gitignore"), "a.txt\n").unwrap();

    let add = ["submodule", "--quiet", "add", place, "inner"];
    let allow = ["-c", "protocol.file.allow=always"];

    git(directory.path(), &[&allow[..], &add[..]].concat());
    git(directory.path(), &["add", "."]);
    git(directory.path(), &["commit", "--quiet", "-m", "feat: add"]);

    directory
}

/// What Git answers with a changed file, and with nothing but a new one.
fn git_answers(directory: &Path) -> String {
    let changed = directory.join("main.py");
    let new = directory.join("new.txt");

    fs::write(&changed, "print('three')\n").unwrap();
    let with_change = answers_of_each_use(directory);

    fs::write(&changed, "print('one')\n").unwrap();
    fs::write(&new, "text\n").unwrap();
    let with_new = answers_of_each_use(directory);

    fs::remove_file(new).unwrap();
    with_change + &with_new
}

/// What each use of Git answers, and that none waits for something.
fn answers_of_each_use(directory: &Path) -> String {
    let start = std::time::Instant::now();
    let ignored = agentskill_analyzers::ignored_paths(directory, &["a.txt", "b.txt"]);
    let index = agentskill_analyzers::git_output(directory, &["ls-files", "--stage", "-z"]);

    let answers = format!(
        "{} {} {ignored:?} {index:?}",
        evidence(directory)["repository"],
        history(directory)
    );

    assert!(start.elapsed().as_secs() < 30, "{answers}");
    answers
}

/// Puts nothing, a program, and a pipe at a place, one after the other.
fn answers_with_each_thing_at(place: &Path, answer: impl Fn() -> String) -> [String; 3] {
    use std::os::unix::fs::PermissionsExt;

    let marker = place.with_extension("ran");
    let nothing = answer();

    // It is a program, and a list of patterns too.
    let program = format!("#!/bin/sh\ntouch '{}'\n*.txt\n", marker.display());
    fs::write(place, program).unwrap();
    fs::set_permissions(place, fs::Permissions::from_mode(0o755)).unwrap();

    let file = answer();
    assert!(!marker.exists(), "a program was run");
    fs::remove_file(place).unwrap();

    let made = Command::new("mkfifo").arg(place).status().unwrap();
    assert!(made.success());

    let pipe = answer();
    fs::remove_file(place).unwrap();

    [nothing, file, pipe]
}

#[test]
fn settings_with_a_path_or_a_program_change_no_answer() {
    let settings = [
        "blame.ignoreRevsFile",
        "commit.template",
        "core.alternateRefsCommand",
        "core.askPass",
        "core.editor",
        "core.fsmonitor",
        "core.gitProxy",
        "core.hooksPath",
        "core.pager",
        "core.sshCommand",
        "credential.helper",
        "diff.external",
        "diff.orderFile",
        "diff.x.command",
        "diff.x.textconv",
        "fetch.fsck.skipList",
        "format.signatureFile",
        "fsck.skipList",
        "fsmonitor.socketDir",
        "gpg.program",
        "gpg.ssh.allowedSignersFile",
        "gpg.ssh.defaultKeyCommand",
        "gpg.ssh.revocationFile",
        "gpg.x509.program",
        "hook.x.command",
        "http.cookieFile",
        "init.templateDir",
        "interactive.diffFilter",
        "mailmap.blob",
        "mailmap.file",
        "merge.x.driver",
        "pager.log",
        "pager.status",
        "receive.fsck.skipList",
        "sequence.editor",
        "trace2.eventTarget",
        "trace2.normalTarget",
        "trace2.perfTarget",
        "trailer.x.cmd",
        "trailer.x.command",
        "uploadpack.packObjectsHook",
    ];

    let around = tempdir().unwrap();
    let place = around.path().join("outside");
    let directory = busy_repository();
    let without = git_answers(directory.path());

    for setting in settings {
        git(
            directory.path(),
            &["config", setting, place.to_str().unwrap()],
        );
    }

    for setting in [
        "hook.x.event=post-index-change",
        "log.mailmap=true",
        "log.showSignature=true",
        "status.submoduleSummary=true",
    ] {
        let (name, value) = setting.split_once('=').unwrap();

        git(directory.path(), &["config", name, value]);
    }

    for answer in answers_with_each_thing_at(&place, || git_answers(directory.path())) {
        assert_eq!(answer, without);
    }
}

/// Tries every setting that the installed Git knows. Run it after a new Git command or a new
/// version of Git: `cargo test --test untrusted -- --ignored`.
#[test]
#[ignore = "takes a quarter of an hour"]
fn no_setting_shows_what_is_outside() {
    let listing = Command::new("git")
        .args(["help", "--config"])
        .output()
        .unwrap();

    let listing = String::from_utf8(listing.stdout).unwrap();

    let names = listing
        .lines()
        .filter(|name| name.contains('.') && !name.contains(' '))
        .map(|name| {
            let parts = name.split('<').map(|part| match part.split_once('>') {
                Some((_, rest)) => format!("x{rest}"),
                None => part.to_string(),
            });

            parts.collect::<String>().replace('*', "x")
        })
        .collect::<Vec<_>>();

    let around = tempdir().unwrap();
    let place = around.path().join("outside");
    let directory = busy_repository();
    let settings = directory.path().join(".git/config");
    let original = fs::read(&settings).unwrap();
    let mut shown = Vec::new();
    let mut tried = 0;

    for name in names {
        let status = Command::new("git")
            .args(["config", &name, place.to_str().unwrap()])
            .current_dir(directory.path())
            .status()
            .unwrap();

        // A few names in the list are ones that Git itself does not take.
        if !status.success() {
            continue;
        }

        tried += 1;
        let answers = answers_with_each_thing_at(&place, || git_answers(directory.path()));

        if answers[0] != answers[1] || answers[0] != answers[2] {
            shown.push(name);
        }

        fs::write(&settings, &original).unwrap();
    }

    assert!(shown.is_empty(), "{shown:?}");
    assert!(tried > 500, "{tried}");
}

#[test]
fn a_folder_below_with_git_data_elsewhere_does_not_show_in_dirty() {
    let around = tempdir().unwrap();
    let outside = around.path().join("outside");
    let directory = committed_repository();
    let nest = directory.path().join("nest");
    let dirty = || evidence(directory.path())["repository"]["dirty"].clone();

    fs::create_dir(&nest).unwrap();
    assert_eq!(dirty(), Value::Bool(false));

    type Prepare<'a> = &'a dyn Fn(&Path);

    let by_file: Prepare = &|marker| {
        fs::write(marker, format!("gitdir: {}/.git\n", outside.display())).unwrap();
    };

    let by_link: Prepare = &|marker| symlink(outside.join(".git"), marker).unwrap();

    let by_head: Prepare = &|marker| {
        fs::create_dir_all(marker.join("objects")).unwrap();
        fs::create_dir_all(marker.join("refs")).unwrap();
        symlink(outside.join(".git/HEAD"), marker.join("HEAD")).unwrap();
    };

    for prepare in [by_file, by_link, by_head] {
        prepare(&nest.join(".git"));

        for is_ignored in [false, true] {
            let patterns = if is_ignored { "nest\n" } else { "" };
            fs::write(directory.path().join(".git/info/exclude"), patterns).unwrap();

            let without = dirty();
            fs::rename(committed_repository().path(), &outside).unwrap();
            let with = dirty();
            fs::remove_dir_all(&outside).unwrap();

            assert_eq!(without, Value::Bool(!is_ignored));
            assert_eq!(with, without);
        }

        fs::remove_dir_all(&nest).unwrap();
        fs::create_dir(&nest).unwrap();
    }

    // A repository of its own is something untracked, as Git sees it.
    fs::write(directory.path().join(".git/info/exclude"), "").unwrap();
    git(&nest, &["init", "--quiet"]);
    git(
        &nest,
        &["commit", "--quiet", "--allow-empty", "-m", "feat: nest"],
    );
    assert_eq!(dirty(), Value::Bool(true));
}

#[test]
fn a_list_of_git_that_is_a_pipe_holds_nothing_up() {
    for name in [".gitignore", ".gitattributes", ".gitmodules"] {
        let directory = committed_repository();
        let made = Command::new("mkfifo")
            .arg(directory.path().join(name))
            .status()
            .unwrap();

        assert!(made.success());
        answers_of_each_use(directory.path());
    }
}
