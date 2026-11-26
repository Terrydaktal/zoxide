use std::cell::OnceCell;
use std::cmp::Ordering;

use fuzzy_rank::path::fuzzy::PathRankModel;

use crate::db::{Epoch, TypoMatch};
use crate::preferences::{PreferenceStore, normalize_query};

pub struct RankedPath<'a> {
    pub candidate: TypoMatch<'a>,
    preference: Option<(u32, Epoch)>,
    model_score: OnceCell<f64>,
}

pub struct PathRanker<'a> {
    preferences: &'a PreferenceStore,
    query: String,
    model: PathRankModel,
    now: Epoch,
}

impl<'a> PathRanker<'a> {
    pub fn new(preferences: &'a PreferenceStore, keywords: &[String], now: Epoch) -> Self {
        Self {
            preferences,
            query: normalize_query(&keywords.join(" ")),
            model: preferences.model(),
            now,
        }
    }

    pub fn rank<'p>(&self, candidate: TypoMatch<'p>) -> RankedPath<'p> {
        RankedPath {
            preference: self.preferences.preference_normalized(&self.query, &candidate.dir.path),
            candidate,
            model_score: OnceCell::new(),
        }
    }

    pub fn compare(&self, left: &RankedPath<'_>, right: &RankedPath<'_>) -> Ordering {
        left.candidate
            .cmp_model_guard(&right.candidate)
            .then_with(|| right.preference.cmp(&left.preference))
            .then_with(|| self.compare_model(left, right))
            .then_with(|| left.candidate.cmp_after_lexical(&right.candidate))
    }

    fn compare_model(&self, left: &RankedPath<'_>, right: &RankedPath<'_>) -> Ordering {
        if self.model.is_active() {
            self.model_score(right).total_cmp(&self.model_score(left))
        } else {
            Ordering::Equal
        }
    }

    fn model_score(&self, path: &RankedPath<'_>) -> f64 {
        *path.model_score.get_or_init(|| {
            path.candidate.dir.score(self.now).max(0.0).ln_1p()
                + 0.5 * self.model.score(&path.candidate.rank_features()).tanh()
        })
    }

    pub fn sort<'p>(&self, candidates: Vec<TypoMatch<'p>>) -> Vec<RankedPath<'p>> {
        let mut ranked: Vec<_> =
            candidates.into_iter().map(|candidate| self.rank(candidate)).collect();
        ranked.sort_unstable_by(|left, right| self.compare(left, right));
        ranked
    }

    pub fn retain_best<'p>(
        &self,
        best: &mut Vec<RankedPath<'p>>,
        candidate: TypoMatch<'p>,
        limit: usize,
    ) {
        let candidate = self.rank(candidate);
        let index = best.partition_point(|current| self.compare(current, &candidate).is_lt());
        if index < limit {
            best.insert(index, candidate);
            best.truncate(limit);
        }
    }

    pub fn is_ambiguous(&self, first: &RankedPath<'_>, second: &RankedPath<'_>) -> bool {
        first.candidate.cmp_model_guard(&second.candidate).is_eq()
            && first.preference == second.preference
            && self.compare_model(first, second).is_eq()
            && crate::db::typo::is_ambiguous(&first.candidate, &second.candidate)
    }
}
