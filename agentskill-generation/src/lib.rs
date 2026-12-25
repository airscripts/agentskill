#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use agentskill_analyzers::run_evidence;
use agentskill_core::config::{RepositoryConfig, SignatureMode, load as load_config};
use agentskill_core::document::{normalize_section_name, parse};
use agentskill_core::error::{AgentskillError, Result, validate_repo};
use agentskill_core::language::language_by_id;
use serde_json::{Value, json};

mod commands;
mod markdown;
mod paths;
mod signature;

pub use signature::reconcile_signature;

use markdown::Parts;
use paths::Repository;

const OPERATIONAL_TOKEN_TARGET: usize = 1_000;
const OPERATIONAL_TOKEN_HARD_LIMIT: usize = 1_500;
const PROVENANCE_FIELDS: &[(&str, &str, &str, &str)] = &[
    (
        "agentskill version:",
        "missing_provenance_version",
        "agentskill.version",
        "Agentskill version is missing from provenance",
    ),
    (
        "evidence schema version:",
        "missing_provenance_schema",
        "evidence.schema_version",
        "evidence schema version is missing from provenance",
    ),
    (
        "repository revision:",
        "missing_provenance_revision",
        "repository.revision",
        "repository revision is missing from provenance",
    ),
    (
        "configuration:",
        "missing_provenance_configuration",
        "configuration.signature",
        "configuration source is missing from provenance",
    ),
    (
        "maintainer-confirmed decisions:",
        "missing_provenance_decisions",
        "maintainer.decisions",
        "maintainer-confirmed decisions are missing from provenance",
    ),
    (
        "unresolved uncertainty:",
        "missing_provenance_uncertainty",
        "repository.uncertainty",
        "unresolved uncertainty is missing from provenance",
    ),
];

/// Validates the repository's LLM-authored AGENTS documents without writing.
pub fn validate(repo: &str) -> Result<Value> {
    validate_with_mode(repo, SignatureMode::Auto)
}

/// Validates documents using an ephemeral signature override.
pub fn validate_with_mode(repo: &str, mode: SignatureMode) -> Result<Value> {
    validate_with_mode_and_scopes(repo, mode, None)
}

/// Validates root and selected managed scoped documents.
pub fn validate_with_mode_and_scopes(
    repo: &str,
    mode: SignatureMode,
    selected: Option<&[String]>,
) -> Result<Value> {
    let checks = Checks::new(repo, mode)?;
    let mut findings = Vec::new();

    if !checks.configuration.valid {
        findings.push(finding(
            "invalid_configuration",
            "error",
            "agentskill.toml",
            checks.configuration_error(),
            None,
        ));
    }

    let root = checks.root();
    let operational = root.join("AGENTS.md");
    let reference = root.join("AGENTS.reference.md");

    if checks.repository.has_document(&operational) {
        findings.extend(checks.structure_findings(&operational)?);
        findings.extend(checks.current_findings(&operational)?);
    } else {
        findings.push(finding(
            "missing_document",
            "error",
            "AGENTS.md",
            "AGENTS.md not found",
            None,
        ));
    }

    if checks.repository.has_document(&reference) {
        findings.extend(checks.structure_findings(&reference)?);
        findings.extend(checks.current_findings(&reference)?);
    }

    let mut validated = Vec::new();

    let scopes = checks.scoped_findings(repo, selected, &mut findings, |document, findings| {
        findings.extend(checks.structure_findings(document)?);
        findings.extend(checks.current_findings(document)?);

        if document.ends_with("AGENTS.md") {
            validated.push(checks.display(document.parent().unwrap_or(root)));
        }

        Ok(())
    })?;

    let messages = |severity: &str| {
        findings
            .iter()
            .filter(|finding| finding["severity"] == severity)
            .map(|finding| {
                let document = finding["document"].as_str().unwrap_or_default();
                let message = finding["message"].as_str().unwrap_or_default();

                if message.starts_with(document) {
                    message.to_string()
                } else {
                    format!("{document}: {message}")
                }
            })
            .collect::<Vec<_>>()
    };

    let errors = messages("error");
    let warnings = messages("warning");

    Ok(json!({
        "valid": errors.is_empty(),
        "errors": errors,
        "warnings": warnings,
        "findings": findings,
        "configuration": configuration_value(&checks.configuration, mode),
        "files": {
            "operational": "AGENTS.md",
            "reference": checks.repository.has_document(&reference).then_some("AGENTS.reference.md"),
        },
        "scopes": scopes,
        "validated_scopes": validated,
    }))
}

/// Reports what the repository no longer supports, without writing.
pub fn drift(repo: &str) -> Result<Value> {
    drift_with_mode(repo, SignatureMode::Auto)
}

/// Reports drift using an ephemeral signature override.
pub fn drift_with_mode(repo: &str, mode: SignatureMode) -> Result<Value> {
    drift_with_mode_and_scopes(repo, mode, None)
}

/// Reports drift for root and selected managed scoped documents.
pub fn drift_with_mode_and_scopes(
    repo: &str,
    mode: SignatureMode,
    selected: Option<&[String]>,
) -> Result<Value> {
    let checks = Checks::new(repo, mode)?;

    if !checks.configuration.valid {
        return Err(AgentskillError::InvalidArgument(
            checks.configuration_error().into(),
        ));
    }

    let root = checks.root();
    let operational = root.join("AGENTS.md");
    let reference = root.join("AGENTS.reference.md");

    if !checks.repository.has_document(&operational) {
        return Err(AgentskillError::InvalidPath("AGENTS.md not found".into()));
    }

    let mut issues = checks.current_findings(&operational)?;
    let mut referenced = checks.referenced_paths(&operational)?;

    if checks.repository.has_document(&reference) {
        issues.extend(checks.current_findings(&reference)?);
        issues.extend(checks.provenance_drift(&reference)?);
        referenced.extend(checks.referenced_paths(&reference)?);
    }

    let mut managed = Vec::new();

    let scopes = checks.scoped_findings(repo, selected, &mut issues, |document, issues| {
        issues.extend(checks.current_findings(document)?);

        if document.ends_with("AGENTS.md") {
            managed.push(checks.display(document.parent().unwrap_or(root)));
        } else {
            issues.extend(checks.provenance_drift(document)?);
        }

        Ok(())
    })?;

    let provenance = |label| -> Result<Option<String>> {
        Ok(if checks.repository.has_document(&reference) {
            provenance_field(&checks.repository.read(&reference)?, label)
        } else {
            None
        })
    };

    let evidence = checks.evidence()?;
    let reference_version = provenance("agentskill version:")?;
    let reference_revision = provenance("repository revision:")?;

    let revision_changed = reference_revision
        .as_deref()
        .zip(evidence["repository"]["revision"].as_str())
        .is_some_and(|(reference, current)| reference != current);

    Ok(json!({
        "analysis_complete": true,
        "stale": issues.iter().any(|issue| issue["severity"] != "info"),
        "issues": issues,
        "configuration": configuration_value(&checks.configuration, mode),
        "agentskill_version": evidence["agentskill_version"],
        "repository_revision": evidence["repository"]["revision"],
        "reference_version": reference_version,
        "reference_revision": reference_revision,
        "revision_changed": revision_changed,
        "referenced_paths": referenced,
        "scopes": scopes,
        "managed_scopes": managed,
    }))
}

/// The checks of one repository, which `validate` and `drift` share.
struct Checks {
    repository: Repository,
    configuration: RepositoryConfig,
    signature_enabled: bool,
    evidence: OnceCell<Value>,
}

impl Checks {
    fn new(repo: &str, mode: SignatureMode) -> Result<Self> {
        let root = validate_repo(repo)?;
        let configuration = load_config(&root);

        Ok(Self {
            signature_enabled: configuration.resolved_signature(mode),
            repository: Repository::new(&root),
            configuration,
            evidence: OnceCell::new(),
        })
    }

    fn root(&self) -> &Path {
        self.repository.root()
    }

    fn configuration_error(&self) -> &str {
        self.configuration
            .error
            .as_deref()
            .unwrap_or("invalid agentskill.toml")
    }

    /// The facts are those of the whole repository, so one run serves every scope.
    fn evidence(&self) -> Result<&Value> {
        if self.evidence.get().is_none() {
            let evidence = run_evidence(self.root().to_string_lossy().as_ref(), None)?;
            let _ = self.evidence.set(evidence);
        }

        Ok(self.evidence.get().unwrap_or(&Value::Null))
    }

    /// The path of a file or folder from the root, with slashes on every system.
    fn display(&self, path: &Path) -> String {
        path.strip_prefix(self.root())
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn referenced_paths(&self, document: &Path) -> Result<BTreeSet<String>> {
        let parts = markdown::parts(&self.repository.read(document)?);
        let folder = document.parent().unwrap_or(self.root());

        Ok(paths::referenced(&self.repository, folder, &parts)
            .into_iter()
            .collect())
    }

    /// What can become wrong while a document stays the same.
    fn current_findings(&self, document: &Path) -> Result<Vec<Value>> {
        let content = self.repository.read(document)?;
        let parts = markdown::parts(&content);
        let display = self.display(document);
        let folder = document.parent().unwrap_or(self.root());
        let is_operational = document.ends_with("AGENTS.md");
        let mut findings = Vec::new();

        let mut add = |kind: &str, severity: &str, message: &str, subject: Option<&str>| {
            findings.push(finding(kind, severity, &display, message, subject));
        };

        // A nested document can name the reference at the root.
        let misses_reference = is_operational
            && content.contains("AGENTS.reference.md")
            && !self
                .repository
                .has_document(&folder.join("AGENTS.reference.md"))
            && !self
                .repository
                .has_document(&self.root().join("AGENTS.reference.md"));

        if misses_reference {
            add(
                "missing_reference_document",
                "error",
                "AGENTS.md references missing AGENTS.reference.md",
                Some("AGENTS.reference.md"),
            );
        }

        for path in paths::missing(&self.repository, folder, &parts) {
            // A link to it is one mistake, not two.
            if !(misses_reference && path == "AGENTS.reference.md") {
                let message = format!("referenced path does not exist: {path}");

                add("missing_path", "error", &message, Some(&path));
            }
        }

        if let Some(reason) = self.repository.take_unchecked_reason() {
            add("unchecked_paths", "info", reason, None);
        }

        let facts = self.referenced_facts(&parts);

        if !facts.is_empty() {
            for issue in fact_issues(facts, self.evidence()?) {
                add(
                    issue.kind,
                    issue.severity,
                    &issue.message,
                    Some(&issue.fact),
                );
            }
        }

        for command in commands::unsupported(&self.repository, folder, &parts) {
            add(
                "unverified_command",
                "warning",
                "command has no matching repository support",
                Some(&command),
            );
        }

        for issue in signature::issues(&content, self.signature_enabled) {
            add(issue.kind(), "error", issue.message(), None);
        }

        if !is_operational {
            for issue in provenance_issues(&content) {
                add(issue.kind, "error", issue.message, Some(issue.fact));
            }
        }

        Ok(findings)
    }

    /// What only a change of the document itself makes wrong.
    fn structure_findings(&self, document: &Path) -> Result<Vec<Value>> {
        let content = self.repository.read(document)?;
        let display = self.display(document);
        let is_operational = document.ends_with("AGENTS.md");
        let sections = parse(&content).sections;
        let mut headings = BTreeSet::new();
        let mut findings = Vec::new();

        let mut add = |kind: &str, severity: &str, message: &str, subject: Option<&str>| {
            findings.push(finding(kind, severity, &display, message, subject));
        };

        for section in &sections {
            let key = normalize_section_name(&section.heading);

            if !headings.insert(key.clone()) {
                let message = format!("duplicate heading {key:?}");

                add("duplicate_heading", "error", &message, None);
            }
        }

        let free_regions = sections
            .iter()
            .filter(|section| {
                section.level == 2 && normalize_section_name(&section.heading) == "free region"
            })
            .count();

        if is_operational && free_regions == 0 {
            add(
                "missing_free_region",
                "error",
                "missing required ## Free Region section",
                Some("Free Region"),
            );
        } else if free_regions > 1 {
            add(
                "duplicate_free_region",
                "error",
                "duplicate ## Free Region sections",
                Some("Free Region"),
            );
        }

        if is_operational
            && self
                .repository
                .has_document(&document.with_file_name("AGENTS.reference.md"))
            && !content.contains("AGENTS.reference.md")
        {
            add(
                "unreferenced_reference_document",
                "error",
                "AGENTS.md must reference local AGENTS.reference.md when it exists",
                Some("AGENTS.reference.md"),
            );
        }

        if !content.ends_with('\n') {
            add(
                "missing_trailing_newline",
                "warning",
                "missing trailing newline",
                None,
            );
        }

        let tokens = approximate_tokens(&content);

        if is_operational && tokens > OPERATIONAL_TOKEN_HARD_LIMIT {
            let message = format!(
                "{display} is approximately {tokens} tokens; hard limit is {OPERATIONAL_TOKEN_HARD_LIMIT}"
            );

            add("operational_token_limit", "error", &message, None);
        } else if is_operational && tokens > OPERATIONAL_TOKEN_TARGET {
            let message = format!(
                "{display} is approximately {tokens} tokens; target is {OPERATIONAL_TOKEN_TARGET}"
            );

            add("operational_token_target", "warning", &message, None);
        }

        Ok(findings)
    }

    /// Whether a reference comes from this program and this commit.
    fn provenance_drift(&self, reference: &Path) -> Result<Vec<Value>> {
        let content = self.repository.read(reference)?;
        let display = self.display(reference);
        let evidence = self.evidence()?;
        let mut findings = Vec::new();

        if let Some(version) = provenance_field(&content, "agentskill version:")
            && Some(version.as_str()) != evidence["agentskill_version"].as_str()
        {
            let current = evidence["agentskill_version"].as_str().unwrap_or("unknown");

            let message = format!(
                "reference was generated with Agentskill version {version}, current version is {current}"
            );

            findings.push(finding(
                "stale_version",
                "warning",
                &display,
                &message,
                Some("agentskill.version"),
            ));
        }

        if let Some(revision) = provenance_field(&content, "repository revision:")
            && let Some(current) = evidence["repository"]["revision"].as_str()
            && revision != current
        {
            let message = format!(
                "reference revision {revision} differs from current repository revision; refresh provenance when guidance changes"
            );

            findings.push(finding(
                "changed_revision",
                "info",
                &display,
                &message,
                Some("repository.revision"),
            ));
        }

        Ok(findings)
    }

    /// Runs a check on every document of the selected scopes, and compares their rules.
    fn scoped_findings(
        &self,
        repo: &str,
        selected: Option<&[String]>,
        findings: &mut Vec<Value>,
        mut check: impl FnMut(&Path, &mut Vec<Value>) -> Result<()>,
    ) -> Result<Value> {
        let scopes = agentskill_analyzers::run_scopes(repo, selected)?;

        for scope in scopes["scopes"].as_array().into_iter().flatten() {
            let path = scope["path"].as_str().unwrap_or(".");

            if path == "." {
                continue;
            }

            let folder = self.root().join(path);
            let operational = folder.join("AGENTS.md");
            let reference = folder.join("AGENTS.reference.md");

            if !self.repository.has_document(&operational) {
                findings.push(finding(
                    "missing_scoped_document",
                    "info",
                    path,
                    "scope candidate has no AGENTS.md; creation is explicit",
                    Some(path),
                ));

                continue;
            }

            let content = self.repository.read(&operational)?;

            if !has_scope_metadata(&content) {
                findings.push(finding(
                    "legacy_scoped_document",
                    "warning",
                    path,
                    "scoped document lacks managed ## Scope metadata; review before adoption",
                    Some(path),
                ));

                continue;
            }

            let parent = scope["parent"].as_str().unwrap_or(".");

            for issue in scope_metadata_issues(&content, path, parent) {
                findings.push(finding(
                    "invalid_scope_metadata",
                    "error",
                    path,
                    &issue,
                    Some(path),
                ));
            }

            check(&operational, findings)?;

            if self.repository.has_document(&reference) {
                check(&reference, findings)?;
            }
        }

        let all_scopes = if selected.is_some() {
            agentskill_analyzers::run_scopes(repo, None)?
        } else {
            scopes.clone()
        };

        findings.extend(relationship_findings(
            &self.repository,
            &scopes["scopes"],
            &all_scopes["scopes"],
        )?);

        Ok(scopes["scopes"].clone())
    }

    /// The identifiers of facts that a document names.
    fn referenced_facts(&self, parts: &Parts) -> BTreeSet<String> {
        parts
            .code
            .iter()
            .filter(|code| self.is_fact(code))
            .cloned()
            .collect()
    }

    /// `test.skip`, `language.id`, and `[tool.ruff.lint]` are code of the repository.
    fn is_fact(&self, code: &str) -> bool {
        match code.split('.').collect::<Vec<_>>()[..] {
            ["architecture", "monorepo_boundaries"] | ["configuration", "signature"] => true,
            ["language", language] => language_by_id(language).is_some(),
            ["test", "command", number] => number.parse::<usize>().is_ok(),
            ["test", "representative", language] => is_name(language),
            ["tool", _, "formatter" | "linter" | "type_checker"] => true,
            // The same form as a table of a Python project.
            ["tool", language, kind] => {
                is_name(language) && is_name(kind) && !self.repository.has_ending("pyproject.toml")
            }
            _ => false,
        }
    }
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_-".contains(character))
}

fn has_scope_metadata(content: &str) -> bool {
    parse(content)
        .sections
        .iter()
        .any(|section| section.level == 2 && normalize_section_name(&section.heading) == "scope")
}

fn scope_metadata_issues(content: &str, path: &str, parent: &str) -> Vec<String> {
    let body = parse(content)
        .sections
        .into_iter()
        .find(|section| section.level == 2 && normalize_section_name(&section.heading) == "scope")
        .map(|section| section.body)
        .unwrap_or_default();

    let mut issues = Vec::new();
    if scope_metadata_value(&body, "path").as_deref() != Some(path) {
        issues.push(format!("scope metadata must declare path: {path}"));
    }

    if scope_metadata_value(&body, "parent").as_deref() != Some(parent) {
        issues.push(format!("scope metadata must declare parent: {parent}"));
    }

    if scope_metadata_value(&body, "inheritance")
        .is_none_or(|value| !value.to_ascii_lowercase().contains("additive"))
    {
        issues.push("scope metadata must declare additive inheritance".into());
    }
    issues
}

fn scope_metadata_value(body: &str, key: &str) -> Option<String> {
    body.lines().find_map(|line| {
        let line = line.trim().trim_start_matches('-').trim();
        let (line_key, value) = line.split_once(':')?;
        (line_key.trim().eq_ignore_ascii_case(key) && !value.trim().is_empty())
            .then(|| value.trim().to_string())
    })
}

fn relationship_findings(
    repository: &Repository,
    scopes: &Value,
    all_scopes: &Value,
) -> Result<Vec<Value>> {
    let root = repository.root();
    let mut findings = Vec::new();

    for scope in scopes.as_array().into_iter().flatten() {
        let path = scope["path"].as_str().unwrap_or(".");
        if path == "." || scope["status"] != "managed" {
            continue;
        }

        let local_path = root.join(path).join("AGENTS.md");
        let local_rules = managed_rules(&repository.read(&local_path)?);
        let Some(ancestor) = scope["resolution"]["ancestors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .find(|ancestor| {
                if *ancestor == "." {
                    repository.has_document(&root.join("AGENTS.md"))
                } else {
                    all_scopes
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|candidate| {
                            candidate["path"] == *ancestor
                                && candidate["status"] == "managed"
                                && repository.has_document(&root.join(ancestor).join("AGENTS.md"))
                        })
                }
            })
        else {
            continue;
        };

        let ancestor_path = if ancestor == "." {
            root.join("AGENTS.md")
        } else {
            root.join(ancestor).join("AGENTS.md")
        };

        let ancestor_rules = managed_rules(&repository.read(&ancestor_path)?);
        for rule in local_rules.intersection(&ancestor_rules) {
            let mut issue = finding(
                "duplicated_inherited_rule",
                "info",
                path,
                "managed rule duplicates an inherited rule; keep the rule at the nearest owner",
                None,
            );

            issue["ancestor"] = json!(ancestor);
            issue["rule"] = json!(rule);
            findings.push(issue);
        }
        for local_rule in &local_rules {
            for ancestor_rule in &ancestor_rules {
                if contradictory_rules(local_rule, ancestor_rule) {
                    let message =
                        format!("managed rule conflicts with inherited guidance from {ancestor}");

                    let mut issue = finding(
                        "conflicting_inherited_rule",
                        "warning",
                        path,
                        &message,
                        None,
                    );

                    issue["ancestor"] = json!(ancestor);
                    issue["rule"] = json!(local_rule);
                    issue["inherited_rule"] = json!(ancestor_rule);
                    findings.push(issue);
                }
            }
        }
    }

    Ok(findings)
}

fn managed_rules(content: &str) -> BTreeSet<String> {
    parse(content)
        .sections
        .into_iter()
        .filter(|section| {
            !matches!(
                normalize_section_name(&section.heading).as_str(),
                "scope" | "free region"
            )
        })
        .flat_map(|section| {
            section
                .body
                .lines()
                .map(str::trim)
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .filter_map(|line| {
            line.strip_prefix("- ")
                .or_else(|| line.strip_prefix("* "))
                .map(normalize_rule)
        })
        .filter(|line| !line.is_empty())
        .collect()
}

fn normalize_rule(rule: &str) -> String {
    rule.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn contradictory_rules(left: &str, right: &str) -> bool {
    let polarities = [
        ("must not ", false),
        ("do not ", false),
        ("never ", false),
        ("must ", true),
        ("do ", true),
        ("always ", true),
    ];
    polarities.iter().any(|(prefix, polarity)| {
        let Some(left_rest) = left.strip_prefix(prefix) else {
            return false;
        };

        polarities.iter().any(|(other_prefix, other_polarity)| {
            *polarity != *other_polarity
                && right
                    .strip_prefix(other_prefix)
                    .is_some_and(|right_rest| right_rest == left_rest)
        })
    })
}

struct ProvenanceIssue {
    kind: &'static str,
    fact: &'static str,
    message: &'static str,
}

fn provenance_issues(content: &str) -> Vec<ProvenanceIssue> {
    let document = parse(content);

    let Some(section) = document.sections.iter().find(|section| {
        section.level == 2 && normalize_section_name(&section.heading) == "provenance and decisions"
    }) else {
        return vec![ProvenanceIssue {
            kind: "missing_provenance_section",
            fact: "repository.provenance",
            message: "reference document has no ## Provenance And Decisions section",
        }];
    };

    PROVENANCE_FIELDS
        .iter()
        .filter(|(label, _, _, _)| provenance_field(&section.body, label).is_none())
        .map(|(_, kind, fact, message)| ProvenanceIssue {
            kind,
            fact,
            message,
        })
        .collect()
}

fn provenance_field(body: &str, label: &str) -> Option<String> {
    body.lines().find_map(|line| {
        let lower = line.to_ascii_lowercase();
        let (_, value) = lower.split_once(label)?;
        let start = line.len() - value.len();
        let value = line[start..]
            .trim()
            .trim_matches(|character: char| "`.,;:-".contains(character));
        (!value.is_empty()).then(|| value.to_string())
    })
}

struct GuidanceIssue {
    kind: &'static str,
    severity: &'static str,
    fact: String,
    message: String,
}

fn fact_issues(facts: BTreeSet<String>, evidence: &Value) -> Vec<GuidanceIssue> {
    let known = evidence["facts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|fact| Some((fact["id"].as_str()?, fact["confidence"].as_str()?)))
        .collect::<BTreeMap<_, _>>();

    facts
        .into_iter()
        .filter_map(|fact| match known.get(fact.as_str()) {
            Some(confidence) if matches!(*confidence, "inferred" | "uncertain") => {
                Some(GuidanceIssue {
                    kind: "low_confidence_fact",
                    severity: "warning",
                    fact,
                    message: format!("fact is {confidence} and should not become a firm rule"),
                })
            }
            Some(_) => None,
            None => Some(GuidanceIssue {
                kind: "unsupported_fact",
                severity: "error",
                message: "fact is not present in the current evidence".into(),
                fact,
            }),
        })
        .collect()
}

fn configuration_value(configuration: &RepositoryConfig, mode: SignatureMode) -> Value {
    json!({
        "valid": configuration.valid,
        "signature": configuration.resolved_signature(mode),
        "configured_signature": configuration.signature,
        "source": configuration.source.as_str(),
        "mode": mode.as_str(),
        "error": configuration.error,
    })
}

fn finding(
    kind: &str,
    severity: &str,
    document: &str,
    message: &str,
    path_or_fact: Option<&str>,
) -> Value {
    let mut value = serde_json::Map::new();
    value.insert("kind".into(), json!(kind));
    value.insert("severity".into(), json!(severity));
    value.insert("document".into(), json!(document));
    value.insert("message".into(), json!(message));
    if let Some(value_name) = path_or_fact {
        let key = if kind.contains("revision")
            || kind.contains("provenance")
            || kind.ends_with("_fact")
        {
            "fact"
        } else if kind.contains("command") {
            "command"
        } else {
            "path"
        };
        value.insert(key.into(), json!(value_name));
    }

    Value::Object(value)
}

fn approximate_tokens(content: &str) -> usize {
    content.split_whitespace().count() * 4 / 3
}
