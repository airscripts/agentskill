//! Holds `agentskill-docs/validation.md` and `scopes.md` to what the program does. When a test
//! fails because a check became better, change the documents with it.
use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;
use tempfile::{TempDir, tempdir};

const FOOTER: &str = "\n## Free Region\n\nOwn text.\n\n---\n\n\
> Generated and maintained by [Agentskill](https://github.com/airscripts/agentskill).\n\
> Do not touch this file. It is automatically managed by Agentskill.\n";

const SCOPE: &str = "## Scope\n\n- Path: packages/api\n- Parent: .\n\
- Inheritance: additive; nearest scope wins.\n\n";

const PROVENANCE: &str = "# Reference\n\n## Provenance And Decisions\n\n\
- Agentskill version: 0.0.1\n- Evidence schema version: 4\n- Repository revision: none\n\
- Configuration: default\n- Maintainer-confirmed decisions: none\n\
- Unresolved uncertainty: none\n\n---\n\n\
> Generated and maintained by [Agentskill](https://github.com/airscripts/agentskill).\n\
> Do not touch this file. It is automatically managed by Agentskill.\n";

const API: &str = "packages/api/AGENTS.md";
const LINK: &str = "See `AGENTS.reference.md`.";

fn document(text: &str) -> String {
    format!("# Guidance\n\n{text}\n{FOOTER}")
}

fn nested(text: &str) -> String {
    format!("# Guidance\n\n{SCOPE}## Rules\n\n{text}\n{FOOTER}")
}

fn repository(files: &[(&str, String)]) -> TempDir {
    let folder = tempdir().unwrap();

    for (path, content) in files {
        let path = folder.path().join(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    folder
}

fn run(repository: &Path, arguments: &[&str]) -> (i32, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_agentskill"))
        .arg(arguments[0])
        .arg(repository)
        .args(&arguments[1..])
        .output()
        .unwrap();

    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);

    (output.status.code().unwrap(), report)
}

/// The findings of a report, such as `error missing_path`.
fn findings(report: &Value) -> Vec<String> {
    let list = report.get("findings").or_else(|| report.get("issues"));

    list.and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|item| {
            let severity = item["severity"].as_str().unwrap();
            let kind = item["kind"].as_str().unwrap();

            format!("{severity} {kind}")
        })
        .collect()
}

fn assert_findings(name: &str, files: &[(&str, String)], validate: &[&str], drift: &[&str]) {
    let folder = repository(files);
    let (status, report) = run(folder.path(), &["validate"]);
    let failed = validate.iter().any(|item| item.starts_with("error"));

    assert_eq!(findings(&report), validate, "validate: {name}");
    assert_eq!(status, i32::from(failed), "validate: {name}");
    assert_eq!(report["valid"], !failed, "validate: {name}");

    let (status, report) = run(folder.path(), &["drift"]);
    let stale = drift.iter().any(|item| !item.starts_with("info"));

    assert_eq!(findings(&report), drift, "drift: {name}");
    assert_eq!(status, 0, "drift: {name}");
    assert_eq!(report["stale"], stale, "drift: {name}");
}

#[test]
fn root_documents_are_checked_as_documented() {
    let root = |text: &str| vec![("AGENTS.md", document(text))];

    let referenced = |text: &str| {
        vec![
            ("AGENTS.md", document(&format!("{LINK} {text}"))),
            (
                "AGENTS.reference.md",
                PROVENANCE.replace("0.0.1", env!("CARGO_PKG_VERSION")),
            ),
        ]
    };

    assert_findings("clean", &root("Text."), &[], &[]);
    assert_findings(
        "headings",
        &root("## A\n\n## A"),
        &["error duplicate_heading"],
        &[],
    );
    assert_findings(
        "free region",
        &[(
            "AGENTS.md",
            document("Text.").replace("## Free Region", "## Other"),
        )],
        &["error missing_free_region"],
        &[],
    );
    assert_findings(
        "newline",
        &[("AGENTS.md", document("Text.").trim_end().to_string())],
        &["warning missing_trailing_newline"],
        &[],
    );
    assert_findings(
        "1,000 tokens",
        &root(&"w ".repeat(800)),
        &["warning operational_token_target"],
        &[],
    );
    assert_findings(
        "1,500 tokens",
        &root(&"w ".repeat(1200)),
        &["error operational_token_limit"],
        &[],
    );

    assert_findings(
        "signature",
        &[("AGENTS.md", "# Guidance\n\n## Free Region\n".to_string())],
        &["error missing_signature"],
        &["error missing_signature"],
    );

    let missing = &["error missing_path"];

    assert_findings("path", &root("`src/gone.txt`"), missing, missing);
    assert_findings("pattern", &root("`src/*.rs`"), &[], &[]);
    assert_findings("name", &root("`gone.yml`"), &[], &[]);
    assert_findings("link", &root("[text](src/gone.rs)"), missing, missing);
    assert_findings("link to a name", &root("[text](gone.md)"), missing, missing);

    let unknown = &["error unsupported_fact"];

    assert_findings("fact", &root("`tool.none.x`"), unknown, unknown);
    assert_findings(
        "fact beside a reference",
        &referenced("`tool.none.linter`"),
        unknown,
        unknown,
    );

    let unverified = &["warning unverified_command"];

    assert_findings("make", &root("`make gone`"), unverified, unverified);
    assert_findings("cargo", &root("`cargo test`"), unverified, unverified);
    assert_findings(
        "command in a block",
        &root("```bash\nmake gone\n```"),
        unverified,
        unverified,
    );
    assert_findings("installed", &root("`agentskill validate .`"), &[], &[]);
    assert_findings("other command", &root("`npm run gone`"), &[], &[]);
}

#[test]
fn references_are_checked_as_documented() {
    let files = |document_text: &str, reference: String| {
        vec![
            ("AGENTS.md", document(document_text)),
            ("AGENTS.reference.md", reference),
        ]
    };

    assert_findings(
        "version",
        &files(LINK, PROVENANCE.to_string()),
        &[],
        &["warning stale_version"],
    );

    let current = PROVENANCE.replace("0.0.1", env!("CARGO_PKG_VERSION"));

    assert_findings(
        "not named",
        &files("Text.", current.clone()),
        &["error unreferenced_reference_document"],
        &[],
    );
    assert_findings(
        "field",
        &files(LINK, current.replace("- Configuration: default\n", "")),
        &["error missing_provenance_configuration"],
        &["error missing_provenance_configuration"],
    );

    let mut inferred = files(&format!("{LINK} `test.command.1`"), current);
    inferred.push(("src/lib.rs", "pub fn run() {}\n".to_string()));
    inferred.push(("tests/run_test.rs", "#[test]\nfn runs() {}\n".to_string()));

    let low = &["warning low_confidence_fact"];

    assert_findings("inferred fact", &inferred, low, low);
}

#[test]
fn nested_documents_are_checked_as_documented() {
    let files = |root: &str, api: String| {
        vec![
            ("AGENTS.md", document(root)),
            ("packages/api/package.json", "{}\n".to_string()),
            (API, api),
        ]
    };

    assert_findings("clean", &files("Text.", nested("Text.")), &[], &[]);
    assert_findings(
        "path",
        &files("Text.", nested("`src/gone.rs`")),
        &["error missing_path"],
        &["error missing_path"],
    );
    assert_findings(
        "command and fact",
        &files("Text.", nested("`make gone` `tool.none.linter`")),
        &["error unsupported_fact", "warning unverified_command"],
        &["error unsupported_fact", "warning unverified_command"],
    );
    assert_findings(
        "wrong scope",
        &files(
            "Text.",
            nested("Text.").replace("Path: packages/api", "Path: other"),
        ),
        &["error invalid_scope_metadata"],
        &["error invalid_scope_metadata"],
    );

    let legacy = &["warning legacy_scoped_document"];

    assert_findings(
        "no scope",
        &files("Text.", document("`src/gone.rs`")),
        legacy,
        legacy,
    );

    let always = "## Rules\n\n- Always use tabs.";
    let conflict = &["warning conflicting_inherited_rule"];
    let repeated = &["info duplicated_inherited_rule"];

    assert_findings(
        "contradiction",
        &files(always, nested("- Never use tabs.")),
        conflict,
        conflict,
    );
    assert_findings(
        "other words",
        &files(always, nested("- Use spaces.")),
        &[],
        &[],
    );
    assert_findings(
        "repetition",
        &files(always, nested("- Always use tabs.")),
        repeated,
        repeated,
    );

    assert_findings(
        "must against never",
        &files("## Rules\n\n- Must use tabs.", nested("- Never use tabs.")),
        conflict,
        conflict,
    );

    let candidate = &["info missing_scoped_document"];

    assert_findings(
        "no document",
        &files("Text.", nested("Text."))[..2],
        candidate,
        candidate,
    );
}

#[test]
fn drift_stops_without_a_document_or_a_readable_configuration() {
    let nothing = repository(&[("README.md", "Text.\n".to_string())]);

    assert_eq!(run(nothing.path(), &["validate"]).0, 1);
    assert_eq!(run(nothing.path(), &["drift"]), (1, Value::Null));

    let broken = repository(&[
        ("AGENTS.md", document("Text.")),
        ("agentskill.toml", "signature = 3\n".to_string()),
    ]);

    assert_eq!(run(broken.path(), &["drift"]), (1, Value::Null));
}

#[test]
fn a_selected_scope_keeps_the_facts_and_the_root() {
    let folder = repository(&[
        ("AGENTS.md", document("`src/gone.rs`")),
        ("packages/api/package.json", "{}\n".to_string()),
        (API, nested("`src/gone.rs`")),
        ("packages/web/package.json", "{}\n".to_string()),
    ]);

    let (_, all) = run(folder.path(), &["evidence"]);
    let (_, selected) = run(folder.path(), &["evidence", "--scope", "packages/web"]);

    assert_eq!(selected["facts"], all["facts"]);
    assert_eq!(selected["analyzers"], all["analyzers"]);
    assert_eq!(all["scope_evidence"].as_array().unwrap().len(), 3);

    for key in ["scopes", "scope_evidence"] {
        let entries = selected[key].as_array().unwrap();

        assert_eq!(entries.len(), 1, "{key}");
        assert_eq!(entries[0]["path"], "packages/web", "{key}");
    }

    for command in ["validate", "drift"] {
        let (_, report) = run(folder.path(), &[command, "--scope", "packages/web"]);

        assert_eq!(
            findings(&report),
            ["error missing_path", "info missing_scoped_document"],
            "{command}"
        );
    }

    assert_eq!(
        run(folder.path(), &["validate", "--scope", "gone"]),
        (1, Value::Null)
    );
    assert_eq!(
        run(folder.path(), &["validate", "--scope", "../gone"]),
        (1, Value::Null)
    );
}

#[test]
fn rules_are_compared_with_the_nearest_managed_document_only() {
    let folder = repository(&[
        ("AGENTS.md", document("## Rules\n\n- Always use tabs.")),
        (API, nested("Text.")),
        (
            "packages/api/deep/AGENTS.md",
            nested("- Never use tabs.")
                .replace("Path: packages/api", "Path: packages/api/deep")
                .replace("Parent: .", "Parent: packages/api"),
        ),
    ]);

    assert!(findings(&run(folder.path(), &["validate"]).1).is_empty());
}

#[test]
fn a_nested_repository_hides_its_folder() {
    let folder = repository(&[
        ("AGENTS.md", document("Text.")),
        (
            "fixture/AGENTS.md",
            nested("`src/gone.rs`").replace("Path: packages/api", "Path: ."),
        ),
        ("fixture/deep/package.json", "{}\n".to_string()),
    ]);

    let (_, scopes) = run(folder.path(), &["scopes"]);

    assert_eq!(scopes["scopes"].as_array().unwrap().len(), 1);
    assert!(findings(&run(folder.path(), &["validate"]).1).is_empty());
}

#[test]
fn an_unreadable_configuration_is_an_error() {
    let folder = repository(&[
        ("AGENTS.md", document("Text.")),
        ("agentskill.toml", "signature = 3\n".to_string()),
    ]);

    let (status, report) = run(folder.path(), &["validate"]);

    assert_eq!(status, 1);
    assert_eq!(findings(&report), ["error invalid_configuration"]);
}

#[test]
fn only_the_compact_budget_changes_the_evidence() {
    let mut files = vec![
        ("AGENTS.md".to_string(), document("Text.")),
        ("packages/api/package.json".to_string(), "{}\n".to_string()),
    ];

    for number in 0..40 {
        files.push((
            format!("src/part_{number}.rs"),
            "pub fn run() {}\n".to_string(),
        ));
    }

    files.push((
        "tests/run_test.rs".to_string(),
        "#[test]\nfn runs() {}\n".to_string(),
    ));

    let files = files
        .iter()
        .map(|(path, content)| (path.as_str(), content.clone()))
        .collect::<Vec<_>>();

    let folder = repository(&files);
    let evidence = |mode| run(folder.path(), &["evidence", "--budget", mode]).1;
    let (compact, standard, deep) = (evidence("compact"), evidence("standard"), evidence("deep"));

    assert_eq!(standard["analyzers"], deep["analyzers"]);
    assert_eq!(standard["facts"], deep["facts"]);
    assert_eq!(standard["facts"], compact["facts"]);

    let inferred = |fact: &Value| fact["confidence"] == "inferred";
    let without_files = |fact: &Value| fact["evidence"].as_array().unwrap().is_empty();
    let facts = compact["facts"].as_array().unwrap();

    assert!(
        facts
            .iter()
            .any(|fact| inferred(fact) && without_files(fact))
    );
    assert!(
        facts
            .iter()
            .any(|fact| fact["id"] == "configuration.signature" && without_files(fact))
    );

    let length = |report: &Value, key| report["analyzers"]["scan"][key].as_array().unwrap().len();

    assert!(length(&standard, "tree") > 32);
    assert_eq!(length(&compact, "tree"), 32);
    assert_eq!(length(&compact, "read_order"), 16);

    let (_, scoped) = run(folder.path(), &["evidence", "--scope", "packages/api"]);
    let siblings = &scoped["scope_evidence"][0]["excluded_siblings"];

    assert_eq!(siblings.as_array().unwrap().len(), 32);
}

/// A repository with a file for each thing that a correct document can name.
fn full_repository(text: &str) -> TempDir {
    let folder = repository(&[
        ("AGENTS.md", document(text)),
        (".gitignore", "PLAN.md\n/site/public/\n".to_string()),
        (
            "Makefile",
            "NAME := x\n.PHONY: test\nbuild: src\n\ttrue\n".to_string(),
        ),
        ("docs/a b.md", "Text.\n".to_string()),
        ("packages/one/src/lib.rs", "Text.\n".to_string()),
        ("packages/one/src/view.tsx", "Text.\n".to_string()),
        ("src/index.ts", "Text.\n".to_string()),
        (
            ".gitmodules",
            "[submodule \"zlib\"]\n\tpath = third_party/zlib\n\turl = ../zlib\n".to_string(),
        ),
        ("third_party/README.md", "Text.\n".to_string()),
        ("packages/one/README.md", "Text.\n".to_string()),
        ("site/pages/[id].astro", "Text.\n".to_string()),
        ("src/main.rs", "fn main() {}\n".to_string()),
    ]);

    #[cfg(unix)]
    for link in ["linked", "packages/linked"] {
        std::os::unix::fs::symlink(folder.path().join("docs"), folder.path().join(link)).unwrap();
    }

    let status = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(folder.path())
        .status()
        .unwrap();

    assert!(status.success());
    folder
}

#[test]
fn correct_documents_have_no_findings() {
    for text in [
        // Patterns, whether something matches or must not be there.
        "`src/*.rs` `src/{main,lib}.rs` `packages/*/README.md` `packages/*` `*.rs`",
        "Never commit `**/*.pem`. No `src/**/*.js`. `docs/{one,two}.md` `src/[ab].ts`",
        "`site/pages/[id].astro` `site/pages/[gone].astro`",
        // Examples.
        "`src/foo.test.ts` `src/FooBar.tsx` `src/MyComponent.tsx` `docs/example.md` `src/your-app/`",
        "[a](docs/my-page.md) [b](example.md) [c](src/foo/)",
        "Text:\n\n    [a](gone.md) `src/gone.rs`",
        // Submodules that are not there, and imports.
        "`third_party/zlib/zlib.h` `third_party/zlib/gone/` [a](third_party/zlib/zlib.h)",
        "`src/index.js` `./src/index.js` `one/src/view.jsx`",
        // Files from the root, from a package, and by their name.
        "`src/main.rs` `./src/main.rs` `src/main.rs:12` `src/lib.rs` `one/src/` `README.md`",
        // Words that are no paths.
        "`@scope/pkg` `and/or` `owner/name` `vercel/next.js` `text/html` `application/json`",
        "`docs/new-page` `feat/` `origin/main` `https://example.com/a.md` `example.com/a/b.md`",
        "`~/.config/a.toml` `/etc/a.conf` `$HOME/a.md` `docs/<name>.md` `docs/{name}.md`",
        "`docs/YYYY-MM-DD.md` `docs/vX.Y.Z.md` `path/to/file.rs` `../other/a.md` `.md` `GET /a.md` `@/lib/a.ts`",
        // Files that tools make, and that Git ignores.
        "`dist/a.js` `target/release/` `site/node_modules/` `PLAN.md` `site/public/a.css`",
        "[plan](PLAN.md)",
        // Files that a program reads or writes elsewhere.
        "`config.toml` `agentskill.toml` `data/users.json` `APP_HOME/data/a.md`",
        // Links.
        "[a](src/main.rs#L1) [b](<docs/a b.md>) [c](docs/a%20b.md) [d](/src/main.rs) [e](#part) [f](/docs/) [g](../../v/vX.Y.Z/a.sh)",
        "[a](https://example.com/a.md) [b](mailto:a@example.com) [c](../../issues) [d](url)",
        "[b]: <docs/a b.md>\n[Note]: e.g. use tabs\n\nCall handlers[0](req.body) or sums[i](a/b).",
        "[a]: src/main.rs\n\n![b](docs/) <!-- [c](gone.md) `src/gone.rs` -->",
        // Code that is no fact.
        "`test.skip` `language.id` `configuration.json` `tool.name` `[tool.ruff.lint]`",
        // Commands.
        "```console\n$ make test\nmake gone\n```",
        "`make test` `make build` `make src` `make -C site gone` `make test NAME=x`",
        "`make gone && make other` `make $NAME` `cargo install a` `make`",
        "```sh\nmake build # all\necho gone | make -\ncd site\nmake gone\n```",
        "```text\nmake gone\nsrc/gone.rs [a](gone.md)\n```",
        "```bash\n# Install\nmake test\n```\n\n```bash\n# Install\nmake build\n```",
    ] {
        let folder = full_repository(text);

        for command in ["validate", "drift"] {
            let (_, report) = run(folder.path(), &[command]);

            assert_eq!(findings(&report), Vec::<String>::new(), "{command}: {text}");
        }
    }
}

/// Windows makes no links without a special right, so the repository of these tests has none there.
#[cfg(unix)]
#[test]
fn paths_behind_a_linked_folder_have_no_findings() {
    let folder =
        full_repository("`linked/one/gone.md` `packages/linked/gone.md` [a](linked/gone.md)");

    for command in ["validate", "drift"] {
        let (_, report) = run(folder.path(), &[command]);

        assert_eq!(findings(&report), Vec::<String>::new(), "{command}");
    }
}

#[test]
fn wrong_documents_have_findings() {
    for text in [
        "`src/gone.rs`",
        "`src/gone.rs:12`",
        "`src/gone/`",
        "`src/gone.hbs`",
        "`src/gone.ipynb`",
        "`src/gone.js`",
        "[b]: <docs/no file.md>",
        "- An open ` here.\n- `src/gone.rs`",
        "`tests/gone.rs`",
        "`../src/main.rs` [a](packages/one/gone.md)",
        "[a](lib.rs)",
        "[a](/docs/gone.md)",
        "[`a`](docs/gone.md \"Title\")",
        "[a]: docs/gone.md",
        "`make gone`",
        "```sh\n$ make gone\n```",
        "```shell\nmake gone\n```",
        "```console\n$ make gone\nDone.\n```",
        "> ```bash\n> make gone\n> ```",
        "`make build gone`",
        "`test.command.9`",
        "`tool.none.x`",
        "`language.python`",
    ] {
        let folder = full_repository(text);

        for command in ["validate", "drift"] {
            let (_, report) = run(folder.path(), &[command]);

            assert_eq!(findings(&report).len(), 1, "{command}: {text}: {report}");
        }
    }
}

#[test]
fn a_makefile_that_cannot_be_read_alone_gives_no_finding() {
    for (path, content) in [
        ("Makefile", "include rules.mk\n"),
        ("Makefile", "$(NAMES): build\n"),
        ("Makefile", "%: build\n"),
        ("configure", "Text.\n"),
    ] {
        let folder = repository(&[
            ("AGENTS.md", document("`make gone`")),
            (path, content.to_string()),
        ]);

        let (_, report) = run(folder.path(), &["validate"]);

        assert!(findings(&report).is_empty(), "{path}: {content}");
    }
}

#[test]
fn a_nested_document_names_files_and_targets_of_the_root_too() {
    let folder = repository(&[
        ("AGENTS.md", document("Text.")),
        ("AGENTS.reference.md", PROVENANCE.to_string()),
        ("Makefile", "test:\n\ttrue\n".to_string()),
        ("packages/api/src/lib.rs", "Text.\n".to_string()),
        (
            API,
            nested(
                "`src/lib.rs` `packages/api/src/lib.rs` `make test` [a](../../Makefile) `AGENTS.reference.md`",
            ),
        ),
    ]);

    let (_, report) = run(folder.path(), &["validate"]);

    assert_eq!(
        findings(&report),
        ["error unreferenced_reference_document"],
        "{report}"
    );

    fs::write(
        folder.path().join(API),
        nested("[a](packages/api/src/lib.rs)"),
    )
    .unwrap();

    let (_, report) = run(folder.path(), &["drift"]);
    let issue = &report["issues"][1];

    assert_eq!(issue["kind"], "missing_path", "{report}");
    assert_eq!(issue["document"], API);
}

#[test]
fn a_nested_document_can_link_to_pages_of_github() {
    let folder = repository(&[
        ("AGENTS.md", document("Text.")),
        ("packages/api/package.json", "{}\n".to_string()),
        (
            API,
            nested("[i](../../issues) [p](../../pulls/) [a](../web/gone/)"),
        ),
    ]);

    let (_, report) = run(folder.path(), &["validate"]);

    assert_eq!(findings(&report), ["error missing_path"]);
    assert_eq!(report["findings"][0]["path"], "../web/gone/");
}

#[test]
fn a_makefile_elsewhere_gives_no_finding() {
    // The folder with the Makefile could have guidance of its own.
    let candidate = ["info missing_scoped_document"];

    for text in ["`make it` work", "`make gone`"] {
        let folder = repository(&[
            ("AGENTS.md", document(text)),
            ("backend/Makefile", "test:\n\ttrue\n".to_string()),
        ]);

        let (_, report) = run(folder.path(), &["validate"]);

        assert_eq!(findings(&report), candidate, "{text}");
    }

    let folder = repository(&[
        ("AGENTS.md", document("In `backend/`: `make deep`.")),
        ("Makefile", "test:\n\ttrue\n".to_string()),
        ("backend/Makefile", "deep:\n\ttrue\n".to_string()),
    ]);

    assert_eq!(findings(&run(folder.path(), &["validate"]).1), candidate);
}

/// Documents come from strangers, in CI too. Each of these once took from seconds to minutes, or
/// could, and one ended the program.
#[test]
fn hostile_lines_take_no_time() {
    let many = 200_000;
    let backticks = (1..600)
        .map(|length| "`".repeat(length) + "a")
        .collect::<String>();
    let numbered = |text: fn(usize) -> String| (0..3_000).map(text).collect::<String>();

    let lines = [
        ("groups", format!("`src/{}.rs`", "{a,b}".repeat(18))),
        ("stars", format!("`src/{}b.rs`", "*a".repeat(16))),
        ("only stars", format!("`src/{}`", "*".repeat(many))),
        ("open groups", format!("`src/{}.rs`", "{".repeat(many))),
        ("open links", "[a](".repeat(many)),
        ("open targets", "[a](<".repeat(many)),
        ("open titles", "[a](b \"".repeat(many)),
        ("parentheses", format!("[a]({}", "(".repeat(many))),
        ("items", "- `\n".repeat(many)),
        ("indented", " ".repeat(many)),
        ("open definitions", "[a]:<\n".repeat(many)),
        ("comments", "<!--".repeat(many)),
        ("backticks", backticks),
        ("quotes", ">".repeat(many)),
        ("folders", format!("`src/{}gone.rs`", "a/".repeat(many))),
        ("parents", format!("[a]({}gone.rs)", "../".repeat(many))),
        (
            "paths",
            numbered(|number| format!("`src/gone_{number}.rs` ")),
        ),
        (
            "links",
            numbered(|number| format!("[a](docs/gone_{number}.md) ")),
        ),
        (
            "commands",
            numbered(|number| format!("`make gone_{number}` ")),
        ),
    ];

    for (name, line) in lines {
        let folder = full_repository(&line);
        let start = std::time::Instant::now();
        let (status, report) = run(folder.path(), &["validate"]);
        let time = start.elapsed();

        println!("{name}: {time:?}");
        assert!((0..=1).contains(&status), "{name}: {status}");
        assert!(report.is_object(), "{name}");
        assert!(time.as_secs() < 10, "{name}: {time:?}");

        if matches!(name, "paths" | "links" | "commands") {
            assert!(findings(&report).len() >= 3_000, "{name}");
        }
    }
}

#[test]
fn another_repository_below_hides_only_its_own_paths() {
    let text = "`src/gone.rs` `other/src/gone.rs` `index/src/gone.rs` [a](other/gone.md)";
    let folder = full_repository(text);

    let git = |folder: &Path, arguments: &[&str]| {
        let status = Command::new("git")
            .args(arguments)
            .current_dir(folder)
            .status()
            .unwrap();

        assert!(status.success(), "{arguments:?}");
    };

    // One with its files, and one that only the index knows.
    fs::create_dir_all(folder.path().join("other/src")).unwrap();
    fs::create_dir_all(folder.path().join("index/src")).unwrap();
    git(&folder.path().join("other"), &["init", "--quiet"]);

    let entry = format!("160000,{},index", "1".repeat(40));

    git(
        folder.path(),
        &["update-index", "--add", "--cacheinfo", &entry],
    );

    for command in ["validate", "drift"] {
        let (_, report) = run(folder.path(), &[command]);

        assert_eq!(findings(&report), ["error missing_path"], "{report}");
        assert!(report.to_string().contains("does not exist: src/gone.rs"));
    }
}

#[test]
fn without_an_answer_of_git_no_path_is_an_error() {
    let folder = full_repository("`src/gone.rs` and `src/also_gone.rs`");

    fs::write(folder.path().join(".git/config"), "[broken").unwrap();

    for command in ["validate", "drift"] {
        let (status, report) = run(folder.path(), &[command]);

        assert_eq!(status, 0);
        assert_eq!(findings(&report), ["info unchecked_paths"]);
    }
}

#[cfg(unix)]
#[test]
fn a_linked_folder_hides_only_its_own_paths() {
    let folder = full_repository("`src/gone.rs` `src/here.rs` `crates/src/gone.rs`");

    fs::create_dir_all(folder.path().join("crates")).unwrap();
    fs::create_dir_all(folder.path().join("shared")).unwrap();
    fs::write(folder.path().join("shared/here.rs"), "").unwrap();
    std::os::unix::fs::symlink(
        folder.path().join("shared"),
        folder.path().join("crates/src"),
    )
    .unwrap();

    let (_, report) = run(folder.path(), &["validate"]);

    assert_eq!(findings(&report), ["error missing_path"]);
    assert_eq!(report["findings"][0]["path"], "src/gone.rs");
}
