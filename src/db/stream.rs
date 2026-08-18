use std::collections::HashSet;
use std::fs;
use std::path::Path;

use glob::Pattern;

use crate::db::typo::{self, TypoMatch};
use crate::db::{Database, Epoch};

pub struct Stream<'a> {
    db: &'a mut Database,
    options: StreamOptions,
}

impl<'a> Stream<'a> {
    const QUERY_FIRST_EXISTING_LIMIT: usize = 4;

    pub fn new(db: &'a mut Database, options: StreamOptions) -> Self {
        Stream { db, options }
    }

    pub fn path_matches(
        &mut self,
        keywords: &[String],
        exclude_path: Option<&str>,
        now: Epoch,
        allow_typos: bool,
    ) -> Vec<TypoMatch<'_>> {
        let Some(query) = typo::TypoQuery::from_keywords(keywords)
            .map(|query| query.with_typo_fallback(allow_typos))
        else {
            return Vec::new();
        };

        let mut matches = Vec::new();
        for dir in self.db.dirs() {
            if Some(dir.path.as_ref()) == exclude_path {
                continue;
            }
            if !self.filter_by_base_dir(&dir.path) || !self.filter_by_exclude(&dir.path) {
                continue;
            }
            let Some(candidate) = typo::best_match_dir(&query, dir, now) else {
                continue;
            };
            if self.filter_by_exists(&dir.path) {
                matches.push(candidate);
            }
        }

        typo::sort_matches(&mut matches);
        matches
    }

    pub fn path_fallback_matches(
        &mut self,
        keywords: &[String],
        exclude_path: Option<&str>,
        now: Epoch,
        allow_typos: bool,
    ) -> Vec<TypoMatch<'_>> {
        let Some(query) = typo::TypoQuery::from_keywords(keywords) else {
            return Vec::new();
        };

        let mut exact = Vec::new();
        for dir in self.db.dirs() {
            if Some(dir.path.as_ref()) == exclude_path
                || !self.filter_by_base_dir(&dir.path)
                || !self.filter_by_exclude(&dir.path)
            {
                continue;
            }
            if let Some(candidate) = typo::best_exact_match_dir(&query, dir, now)
                && self.filter_by_exists(&dir.path)
            {
                exact.push(candidate);
            }
        }
        let exact_basename = exact.iter().any(TypoMatch::exact_whole_basename_component);
        if exact_basename || !allow_typos {
            typo::sort_matches(&mut exact);
            return exact;
        }

        let mut typos = Vec::new();
        for dir in self.db.dirs() {
            if Some(dir.path.as_ref()) == exclude_path
                || !self.filter_by_base_dir(&dir.path)
                || !self.filter_by_exclude(&dir.path)
            {
                continue;
            }
            if let Some(candidate) = typo::best_typo_match_dir(&query, dir, now)
                && self.filter_by_exists(&dir.path)
            {
                typos.push(candidate);
            }
        }
        append_unique(&mut exact, typos);
        typo::sort_matches(&mut exact);
        exact
    }

    pub fn path_best_matches(
        &mut self,
        keywords: &[String],
        exclude_path: Option<&str>,
        now: Epoch,
        allow_typos: bool,
    ) -> Vec<TypoMatch<'_>> {
        let Some(query) = typo::TypoQuery::from_keywords(keywords) else {
            return Vec::new();
        };
        let dirs = self.db.dirs();
        let mut best = Vec::new();
        for dir in dirs {
            if Some(dir.path.as_ref()) == exclude_path {
                continue;
            }
            if !self.filter_by_base_dir(&dir.path) || !self.filter_by_exclude(&dir.path) {
                continue;
            }
            if !query.may_match_exact_path(dir.path.as_ref()) {
                continue;
            }
            let prepared = query.prepare_path(dir.path.as_ref());
            let Some(candidate) = typo::best_exact_match_prepared_dir(&query, dir, &prepared, now)
            else {
                continue;
            };
            if self.options.exists {
                best.push(candidate);
            } else {
                insert_top_candidate(&mut best, candidate, Self::QUERY_FIRST_EXISTING_LIMIT);
            }
        }

        let mut merged = if self.options.exists {
            typo::sort_matches(&mut best);
            self.existing_best(best)
        } else {
            best
        };
        if merged.iter().any(TypoMatch::exact_whole_basename_component) || !allow_typos {
            return merged;
        }

        let mut typos = Vec::new();
        let mut scratch = fuzzy_rank::path::fuzzy::PathMatchScratch::default();
        for dir in dirs {
            if Some(dir.path.as_ref()) == exclude_path
                || !self.filter_by_base_dir(&dir.path)
                || !self.filter_by_exclude(&dir.path)
            {
                continue;
            }
            if !query.may_match_typo_path(dir.path.as_ref()) {
                continue;
            }
            let prepared = query.prepare_path(dir.path.as_ref());
            let Some(candidate) =
                typo::best_typo_match_prepared_dir(&query, dir, &prepared, now, &mut scratch)
            else {
                continue;
            };
            if self.options.exists {
                typos.push(candidate);
            } else {
                insert_top_candidate(&mut typos, candidate, Self::QUERY_FIRST_EXISTING_LIMIT);
            }
        }
        append_unique(&mut merged, typos);
        typo::sort_matches(&mut merged);
        if self.options.exists { self.existing_best(merged) } else { merged }
    }

    fn existing_best<'b>(&self, best: Vec<TypoMatch<'b>>) -> Vec<TypoMatch<'b>> {
        best.into_iter()
            .filter(|candidate| self.filter_by_exists(&candidate.dir.path))
            .take(Self::QUERY_FIRST_EXISTING_LIMIT)
            .collect()
    }

    fn filter_by_base_dir(&self, path: &str) -> bool {
        match &self.options.base_dir {
            Some(base_dir) => Path::new(path).starts_with(base_dir),
            None => true,
        }
    }

    fn filter_by_exclude(&self, path: &str) -> bool {
        !self.options.exclude.iter().any(|pattern| pattern.matches(path))
    }

    fn filter_by_exists(&self, path: &str) -> bool {
        if !self.options.exists {
            return true;
        }

        self.path_exists(path)
    }

    pub fn path_exists(&self, path: &str) -> bool {
        // The logic here is reversed - if we resolve symlinks when adding entries to
        // the database, we should not return symlinks when querying from
        // the database.
        let resolver =
            if self.options.resolve_symlinks { fs::symlink_metadata } else { fs::metadata };
        resolver(path).map(|metadata| metadata.is_dir()).unwrap_or_default()
    }
}

fn insert_top_candidate<'a>(best: &mut Vec<TypoMatch<'a>>, candidate: TypoMatch<'a>, limit: usize) {
    let idx = best.partition_point(|current| current.cmp(&candidate).is_lt());
    if idx >= limit {
        return;
    }
    best.insert(idx, candidate);
    if best.len() > limit {
        best.pop();
    }
}

fn append_unique<'a>(primary: &mut Vec<TypoMatch<'a>>, mut additions: Vec<TypoMatch<'a>>) {
    let existing =
        primary.iter().map(|candidate| candidate.dir.path.to_string()).collect::<HashSet<_>>();
    additions.retain(|candidate| !existing.contains(candidate.dir.path.as_ref()));
    primary.extend(additions);
}

pub struct StreamOptions {
    /// Directories that match any of these globs will be lazily removed.
    exclude: Vec<Pattern>,

    /// Directories will only be returned if they exist on the filesystem.
    exists: bool,

    /// Whether to resolve symlinks when checking if a directory exists.
    resolve_symlinks: bool,

    /// Only return directories within this parent directory
    /// Does not check if the path exists
    base_dir: Option<String>,
}

impl StreamOptions {
    pub fn new(_now: Epoch) -> Self {
        StreamOptions {
            exclude: Vec::new(),
            exists: false,
            resolve_symlinks: false,
            base_dir: None,
        }
    }

    pub fn with_exclude(mut self, exclude: Vec<Pattern>) -> Self {
        self.exclude = exclude;
        self
    }

    pub fn with_exists(mut self, exists: bool) -> Self {
        self.exists = exists;
        self
    }

    pub fn with_resolve_symlinks(mut self, resolve_symlinks: bool) -> Self {
        self.resolve_symlinks = resolve_symlinks;
        self
    }

    pub fn with_base_dir(mut self, base_dir: Option<String>) -> Self {
        self.base_dir = base_dir;
        self
    }
}
