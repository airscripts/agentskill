#![cfg(unix)]

//! A document and the repository around it are untrusted input: `validate` and `drift` must not
//! read, quote, or confirm anything outside the repository, and must always come to an end.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use serde_json::Value;
use tempfile::{TempDir, tempdir};

const FOOTER: &str = "\n## Free Region\n\nOwn text.\n\n---\n\n\
> Generated and maintained by [Agentskill](https://github.com/airscripts/agentskill).\n\
> Do not touch this file. It is automatically managed by Agentskill.\n";

fn repository(text: &str) -> TempDir {
    let folder = tempdir().unwrap();

    fs::create_dir(folder.path().join("docs")).unwrap();
    fs::write(folder.path().join("docs/guide.md"), "# Guide\n").unwrap();
    fs::write(folder.path().join("AGENTS.md"), document(text)).unwrap();

    folder
}

fn document(text: &str) -> String {
    format!("# Guidance\n\n{text}\n{FOOTER}")
}

/// The whole answer of a command: its status, its report, and its errors.
fn answer(repository: &Path, command: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_agentskill"))
        .arg(command)
        .arg(repository)
        .output()
        .unwrap();

    format!(
        "{:?}\n{}\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn subjects(repository: &Path, kind: &str) -> Vec<String> {
    let answer = answer(repository, "validate");
    let report: Value = serde_json::from_str(answer.lines().nth(1).unwrap()).unwrap();

    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["kind"] == kind)
        .map(|finding| {
            finding["path"]
                .as_str()
                .or(finding["command"].as_str())
                .unwrap()
                .to_string()
        })
        .collect()
}

/// Both commands say the same with something outside and without it.
fn assert_silent_about_outside(name: &str, text: &str, prepare: impl Fn(&Path, &Path)) {
    let folder = repository(text);
    let around = tempdir().unwrap();
    let outside = around.path().join("outside");

    prepare(folder.path(), &outside);

    let answers = || ["validate", "drift"].map(|command| answer(folder.path(), command));
    let without = answers();

    fs::create_dir(&outside).unwrap();
    fs::create_dir(outside.join("deep")).unwrap();

    for file in ["secret.md", "deep/secret.md", "Makefile"] {
        fs::write(outside.join(file), "outside-value:\n\ttrue\n").unwrap();
    }

    assert_eq!(answers(), without, "{name}");

    // A file in place of the folder must not show either.
    fs::remove_dir_all(&outside).unwrap();
    fs::write(&outside, "outside-value:\n\ttrue\n").unwrap();

    let with_file = answers();

    assert_eq!(with_file, without, "{name}");
    assert!(!with_file.concat().contains("outside-value"), "{name}");
}

#[test]
fn a_link_out_of_the_repository_confirms_nothing() {
    let texts = [
        "See `docs/out/secret.md` and `docs/out/deep/secret.md`.",
        "See `out/secret.md`, `out/deep/`, and `out/gone.md`.",
        "See [one](out/secret.md), [two](out/deep/), and [three](docs/out/../out/secret.md).",
        "See `docs/out`, `docs/out/`, [one](docs/out), and [two](docs/out/gone.md).",
        "See `deep/secret.md` and `lib/deep/secret.md`.",
        "Run `make out/secret.md`, `make out/deep`, and `make docs/out`.",
    ];

    for text in texts {
        assert_silent_about_outside(text, text, |root, outside| {
            fs::write(root.join("Makefile"), "all:\n\ttrue\n").unwrap();
            symlink(outside, root.join("out")).unwrap();
            symlink(outside, root.join("docs/out")).unwrap();
        });
    }
}

#[test]
fn a_document_that_names_a_path_outside_confirms_nothing() {
    let around = tempdir().unwrap();
    let root = around.path().join("project");
    let secret = around.path().join("secret.md");

    let text = format!(
        "See `../secret.md`, `docs/../../secret.md`, [one](../secret.md), \
         [two](docs/%2e%2e/../secret.md), and [three]({0}).\n\
         Run `make {0}`, `make ../secret.md`, and `make docs/../../secret.md`.",
        secret.display()
    );

    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("AGENTS.md"), document(&text)).unwrap();
    fs::write(root.join("Makefile"), "all:\n\ttrue\n").unwrap();

    let answers = || ["validate", "drift"].map(|command| answer(&root, command));
    let without = answers();

    fs::write(&secret, "outside-value\n").unwrap();

    assert_eq!(answers(), without);
}

#[test]
fn documents_and_makefiles_linked_from_outside_are_not_read() {
    assert_silent_about_outside("Makefile", "Run `make outside-value`.", |root, outside| {
        symlink(outside.join("Makefile"), root.join("Makefile")).unwrap();
    });

    assert_silent_about_outside("submodules", "See `docs/gone.md`.", |root, outside| {
        symlink(outside.join("secret.md"), root.join(".gitmodules")).unwrap();
    });

    for name in ["AGENTS.md", "AGENTS.reference.md"] {
        assert_silent_about_outside(name, "See `AGENTS.reference.md`.", |root, outside| {
            let _ = fs::remove_file(root.join(name));

            symlink(outside.join("secret.md"), root.join(name)).unwrap();
        });
    }

    let folder = repository("Text.");

    fs::remove_file(folder.path().join("AGENTS.md")).unwrap();
    symlink("/etc/hostname", folder.path().join("AGENTS.md")).unwrap();

    assert!(answer(folder.path(), "validate").contains("AGENTS.md leads out of the repository"));
}

#[test]
fn links_inside_the_repository_are_followed() {
    let folder = repository("See `linked/guide.md`, [one](alias.md), and `docs/gone.md`.");
    let shared = folder.path().join("docs/shared.md");

    fs::rename(folder.path().join("AGENTS.md"), shared).unwrap();
    symlink("docs/shared.md", folder.path().join("AGENTS.md")).unwrap();
    symlink("docs", folder.path().join("linked")).unwrap();
    symlink("docs/guide.md", folder.path().join("alias.md")).unwrap();

    assert_eq!(subjects(folder.path(), "missing_path"), ["docs/gone.md"]);
}

#[test]
fn endless_files_do_not_hold_the_checks_up() {
    for name in ["Makefile", ".gitmodules", "AGENTS.reference.md"] {
        let by_device = repository("See `docs/gone.md`. Run `make all`.");
        let by_pipe = repository("See `docs/gone.md`. Run `make all`.");

        symlink("/dev/zero", by_device.path().join(name)).unwrap();

        let made = Command::new("mkfifo")
            .arg(by_pipe.path().join(name))
            .status()
            .unwrap();

        assert!(made.success());

        for folder in [by_device, by_pipe] {
            for command in ["validate", "drift"] {
                assert!(!answer(folder.path(), command).is_empty());
            }
        }
    }
}

#[test]
fn a_huge_makefile_is_not_judged_by_its_start() {
    let folder = repository("Run `make last`.");
    let makefile = folder.path().join("Makefile");

    fs::write(&makefile, "all:\n\ttrue\n").unwrap();
    assert_eq!(subjects(folder.path(), "unverified_command"), ["make last"]);

    let filler = "# text\n".repeat(200_000);
    fs::write(&makefile, format!("all:\n{filler}last:\n\ttrue\n")).unwrap();

    assert!(subjects(folder.path(), "unverified_command").is_empty());
}

#[test]
fn a_huge_document_is_read_up_to_a_limit() {
    let folder = repository("Text.");
    let filler = "word ".repeat(400_000);
    let text = format!("# Guidance\n\n{filler}\n\nSee `docs/gone.md`.\n");

    fs::write(folder.path().join("AGENTS.md"), text).unwrap();

    let answer = answer(folder.path(), "validate");

    assert!(answer.contains("operational_token_limit"));
    assert!(!answer.contains("docs/gone.md"));
}

#[test]
fn programs_that_a_repository_names_for_git_are_not_run() {
    let folder = repository("See `docs/gone.md` and `docs/ignored.md`.");
    let marker = folder.path().join("monitor-ran");
    let monitor = format!("touch {}; false", marker.display());

    fs::write(folder.path().join(".gitignore"), "ignored.md\n").unwrap();

    for arguments in [
        &["init", "--quiet"][..],
        &["add", "."],
        &["config", "core.fsmonitor", &monitor],
    ] {
        let status = Command::new("git")
            .args(arguments)
            .current_dir(folder.path())
            .status()
            .unwrap();

        assert!(status.success());
    }

    assert_eq!(subjects(folder.path(), "missing_path"), ["docs/gone.md"]);
    assert!(!marker.exists());
}

#[test]
fn many_links_and_words_take_no_time() {
    let words = (0..3_000)
        .map(|number| format!("`src/gone_{number}.rs` "))
        .collect::<String>();

    let folder = repository(&words);

    for number in 0..3_000 {
        let parent = folder.path().join(format!("folder_{number}"));

        fs::create_dir(&parent).unwrap();
        symlink("../docs", parent.join("src")).unwrap();
    }

    let start = std::time::Instant::now();
    let answer = answer(folder.path(), "validate");

    assert!(answer.contains("\"findings\""));
    assert!(start.elapsed().as_secs() < 10);
}

#[test]
fn a_repository_that_shares_its_objects_has_no_false_errors() {
    let source = repository("Text.");
    let around = tempdir().unwrap();
    let clone = around.path().join("clone");

    let git = |folder: &Path, arguments: &[&str]| {
        let status = Command::new("git")
            .args(["-c", "user.name=Agentskill Tests"])
            .args(["-c", "user.email=tests@agentskill.invalid"])
            .args(["-c", "commit.gpgSign=false"])
            .args(arguments)
            .current_dir(folder)
            .status()
            .unwrap();

        assert!(status.success());
    };

    fs::write(source.path().join(".gitignore"), "ignored.md\n").unwrap();
    fs::write(
        source.path().join("AGENTS.md"),
        document("See `docs/ignored.md`."),
    )
    .unwrap();

    git(source.path(), &["init", "--quiet"]);
    git(source.path(), &["add", "."]);
    git(source.path(), &["commit", "--quiet", "-m", "feat: fixture"]);

    let place = source.path().to_str().unwrap();
    git(
        around.path(),
        &["clone", "--quiet", "--shared", place, "clone"],
    );

    for command in ["validate", "drift"] {
        let answer = answer(&clone, command);

        assert!(!answer.contains("missing_path"), "{answer}");
        assert_eq!(answer.matches("unchecked_paths").count(), 1, "{answer}");
        assert!(answer.starts_with("Some(0)"), "{answer}");
    }

    assert!(!answer(source.path(), "validate").contains("unchecked_paths"));
}

/// GitHub's checkout keeps its token outside the repository, whose settings include that file.
#[test]
fn a_repository_that_a_github_workflow_checked_out_keeps_its_history() {
    let folder = repository("Read `docs/guide.md`.");
    let runner = tempdir().unwrap();
    let credentials = runner.path().join("git-credentials-deeb3cd7-cd7a.config");

    let git = |arguments: &[&str]| {
        let status = Command::new("git")
            .current_dir(folder.path())
            .args(["-c", "user.name=One", "-c", "user.email=one@example.com"])
            .args(arguments)
            .status()
            .unwrap();

        assert!(status.success());
    };

    fs::write(&credentials, "[http]\n\textraHeader = made up\n").unwrap();
    git(&["init", "--quiet"]);
    git(&["add", "."]);
    git(&[
        "commit",
        "--quiet",
        "--no-gpg-sign",
        "-m",
        "docs: add a guide",
    ]);

    let condition = format!(
        "includeIf.gitdir:{}/.git.path",
        folder.path().canonicalize().unwrap().display()
    );

    git(&["config", &condition, credentials.to_str().unwrap()]);

    git(&[
        "config",
        "includeIf.gitdir:/github/workspace/.git.path",
        "/github/runner_temp/git-credentials-deeb3cd7-cd7a.config",
    ]);

    let history = |runner: &Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_agentskill"))
            .arg("git")
            .arg(folder.path())
            .env("RUNNER_TEMP", runner)
            .output()
            .unwrap();

        String::from_utf8(output.stdout).unwrap()
    };

    assert!(history(runner.path()).contains("docs: add a guide"));
    assert!(history(Path::new("/made-up")).contains("not a git repository"));
}
