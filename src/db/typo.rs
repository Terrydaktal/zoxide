use std::cmp::Ordering;

use fuzzy_rank::path::PreparedPath;
use fuzzy_rank::path::fuzzy::PathMatchScratch;
pub use fuzzy_rank::path::fuzzy::TypoQuery;

use crate::db::{Dir, Epoch};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PathMatchClass {
    ExactWholeBasename,
    ExactBasename,
    ExactAncestor,
    TypoBasename,
    TypoAncestor,
}

#[derive(Clone, Debug)]
pub struct TypoMatch<'a> {
    pub dir: &'a Dir<'a>,
    pub exact: bool,
    pub ratio: f64,
    pub core_typo_cost: usize,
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
            position: inner.position,
            inner,
        }
    }

    pub(crate) fn cmp_after_lexical(&self, other: &Self) -> Ordering {
        self.inner.compare_after_lexical(&other.inner)
    }

    pub fn insertions(&self) -> &[usize] {
        self.inner.insertions.aligned()
    }

    pub fn segment(&self) -> &[usize] {
        &self.inner.segment
    }

    pub(crate) fn cmp_lexical(&self, other: &Self) -> Ordering {
        self.inner.compare_lexical(&other.inner)
    }

    pub(crate) fn cmp_model_guard(&self, other: &Self) -> Ordering {
        self.model_class().cmp(&other.model_class()).then_with(|| self.cmp_lexical(other))
    }

    pub fn exact_whole_basename_component(&self) -> bool {
        self.inner.exact_whole_basename_component()
    }

    pub fn model_class(&self) -> PathMatchClass {
        if self.exact_whole_basename_component() {
            return PathMatchClass::ExactWholeBasename;
        }

        let basename_match = self.segment().first().copied().unwrap_or_default() != 0;
        match (self.exact, basename_match) {
            (true, true) => PathMatchClass::ExactBasename,
            (true, false) => PathMatchClass::ExactAncestor,
            (false, true) => PathMatchClass::TypoBasename,
            (false, false) => PathMatchClass::TypoAncestor,
        }
    }

    pub fn rank_features(&self) -> fuzzy_rank::path::fuzzy::PathRankFeatures {
        self.inner.rank_features()
    }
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

pub fn best_typo_match_prepared_dir<'a>(
    query: &TypoQuery,
    dir: &'a Dir<'a>,
    prepared: &PreparedPath<'a>,
    now: Epoch,
    scratch: &mut PathMatchScratch,
) -> Option<TypoMatch<'a>> {
    let score = dir.score(now);
    let candidate = query.best_typo_match_prepared_with_scratch(prepared, score, scratch)?;
    Some(TypoMatch::from_path_match(dir, candidate))
}

pub fn is_ambiguous(first: &TypoMatch<'_>, second: &TypoMatch<'_>) -> bool {
    fuzzy_rank::path::fuzzy::is_ambiguous(&first.inner, &second.inner)
}
