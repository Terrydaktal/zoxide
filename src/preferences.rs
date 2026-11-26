use std::{cell::RefCell, collections::HashMap, path::PathBuf};

use anyhow::{Context, Result};
use bincode::Options;
use fuzzy_rank::path::fuzzy::{PATH_RANK_FEATURE_COUNT, PathRankFeatures, PathRankModel};
use serde::{Deserialize, Serialize};

use crate::{config, db::Epoch, util};

const VERSION: u32 = 2;
const MAX_FILE_SIZE: u64 = 8 << 20;
const MAX_ENTRIES: usize = 8_192;
const MAX_PATHS_PER_QUERY: usize = 16;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct PreferenceEntry {
    query: String,
    path: String,
    uses: u32,
    last_used: Epoch,
}

#[derive(Debug, Deserialize, Serialize)]
struct PreferenceFile {
    version: u32,
    entries: Vec<PreferenceEntry>,
    model_bias: f64,
    model_weights: Vec<f64>,
}

#[derive(Serialize)]
struct BorrowedPreferenceFile<'a> {
    version: u32,
    entries: &'a [PreferenceEntry],
    model_bias: f64,
    model_weights: &'a [f64],
}

#[derive(Debug, Default)]
struct QueryPreferences {
    paths: HashMap<String, (u32, Epoch)>,
    entry_count: usize,
}

#[derive(Debug, Deserialize, Serialize)]
struct LegacyPreferenceFile {
    version: u32,
    entries: Vec<PreferenceEntry>,
}

/// Bounded query-to-destination memory for personal path preferences.
///
/// This is deliberately stored separately from `db.zo`, so existing zoxide
/// databases remain byte-for-byte compatible and a damaged preference file can
/// never prevent the directory database from opening.
#[derive(Debug)]
pub struct PreferenceStore {
    path: PathBuf,
    entries: Vec<PreferenceEntry>,
    index: RefCell<HashMap<String, QueryPreferences>>,
    model: PathRankModel,
    dirty: bool,
}

impl PreferenceStore {
    pub fn open() -> Result<Self> {
        let path = config::data_dir()?.join("preferences.zo");
        let (entries, model) = match util::read_bounded(&path, MAX_FILE_SIZE) {
            Ok(bytes) => deserialize(&bytes).unwrap_or_default(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (Vec::new(), PathRankModel::default())
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("could not read preferences: {}", path.display()));
            }
        };
        Ok(Self { path, index: RefCell::default(), entries, model, dirty: false })
    }

    pub fn save(&mut self) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("could not create preferences directory: {}", parent.display())
            })?;
        }
        let bytes = serialize(&self.entries, self.model)?;
        util::write(&self.path, bytes).context("could not write path preferences")?;
        self.dirty = false;
        Ok(())
    }

    pub(crate) fn preference_normalized(&self, query: &str, path: &str) -> Option<(u32, Epoch)> {
        self.ensure_query_index(query);
        self.index.borrow().get(query)?.paths.get(path).copied()
    }

    fn ensure_query_index(&self, query: &str) {
        if self.index.borrow().contains_key(query) {
            return;
        }
        let mut preferences = QueryPreferences::default();
        for entry in self.entries.iter().filter(|entry| entry.query == query) {
            preferences.paths.insert(entry.path.clone(), (entry.uses, entry.last_used));
            preferences.entry_count += 1;
        }
        self.index.borrow_mut().insert(query.to_owned(), preferences);
    }

    pub fn record(&mut self, query: &str, path: &str, now: Epoch) {
        let query = normalize_query(query);
        if query.is_empty() || path.is_empty() {
            return;
        }
        self.ensure_query_index(&query);

        let uses = if let Some(entry) =
            self.entries.iter_mut().find(|entry| entry.query == query && entry.path == path)
        {
            entry.uses = entry.uses.saturating_add(1);
            entry.last_used = now;
            entry.uses
        } else {
            self.entries.push(PreferenceEntry {
                query: query.clone(),
                path: path.to_owned(),
                uses: 1,
                last_used: now,
            });
            self.index.get_mut().get_mut(&query).unwrap().entry_count += 1;
            1
        };
        let paths = &mut self.index.get_mut().get_mut(&query).unwrap().paths;
        if let Some(preference) = paths.get_mut(path) {
            *preference = (uses, now);
        } else {
            paths.insert(path.to_owned(), (uses, now));
        }

        self.prune_query(&query);
        self.prune_total();
        self.dirty = true;
    }

    pub fn model(&self) -> PathRankModel {
        self.model
    }

    /// Performs a bounded pairwise perceptron update for an explicit
    /// correction. The preferred candidate is trained above every other
    /// candidate that the matcher considered for the same query.
    pub fn learn_preference(
        &mut self,
        preferred: &PathRankFeatures,
        candidates: &[PathRankFeatures],
    ) -> bool {
        let changed = self.model.learn_preference(preferred, candidates) != 0;
        if changed {
            self.dirty = true;
        }
        changed
    }

    fn prune_query(&mut self, query: &str) {
        if self.index.get_mut().get(query).unwrap().entry_count <= MAX_PATHS_PER_QUERY {
            return;
        }
        let mut indices = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.query == query)
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        if indices.len() <= MAX_PATHS_PER_QUERY {
            return;
        }
        indices.sort_unstable_by(|left, right| {
            self.entries[*right]
                .uses
                .cmp(&self.entries[*left].uses)
                .then_with(|| self.entries[*right].last_used.cmp(&self.entries[*left].last_used))
        });
        let keep = indices
            .into_iter()
            .take(MAX_PATHS_PER_QUERY)
            .map(|index| self.entries[index].path.clone())
            .collect::<std::collections::HashSet<_>>();
        self.entries.retain(|entry| entry.query != query || keep.contains(&entry.path));
        self.rebuild_index();
    }

    fn prune_total(&mut self) {
        if self.entries.len() <= MAX_ENTRIES {
            return;
        }
        self.entries.sort_unstable_by(|left, right| {
            right.uses.cmp(&left.uses).then_with(|| right.last_used.cmp(&left.last_used))
        });
        self.entries.truncate(MAX_ENTRIES);
        self.rebuild_index();
    }

    fn rebuild_index(&mut self) {
        self.index.get_mut().clear();
    }
}

pub(crate) fn normalize_query(query: &str) -> String {
    query.split_whitespace().map(|token| token.to_lowercase()).collect::<Vec<_>>().join(" ")
}

fn serialize(entries: &[PreferenceEntry], model: PathRankModel) -> Result<Vec<u8>> {
    bincode::options()
        .with_fixint_encoding()
        .serialize(&BorrowedPreferenceFile {
            version: VERSION,
            entries,
            model_bias: model.bias,
            model_weights: &model.weights,
        })
        .context("could not serialize path preferences")
}

fn deserialize(bytes: &[u8]) -> Result<(Vec<PreferenceEntry>, PathRankModel)> {
    if bytes.len() as u64 > MAX_FILE_SIZE {
        anyhow::bail!("preference file exceeds size limit")
    }
    let options = bincode::options().with_fixint_encoding().with_limit(MAX_FILE_SIZE);
    if let Ok(file) = options.deserialize::<PreferenceFile>(bytes)
        && file.version == VERSION
        && file.model_weights.len() == PATH_RANK_FEATURE_COUNT
    {
        let mut weights = [0.0; PATH_RANK_FEATURE_COUNT];
        weights.copy_from_slice(&file.model_weights);
        return Ok((file.entries, PathRankModel::new(file.model_bias, weights)));
    }
    let legacy: LegacyPreferenceFile =
        options.deserialize(bytes).context("could not deserialize path preferences")?;
    if legacy.version != 1 {
        anyhow::bail!("unsupported preference file version")
    }
    Ok((legacy.entries, PathRankModel::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fuzzy_rank::path::fuzzy::best_match;
    use std::path::Path;

    #[test]
    fn borrowed_serialization_is_byte_identical_to_owned_format() {
        let entries = vec![PreferenceEntry {
            query: "app launcher".to_owned(),
            path: "/home/\u{e9}l\u{e9}phant".to_owned(),
            uses: 9,
            last_used: 123,
        }];
        let model = PathRankModel::baseline();
        let expected = bincode::options()
            .with_fixint_encoding()
            .serialize(&PreferenceFile {
                version: VERSION,
                entries: entries.clone(),
                model_bias: model.bias,
                model_weights: model.weights.to_vec(),
            })
            .unwrap();
        assert_eq!(serialize(&entries, model).unwrap(), expected);
    }

    #[test]
    fn lazy_query_index_counts_duplicate_entries_and_invalidates_after_pruning() {
        let mut store = PreferenceStore {
            path: Path::new("/tmp/preferences").to_owned(),
            entries: vec![
                PreferenceEntry {
                    query: "app".to_owned(),
                    path: "/duplicate".to_owned(),
                    uses: 1,
                    last_used: 1,
                },
                PreferenceEntry {
                    query: "app".to_owned(),
                    path: "/duplicate".to_owned(),
                    uses: 2,
                    last_used: 2,
                },
                PreferenceEntry {
                    query: "other".to_owned(),
                    path: "/other".to_owned(),
                    uses: 3,
                    last_used: 3,
                },
            ],
            index: RefCell::default(),
            model: PathRankModel::default(),
            dirty: false,
        };
        assert!(store.index.borrow().is_empty());
        assert_eq!(store.preference_normalized("app", "/duplicate"), Some((2, 2)));
        assert_eq!(store.index.borrow().len(), 1);
        assert_eq!(store.index.borrow()["app"].entry_count, 2);
        store.record("app", "/duplicate", 9);
        assert_eq!(store.preference_normalized("app", "/duplicate"), Some((2, 9)));
        for i in 0..20 {
            store.record("app", &format!("/path/{i}"), 10 + i);
        }
        assert!(
            store.entries.iter().filter(|entry| entry.query == "app").count()
                <= MAX_PATHS_PER_QUERY
        );
        assert_eq!(store.preference_normalized("app", "/path/19"), Some((1, 29)));
        assert_eq!(store.preference_normalized("other", "/other"), Some((3, 3)));
        for i in 0..20 {
            let path = format!("/path/{i}");
            let expected = store
                .entries
                .iter()
                .rev()
                .find(|entry| entry.query == "app" && entry.path == path)
                .map(|entry| (entry.uses, entry.last_used));
            assert_eq!(store.preference_normalized("app", &path), expected);
        }
    }

    #[test]
    fn final_policy_top_k_agrees_with_full_sort_with_or_without_model() {
        use crate::db::{Database, Stream, StreamOptions};
        use crate::ranking::PathRanker;

        let root = tempfile::tempdir().unwrap();
        let mut db = Database::open_dir(root.path()).unwrap();
        for i in 0..300 {
            db.add_unchecked(format!("/audit/project{i:03}/applications"), (i % 11) as f64, 1);
        }
        let mut store = PreferenceStore {
            path: root.path().join("preferences.zo"),
            entries: Vec::new(),
            index: RefCell::default(),
            model: PathRankModel::default(),
            dirty: false,
        };
        let keywords = vec!["app".to_owned()];
        for model in [PathRankModel::default(), PathRankModel::baseline()] {
            store.model = model;
            for preference in [false, true] {
                if preference {
                    store.record("app", "/audit/project299/applications", 10);
                }
                let ranker = PathRanker::new(&store, &keywords, 10);
                let mut stream = Stream::new(&mut db, StreamOptions::new(10));
                let candidates = stream.path_matches(&keywords, &[], 10, false);
                let full = ranker.sort(candidates.clone());
                for limit in [1, 2, 5, 256, 300, 301] {
                    let mut best = Vec::new();
                    for candidate in candidates.iter().rev().cloned() {
                        ranker.retain_best(&mut best, candidate, limit);
                    }
                    assert_eq!(
                        best.iter().map(|m| &m.candidate.dir.path).collect::<Vec<_>>(),
                        full.iter().take(limit).map(|m| &m.candidate.dir.path).collect::<Vec<_>>()
                    );
                }
            }
        }
    }

    #[test]
    fn query_keys_are_case_and_whitespace_insensitive() {
        let mut store = PreferenceStore {
            path: Path::new("/tmp/preferences").to_owned(),
            entries: Vec::new(),
            index: RefCell::default(),
            model: PathRankModel::default(),
            dirty: false,
        };
        store.record("  App   Launcher ", "/home/app", 10);
        assert_eq!(store.preference_normalized("app launcher", "/home/app"), Some((1, 10)));
    }

    #[test]
    fn repeated_destination_increases_preference() {
        let mut store = PreferenceStore {
            path: Path::new("/tmp/preferences").to_owned(),
            entries: Vec::new(),
            index: RefCell::default(),
            model: PathRankModel::default(),
            dirty: false,
        };
        store.record("app", "/home/applicationlauncher", 10);
        store.record("app", "/home/applicationlauncher", 20);
        assert_eq!(store.preference_normalized("app", "/home/applicationlauncher"), Some((2, 20)));
    }

    #[test]
    fn explicit_feedback_trains_the_linear_model() {
        let mut store = PreferenceStore {
            path: Path::new("/tmp/preferences").to_owned(),
            entries: Vec::new(),
            index: RefCell::default(),
            model: PathRankModel::default(),
            dirty: false,
        };
        let preferred =
            best_match("/home/lewis/applicationlauncher", 0.0, "app").unwrap().rank_features();
        let rejected = best_match("/home/lewis/apq", 0.0, "app").unwrap().rank_features();

        store.learn_preference(&preferred, std::slice::from_ref(&rejected));

        assert!(store.model().score(&preferred) > store.model().score(&rejected));
    }

    #[test]
    fn persisted_preferences_round_trip_with_model_weights() {
        let entries = vec![PreferenceEntry {
            query: "app".to_owned(),
            path: "/home/applicationlauncher".to_owned(),
            uses: 3,
            last_used: 42,
        }];
        let mut weights = [0.0; PATH_RANK_FEATURE_COUNT];
        weights[0] = 2.5;
        let model = PathRankModel::new(1.5, weights);

        let bytes = serialize(&entries, model).unwrap();
        let (decoded_entries, decoded_model) = deserialize(&bytes).unwrap();

        assert_eq!(decoded_entries, entries);
        assert_eq!(decoded_model, model);
    }
}
