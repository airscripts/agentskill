use std::path::{Path, PathBuf};

use agentskill_core::fs::{RepoFile, collect_files, read_text};
use agentskill_core::language::{LanguageRole, language_role};

pub fn repo_files(
    repo: &str,
    lang: Option<&str>,
) -> agentskill_core::Result<(PathBuf, Vec<RepoFile>)> {
    let snapshot = RepoSnapshot::load(repo)?.filtered(lang);
    Ok((snapshot.root, snapshot.files))
}

pub struct RepoSnapshot {
    pub root: PathBuf,
    pub files: Vec<RepoFile>,
}

impl RepoSnapshot {
    pub fn load(repo: &str) -> agentskill_core::Result<Self> {
        let root = agentskill_core::error::validate_repo(repo)?;
        let files = collect_files(&root)
            .into_iter()
            .filter(|file| file.language.is_some())
            .collect();

        Ok(Self { root, files })
    }

    pub fn filtered(&self, lang: Option<&str>) -> Self {
        let files = self
            .files
            .iter()
            .filter(|file| {
                lang.is_none_or(|filter| {
                    file.language.is_some_and(|language| language.id == filter)
                })
            })
            .cloned()
            .collect();

        Self {
            root: self.root.clone(),
            files,
        }
    }
}

pub fn text(path: &Path) -> String {
    read_text(path)
}

pub fn is_auxiliary(language: &str) -> bool {
    language_role(language) == Some(LanguageRole::Auxiliary)
}

pub fn insert_language_result(
    result: &mut serde_json::Map<String, serde_json::Value>,
    language: &str,
    value: serde_json::Value,
) {
    if is_auxiliary(language) {
        result
            .entry("auxiliary")
            .or_insert_with(|| serde_json::json!({}))[language] = value;
    } else {
        result.insert(language.into(), value);
    }
}

pub fn percentile(values: &mut [usize], percent: usize) -> usize {
    if values.is_empty() {
        return 0;
    }

    values.sort_unstable();

    let index = ((values.len() * percent) / 100)
        .saturating_sub(1)
        .min(values.len() - 1);
    values[index]
}

/// How much longer work takes for eight times the input: about 8 when it grows with the input, and
/// about 64 when it compares everything with everything. Both sizes take turns and the best time of
/// each counts, so other work on the computer disturbs neither.
#[cfg(test)]
pub fn growth<Input, Output>(
    input: impl Fn(usize) -> Input,
    work: impl Fn(&Input) -> Output,
) -> f64 {
    let (small, large) = (input(1_000), input(8_000));
    let (mut best_small, mut best_large) = (f64::MAX, f64::MAX);

    let time = |input: &Input| {
        let start = std::time::Instant::now();

        std::hint::black_box(work(input));
        start.elapsed().as_secs_f64()
    };

    for _ in 0..20 {
        best_small = best_small.min(time(&small));
        best_large = best_large.min(time(&large));
    }

    best_large / best_small
}

#[cfg(test)]
pub fn file(relative: String) -> RepoFile {
    RepoFile {
        path: PathBuf::from(&relative),
        relative,
        language: agentskill_core::language::language_by_id("rust"),
        bytes: 0,
        lines: 0,
        role: agentskill_core::fs::FileRole::Source,
    }
}
