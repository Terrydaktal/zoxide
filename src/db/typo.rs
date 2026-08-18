use std::cmp::Ordering;

use fuzzy_rank::path::PreparedPath;
use fuzzy_rank::path::fuzzy::PathMatchScratch;
pub use fuzzy_rank::path::fuzzy::TypoQuery;

use crate::db::{Dir, Epoch};

#[derive(Clone, Debug)]
pub struct TypoMatch<'a> {
    pub dir: &'a Dir<'a>,
    pub exact: bool,
    pub ratio: f64,
    pub core_typo_cost: usize,
    pub insertions: Vec<usize>,
    pub segment: Vec<usize>,
    pub position: [usize; 3],
    inner: fuzzy_rank::path::fuzzy::PathMatch<'a>,
}

impl<'a> TypoMatch<'a> {
    fn from_path_match(dir: &'a Dir<'a>, inner: fuzzy_rank::path::fuzzy::PathMatch<'a>) -> Self {
        Self {
            dir,
            exact: inner.exact,
            ratio: inner.ratio,
            core_typo_cost: if inner.exact { 0 } else { inner.operations.core_typo_cost() },
            insertions: inner.insertions.aligned().to_vec(),
            segment: inner.segment.clone(),
            position: inner.position,
            inner,
        }
    }

    pub(crate) fn cmp(&self, other: &Self) -> Ordering {
        self.inner.compare(&other.inner)
    }

    pub fn exact_whole_basename_component(&self) -> bool {
        self.inner.exact_whole_basename_component()
    }

    pub fn rank_features(&self) -> fuzzy_rank::path::fuzzy::PathRankFeatures {
        self.inner.rank_features()
    }
}

pub fn best_match_dir<'a>(
    query: &TypoQuery,
    dir: &'a Dir<'a>,
    now: Epoch,
) -> Option<TypoMatch<'a>> {
    let score = dir.score(now);
    query
        .best_match(dir.path.as_ref(), score)
        .map(|candidate| TypoMatch::from_path_match(dir, candidate))
}

pub fn best_exact_match_dir<'a>(
    query: &TypoQuery,
    dir: &'a Dir<'a>,
    now: Epoch,
) -> Option<TypoMatch<'a>> {
    let score = dir.score(now);
    query
        .best_exact_match(dir.path.as_ref(), score)
        .map(|candidate| TypoMatch::from_path_match(dir, candidate))
}

pub fn best_exact_match_prepared_dir<'a>(
    query: &TypoQuery,
    dir: &'a Dir<'a>,
    prepared: &PreparedPath<'a>,
    now: Epoch,
) -> Option<TypoMatch<'a>> {
    let score = dir.score(now);
    query
        .best_exact_match_prepared(prepared, score)
        .map(|candidate| TypoMatch::from_path_match(dir, candidate))
}

pub fn best_typo_match_dir<'a>(
    query: &TypoQuery,
    dir: &'a Dir<'a>,
    now: Epoch,
) -> Option<TypoMatch<'a>> {
    let score = dir.score(now);
    query
        .best_typo_match(dir.path.as_ref(), score)
        .map(|candidate| TypoMatch::from_path_match(dir, candidate))
}

pub fn best_typo_match_prepared_dir<'a>(
    query: &TypoQuery,
    dir: &'a Dir<'a>,
    prepared: &PreparedPath<'a>,
    now: Epoch,
    scratch: &mut PathMatchScratch,
) -> Option<TypoMatch<'a>> {
    let score = dir.score(now);
    let candidate = query.best_typo_match_prepared_without_exact(prepared, score, scratch)?;
    Some(TypoMatch::from_path_match(dir, candidate))
}

pub fn sort_matches(matches: &mut [TypoMatch<'_>]) {
    matches.sort_unstable_by(TypoMatch::cmp);
}

pub fn is_ambiguous(first: &TypoMatch<'_>, second: &TypoMatch<'_>) -> bool {
    fuzzy_rank::path::fuzzy::is_ambiguous(&first.inner, &second.inner)
}
