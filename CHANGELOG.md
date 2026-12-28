# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.2.0] - 2026-12-28

### Added

- Added an ANSI Shadow banner to CLI help and a `version` command equivalent to
  `--version`.
- Added `install.sh` and `install.ps1`, which install or update Agentskill on
  Linux, macOS, and Windows after checking the checksum.
- Added a website with installation, examples, and documentation, built from the
  files in the repository.
- Added documentation for use from an agent, generation modes, scopes, and
  validation.

### Changed

- YAML configuration files are read by a maintained library written in safe Rust.
- The Linux binaries run on glibc 2.28 and newer, such as Debian 10 and Ubuntu
  20.04, instead of needing glibc 2.39.
- `validate` checks the facts that a document names without an
  `AGENTS.reference.md` too, and `make` commands in blocks of shell commands.
- `validate` and `drift` check the targets of Markdown links.
- `drift` gives the same result as `validate` for everything that can go out of
  date, in nested documents too: paths, scope metadata, provenance, and a missing
  reference.
- Findings in nested documents name the document with its folder.
- `evidence`, `validate`, and `drift` are many times faster. In a repository with 1,200
  files, `evidence` takes 0.3 seconds instead of 23, and `validate` 0.3 instead of 90.
- Names without a folder, such as `config.toml`, and paths inside longer commands and
  blocks of code are no longer checked.
- Git evidence (`revision`, `dirty`, and the `git` analyzer) needs Git 2.31 or newer, and a
  repository that keeps its Git folder or its objects elsewhere reports none: a clone made
  with `--separate-git-dir`, `--reference`, or `--shared`, a `.git` that is a link, and a
  bare repository. Linked worktrees and submodules still work.
- `validate` and `drift` report no missing paths in a repository where Git cannot tell which
  files it ignores, and say so in one note.
- `dirty` no longer counts changes inside a submodule, only a moved commit. With a content
  filter that the repository itself defines, such as git-crypt, a file can count as changed
  until the next `git status` of the user.

### Fixed

- Fixed the `drift` and `validate` Actions, which could not install a release
  because they looked for the wrong name in `SHA256SUMS`.
- Fixed errors about paths in correct documents: patterns, examples, names of
  packages, plain words with a slash, ignored and generated files, submodules, linked
  folders, imports, and files that a nested document names from the root.
- Fixed an error about repeated headings for comments in blocks of code.
- Fixed a warning about `agentskill` commands in repositories without a
  `Cargo.toml`.
- Added the missing descriptions of arguments and options to the help.
- Fixed a crash on repositories with an import chain thousands of files long.
- Fixed a panic when the reader of the output stops early, as `head` does.

### Security

- Updated `serde_json`, which could overflow the stack on hostile input, and every other
  dependency with a known advisory.
- Git commands that run inside a scanned repository no longer start the programs that the
  repository's own Git configuration names (file system monitor, content filters, signature
  checker, remote transports). A folder shaped like a bare repository is not taken for one,
  a pointer to the Git folder or the objects of another repository is not followed, and a
  Git command that does not end is stopped after a minute.
- Files read by name, such as `agentskill.toml`, formatter and linter settings, `Makefile`,
  and the `AGENTS.md` documents, must be regular files inside the repository and are read up
  to a size limit. A link that leads outside is ignored, or reported as invalid for
  `agentskill.toml`.
- Reports no longer tell anything about files outside the scanned repository, not even whether
  they exist, and a repository made to slow the program down cannot hold it up.
- The search for project marker files follows no links and stops at 32 levels.
- Workflow actions are pinned to commits, and the tools that CI installs are pinned and
  checked.

## [2.1.0] - 2026-09-01

### Added

- Added deterministic nested scope discovery, scoped evidence, scoped
  validation and drift reporting, and Compact/Standard/Deep local-model budget
  profiles.
- Added a concise root `Makefile` for local verification and release checks.
- Added repository signature configuration, managed-document ownership with a
  preserved `## Free Region`, and reusable `drift` and `validate` Actions with
  release checksum verification.
- Added 45 language families (40 primary and 5 auxiliary), typed language
  kinds, extensionless filename detection, and shebang detection.
- Added expanded language-family graph, symbol, configuration, and test
  conventions with a complete extended fixture and contract coverage.

### Changed

- Bumped the normalized evidence schema to version 4 while preserving existing
  analyzer keys and evidence fields.
- Removed obsolete marketplace badge and listing documentation.
- Removed the obsolete Star History chart from the README.
- Made the LLM skill the only author of semantic `AGENTS.md` content; the CLI
  now emits evidence and performs read-only validation and drift checks.
- Added normalized evidence facts with scope, confidence, repository revision,
  and source-path provenance for reliable LLM synthesis.
- Made guidance freshness depend on the Agentskill version while retaining
  repository revisions for exact provenance and informational change reporting.
- Removed static CLI generation, update, profile, layout, reference, and
  feedback workflows from the user-facing command surface.

## [2.0.0] - 2026-08-27

### Added

- Replaced the Python runtime with a Rust workspace containing shared core,
  analyzer, generation, and CLI crates.
- Added `agentskill` and `agsk` release binaries for Linux, macOS, and Windows.
- Added GitHub Release packaging with platform archives and SHA256 checksums.

### Changed

- Preserved the analyzer command surface, supported-language matrix, JSON
  output shape, and AGENTS.md generation/update workflows.
- Changed installation documentation from PyPI/pip to GitHub Releases and
  Cargo source installation.

## [1.4.0] - 2026-05-06

### Added

- Output profile support for `generate` and `update` commands
- Split profile for AGENTS.md generation with companion document support
- Multifile output layout support in AGENTS generation
- Default output paths when `--out` is omitted for split and multifile layouts

### Changed

- Multifile output directory defaults to `.agentskill` for consistency
- README enhanced with technical article link, stats section, and star history chart
- ROADMAP.md updated with detailed release planning for versions 1.4.0 to 1.15.0

## [1.3.0] - 2026-05-02

### Added

- Direct execution wrappers for `analyze`, `generate`, and `update` scripts (`scripts/analyze.py`, `scripts/generate.py`, `scripts/update.py`)
- CI and release workflow badges in README

### Changed

- PyPI deployment switched to API-based publish
- Release workflow adds attestations flag to deployment step
- Deploy workflow permissions clarified

### Fixed

- README image source updated to use absolute URL
- Missing permissions on release workflow
- Expected script names updated in directory test

## [1.2.0] - 2026-05-02

### Added

- GitHub issue templates for bug, feature, chore, ci, documentation, fix, performance, refactor, style, test, and build
- GitHub pull request template
- FUNDING.yml for sponsor/backing
- CODE_OF_CONDUCT.md
- CONTRIBUTING.md with development guidelines
- SECURITY.md vulnerability reporting policy
- OWNERS file
- Repository cover image (`assets/agentskill.png`)
- `VERSION` file for single-source version tracking

### Changed

- Simplified release workflow by removing unnecessary job steps
- CI restructured for future monorepo handling
- `AGENTSKILL_VERSION` constant synced to 1.2.0

## [1.1.0] - 2026-05-02

### Added

- Expanded README with skill installation guidance and expected layout
- CLI tests for help commands and analyzer functionality
- Language detection enhancements
- Comprehensive API and CLI reference documentation (`docs/reference/`)
- Reference handling improvements with better error reporting and workflows

### Changed

- AGENTS.md update workflow enhanced with pyproject.toml integration and improved markdown generation
- Static enrichment now takes priority during agentic generation
- AGENTS.md references updated to include file extension

### Fixed

- Release workflow tag validation now uses regex for version extraction
- Broken tests fixed due to recent structural changes

## [1.0.0] - 2026-05-01

### Added

- Verified source and wheel build flow for the packaged `agentskill` runtime
- Verified install-from-artifact smoke path for `agentskill --help`, `analyze`, and `generate`
- Tag-triggered GitHub Actions publish workflow for PyPI releases

### Changed

- Bumped packaged version to `1.0.0`
- Renamed the published PyPI distribution to `agsk` while preserving the `agentskill` CLI command
- Reference metadata emitted by reference-aware generation now reports the `1.0.0` agentskill version
- Finalized milestone release notes around the stable CLI contract, packaged runtime layout, direct `generate`, incremental `update`, reference-aware generation, interactive gap filling, verified language matrix, and PyPI distribution

## [0.10.0] - 2026-04-30

### Changed

- Project restructured to idiomatic Python package layout: `scripts/` moved to `agentskill/` package
- `cli.py` moved to `agentskill/main.py` as package entry point
- `agentskill/__init__.py` added as package root
- All imports updated from `scripts.*` to `agentskill.*`
- `pyproject.toml` updated with `agentskill.main:main` console script entry point
- `scripts/` directory retained with thin wrapper shims for backward compatibility
- CI workflow updated to use correct module path
- Tests updated to import from `agentskill` package

### Added

- `tests/test_scripts_layer.py`: backward compatibility test for scripts/ wrapper shims
- `CHANGELOG.md` updated with historical entries

## [0.9.0] - 2026-04-29

### Added

- `scripts/lib/generate_runner.py`: generate command to create AGENTS.md from repository analysis
- `scripts/lib/interactive_runner.py`: interactive mode for AGENTS.md generation to prompt for missing inputs
- `scripts/lib/reference_flow.py`: support for multiple reference repositories in analyze and generate commands
- `scripts/lib/output_schema.py`: output schema validation with JSON Schema definitions
- `scripts/lib/runner.py`: enhanced runner with generate command support
- `scripts/lib/output.py`: output validation improvements
- `cli.py`: `generate` subcommand with `--interactive` flag
- Contract test fixtures for Python and mixed-language examples
- `tests/contract_utils.py`: shared contract test helpers
- `tests/contracts/`: JSON contract files for analyze, config, graph, scan, and symbols
- `tests/test_generate_cli.py`: generate command CLI tests
- `tests/test_interactive_flow.py`: interactive flow tests
- `tests/test_output_schema.py`: output schema validation tests
- `tests/test_output_contracts.py`: output contract tests
- `tests/test_output.py`: expanded output validation tests
- `AGENTS.md` and `SKILL.md` updated to clarify usage of examples from ClawHub

### Changed

- `cli.py` now exposes `generate` command alongside `analyze` and `update`
- `scripts/lib/runner.py` updated to support generate command dispatch
- `scripts/lib/output.py` enhanced with schema-based validation

## [0.8.0] - 2026-04-29

### Added

- `agentskill/lib/cli_entrypoint.py`: shared CLI entrypoint helper for command modules
- `tests/test_cli_entrypoint.py`: tests for CLI entrypoint argument parsing and dispatch
- `tests/test_error_contracts.py`: error contract tests across command modules
- `tests/test_config.py`: expanded config detection tests with multi-language fixtures
- `tests/test_graph.py`: expanded import resolution and dependency graph tests
- `tests/test_measure.py`: measurement tests for indentation, line length, and blank lines
- `tests/test_scan.py`: expanded scan tests including symlink and skip-directory handling
- `tests/test_symbols.py`: expanded symbol extraction tests for Python, JS/TS, Go, Rust
- `ROADMAP.md`: 0.10.0 milestone for CLI and skill split

### Changed

- Command modules (`config`, `git`, `graph`, `measure`, `scan`, `symbols`, `tests`) now use shared CLI entrypoint helper
- `scan` and `walk` skip symlinked files and directories
- `constants.py` and `walk.py` updated for improved test discovery
- Import resolution and symbol extraction improved with better edge cases

## [0.7.0] - 2026-04-28

### Added

- `agentskill/lib/agents_document.py`: parsing and serialization for sectioned AGENTS.md documents
- `AgentsSection` / `AgentsDocument`: frozen dataclasses representing headings, body text, and raw lines
- `parse_agents_document()`: ATX heading-based section extraction preserving blank lines and structure
- `build_section()` / `serialize_document()`: deterministic round-trip serialization
- `add_or_replace_section()` / `remove_section()` / `get_section()`: mutation helpers with normalized name lookup
- `normalize_section_name()`: case-insensitive, whitespace-normalized section name matching
- `agentskill/lib/update_merge.py`: merge helpers for incremental AGENTS.md updates
- `MergePlan`: declarative merge plan with per-section actions (add, replace, preserve, append, prepend)
- `plan_merge()`: diff existing document sections against new analyzer output, producing a merge plan
- `apply_merge()`: execute a merge plan against an `AgentsDocument`, returning the updated document
- Section-level prepend/append with feedback-sourced content
- `agentskill/lib/update_feedback.py`: repo-local feedback loading for AGENTS.md update workflows
- `FeedbackEntry` / `FeedbackFile`: structured models for `.agentskill-feedback.json`
- `load_feedback()`: load and validate feedback file from a repository root
- `apply_feedback()`: merge feedback entries into a merge plan as prepend notes and pinned facts
- `SUPPORTED_SECTION_FEEDBACK_KEYS`: supported feedback instruction types
- `agentskill/lib/update_runner.py`: internal workflow for updating AGENTS.md from current analyzer output
- `update_agents()`: end-to-end update flow: validate repo, run analyzers, diff sections, apply feedback, serialize
- Section filtering with `--only` flag (run specific analyzers)
- Custom output path with `--out` flag
- Configurable `--mode` (overwrite, merge-new, merge-all)
- `agentskill.main`: `update` subcommand for updating or creating AGENTS.md
- `PLANNER.md`: release planner system prompt for generating implementation-ready PR briefs

### Changed

- CLI now exposes `update` command alongside existing `analyze` and individual analyzer commands
- README updated with update workflow documentation

## [0.6.0] - 2026-04-28

### Added

- Shared language registry: `agentskill/common/languages.py` with `LanguageSpec`, 15 languages, 6 helper functions
- `language_for_path()`, `language_for_extension()`, `language_by_id()`, `is_test_path()`, `is_supported_language()`, `all_language_specs()`
- TypeScript and JavaScript parity across graph, symbols, and tests analyzers
- Comment stripping for JS/TS sources
- ES import and re-export extraction with line numbers
- CommonJS `require()` extraction
- Local relative import resolution with candidate extensions (.ts/.tsx/.js/.jsx/.mjs/.cjs + index variants)
- TypeScript symbol extraction: functions, classes, interfaces, type aliases, arrow functions, constants with exported flag
- TypeScript test mapping: `.test.ts`/`.spec.ts` to source files
- TypeScript framework detection from package.json (jest, vitest, mocha)
- `.cjs` extension support across analyzers
- Go and Rust parity across graph, symbols, and tests analyzers
- Go module path detection from `go.mod`
- Go import extraction with line numbers (single imports and import blocks)
- Go package boundary detection by directory
- Go symbol extraction: functions, methods, structs, interfaces, type aliases, constants, variables
- Go test mapping: `*_test.go` to source files
- Java and Kotlin support across analyzers and tests
- C#, C, and C++ support across analyzers and tests
- Ruby, PHP, and Bash support across analyzers and tests
- Swift and Objective-C support across analyzers and tests
- Config analyzer with multi-language config detection
- Language-specific example repositories under `examples/`
- Comprehensive test coverage: 345 tests passing

### Changed

- `scan` command migrated to use `language_for_path()` from shared registry
- `measure` command migrated to use `language_for_extension()` from shared registry
- `graph` analyzer: Go edges now include accurate line numbers
- `graph` analyzer: added Rust module/use graph with `mod` and `use` statement extraction
- `graph` analyzer: added JavaScript file collection with `.cjs` extension
- `symbols` analyzer: Go extraction enhanced with methods, interfaces, type aliases, and variables
- `symbols` analyzer: added Rust symbol extraction with structs, enums, traits, impls, constants, statics
- `tests` analyzer: added Go and Rust test detection and mapping
- `tests` analyzer: added Java, Kotlin, C#, C, C++, Ruby, PHP, Bash, Swift, Objective-C framework detection

### Added

- `agentskill/lib/references.py`: reference source, document, load result, and metadata models
- `load_local_reference()` / `load_local_references()`: load AGENTS.md from local directories
- `load_remote_reference()` / `load_remote_references()`: load AGENTS.md from remote repos via shallow clone
- `_run_git()`: subprocess helper with 60s timeout and error capture
- `agentskill/lib/reference_adaptation.py`: reference adaptation engine with heuristic classification
- `ReferenceSection`, `AdaptedConvention`, `ReferenceAdaptationResult`: frozen dataclasses for section splitting and convention classification
- `split_markdown_sections()`: heading-based Markdown section extraction
- `adapt_reference()` / `adapt_references()`: classify conventions as applicable, mismatched, uncertain, or ignored
- Category detection with priority ordering: directory_structure, testing, formatter, linter, type_checker, git
- Language/tool extraction and target analysis comparison
- Directory path matching against scan tree
- `agentskill/lib/reference_questions.py`: gap detection and targeted question generation
- `ReferenceQuestion` model with section, question, reason, category, source, blocking, options
- `generate_reference_questions()`: produce targeted questions from uncertain and mismatched conventions
- Selective question generation: irrelevant mismatches filtered, ecosystem-aware relevance checks
- Conflict detection across multiple references proposing different conventions
- Question deduplication and deterministic ordering
- `agentskill/lib/reference_initialization.py`: empty-project initialization from references
- `is_empty_target()`: detect empty or near-empty target repositories
- `build_reference_metadata()`: build deterministic metadata from loaded documents
- `render_reference_metadata_block()`: render metadata as Markdown HTML comment with JSON
- `ReferenceInitializationResult`: structured result with adapted references, questions, metadata, warnings
- `initialize_from_references()`: end-to-end initialization flow
- `successful_reference_documents()`: filter load results to successful documents
- `AGENTSKILL_VERSION` constant

## [0.4.0] - 2026-04-27

### Added

- `agentskill/lib/parsers.py`: shared TOML and YAML parser loading with optional dependency fallback
- `load_toml` / `load_yaml`: strict parsers that raise `ParserUnavailableError` when deps are missing
- `load_toml_safe` / `load_yaml_safe`: graceful parsers returning `{}` on any error
- Comprehensive config parsing tests with real-world fixtures for Python, JS, Go, and Rust

### Changed

- Replaced custom TOML parsing in `config.py` with `tomllib` / `tomli` via shared parser
- Replaced custom YAML parsing in `config.py` with `PyYAML` `safe_load` via shared parser
- Moved `tomli` and `PyYAML` to optional `[parsers]` dependency group

### Removed

- `_parse_toml`, `_parse_toml_value`, `_split_toml_array`: replaced by real TOML parser
- `_parse_yaml_simple`, `_yaml_scalar`: replaced by real YAML parser

## [0.3.0] - 2026-04-26

### Added

- Logging infrastructure: `agentskill/lib/logging_utils.py` with configurable log level and exception capture
- Output path validation: `--out` paths are validated; parent directories are created automatically
- Per-analyzer timeout logging: runner logs when an analyzer exceeds its deadline
- `write_output` exception handling: captures and logs JSON serialization errors

### Changed

- `_run` in `git.py` now returns stderr alongside stdout, and logs command failures
- `run_all` logs per-analyzer failures with tracebacks instead of silently swallowing them

## [0.2.0] - 2026-04-26

### Added

- GitHub Actions CI workflows: build, test, verify, and main branch checks
- `tomli` runtime dependency for Python < 3.11 TOML support

### Changed

- Bumped minimum Python version to 3.10
- Switched build backend to `setuptools.build_meta`
- Expanded `py-modules` to include `cli` for correct CLI invocation

### Fixed

- Import order error flagged by ruff
- CLI invocation error caused by missing `py-modules` declaration

## [0.1.0] - 2026-04-26

### Added

- Initial release of agentskill
- `analyze` command: run all analyzers and synthesize an `AGENTS.md` report
- `scan` analyzer: directory tree mapping, file inventory, suggested read order
- `measure` analyzer: exact indentation, line length percentiles, blank line distributions
- `config` analyzer: formatter, linter, and type-checker detection with config excerpts
- `git` analyzer: commit prefixes, branch naming, merge strategy, and signing detection
- `graph` analyzer: internal import graph, circular dependencies, most-depended modules
- `symbols` analyzer: symbol name extraction, naming pattern clustering, affix detection
- `tests` analyzer: test-to-source mapping, framework detection, fixture extraction
- Parallel analyzer execution via `ThreadPoolExecutor`
- Pretty-printed and machine-readable JSON output modes (`--pretty`, `--json`)
- `--out` flag to write report to a file
- `--language` flag to override auto-detected language
- Language-agnostic analysis engine supporting Python, JavaScript/TypeScript, Rust, Go, and others
- Multiple output example formats: `SINGLE_LANGUAGE.md`, `MULTI_LANGUAGE.md`, `MONOREPO.md`
- `SYSTEM.md`: behavioral spec for the synthesis step
- `SKILL.md`: OpenClaw AgentSkill manifest
- `AGENTS.md`: self-documented analysis rules
- Full test suite with pytest covering all modules
- `pyproject.toml` with `project.scripts` entry points
- Development dependencies: `ruff`, `pytest`
