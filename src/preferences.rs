use std::{collections::HashMap, path::PathBuf};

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
    index: HashMap<String, HashMap<String, (u32, Epoch)>>,
    model: PathRankModel,
    dirty: bool,
}

impl PreferenceStore {
    pub fn open() -> Result<Self> {
        let path = config::data_dir()?.join("preferences.zo");
        let (entries, model) = match std::fs::read(&path) {
            Ok(bytes) => deserialize(&bytes).unwrap_or_default(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (Vec::new(), PathRankModel::default())
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("could not read preferences: {}", path.display()));
            }
        };
        Ok(Self { path, index: build_index(&entries), entries, model, dirty: false })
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
        self.index.get(query)?.get(path).copied()
    }

    pub fn record(&mut self, query: &str, path: &str, now: Epoch) {
        let query = normalize_query(query);
        if query.is_empty() || path.is_empty() {
            return;
        }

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
            1
        };
        self.index.entry(query.clone()).or_default().insert(path.to_owned(), (uses, now));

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
        candidates: impl IntoIterator<Item = PathRankFeatures>,
    ) {
        let candidates = candidates.into_iter().collect::<Vec<_>>();
        if self.model.learn_preference(preferred, &candidates) != 0 {
            self.dirty = true;
        }
    }

    fn prune_query(&mut self, query: &str) {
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
        self.index = build_index(&self.entries);
    }
}

fn build_index(entries: &[PreferenceEntry]) -> HashMap<String, HashMap<String, (u32, Epoch)>> {
    let mut index = HashMap::new();
    for entry in entries {
        index
            .entry(entry.query.clone())
            .or_insert_with(HashMap::new)
            .insert(entry.path.clone(), (entry.uses, entry.last_used));
    }
    index
}

pub(crate) fn normalize_query(query: &str) -> String {
    query.split_whitespace().map(|token| token.to_lowercase()).collect::<Vec<_>>().join(" ")
}

fn serialize(entries: &[PreferenceEntry], model: PathRankModel) -> Result<Vec<u8>> {
    bincode::options()
        .with_fixint_encoding()
        .serialize(&PreferenceFile {
            version: VERSION,
            entries: entries.to_vec(),
            model_bias: model.bias,
            model_weights: model.weights.to_vec(),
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
    fn query_keys_are_case_and_whitespace_insensitive() {
        let mut store = PreferenceStore {
            path: Path::new("/tmp/preferences").to_owned(),
            entries: Vec::new(),
            index: HashMap::new(),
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
            index: HashMap::new(),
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
            index: HashMap::new(),
            model: PathRankModel::default(),
            dirty: false,
        };
        let preferred =
            best_match("/home/lewis/applicationlauncher", 0.0, "app").unwrap().rank_features();
        let rejected = best_match("/home/lewis/apq", 0.0, "app").unwrap().rank_features();

        store.learn_preference(&preferred, [rejected.clone()]);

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
