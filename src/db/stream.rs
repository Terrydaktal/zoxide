use std::path::Path;

use glob::Pattern;

use crate::db::typo::{self, TypoMatch};
use crate::db::{Database, Dir, Epoch};

pub struct Stream<'a> {
    db: &'a mut Database,
    options: StreamOptions,
}

#[derive(Clone, Copy)]
pub enum PathQueryMode {
    All,
    Fallback,
    First,
}

impl<'a> Stream<'a> {
    pub fn new(db: &'a mut Database, options: StreamOptions) -> Self {
        Self { db, options }
    }

    pub fn browse_matches(&self, exclude_paths: &[String], now: Epoch) -> Vec<&Dir<'_>> {
        let mut dirs: Vec<_> =
            self.db.dirs().iter().filter(|dir| self.accepts(dir, exclude_paths)).collect();
        dirs.sort_unstable_by(|left, right| {
            right.score(now).total_cmp(&left.score(now)).then_with(|| left.path.cmp(&right.path))
        });
        dirs
    }

    pub fn browse_first(&self, exclude_paths: &[String], now: Epoch) -> Option<&Dir<'_>> {
        self.db.dirs().iter().filter(|dir| self.accepts(dir, exclude_paths)).min_by(
            |left, right| {
                right
                    .score(now)
                    .total_cmp(&left.score(now))
                    .then_with(|| left.path.cmp(&right.path))
            },
        )
    }

    pub fn has_match_in_paths(
        &self,
        keywords: &[String],
        paths: &[String],
        now: Epoch,
        allow_typos: bool,
    ) -> bool {
        let Some(query) = typo::TypoQuery::from_keywords(keywords) else { return false };
        let mut scratch = fuzzy_rank::path::fuzzy::PathMatchScratch::default();
        self.db
            .dirs()
            .iter()
            .filter(|dir| {
                paths.iter().any(|path| path == dir.path.as_ref()) && self.accepts(dir, &[])
            })
            .any(|dir| {
                let prepared = query.prepare_path(&dir.path);
                typo::best_exact_match_prepared_dir(&query, dir, &prepared, now).is_some()
                    || allow_typos
                        && typo::best_typo_match_prepared_dir(
                            &query,
                            dir,
                            &prepared,
                            now,
                            &mut scratch,
                        )
                        .is_some()
            })
    }

    pub fn path_matches(
        &mut self,
        keywords: &[String],
        exclude_paths: &[String],
        now: Epoch,
        allow_typos: bool,
    ) -> Vec<TypoMatch<'_>> {
        let mut matches = Vec::new();
        self.for_each_path_match(
            keywords,
            exclude_paths,
            now,
            allow_typos,
            PathQueryMode::All,
            |candidate| matches.push(candidate),
        );
        matches
    }

    pub fn path_fallback_matches(
        &mut self,
        keywords: &[String],
        exclude_paths: &[String],
        now: Epoch,
        allow_typos: bool,
    ) -> Vec<TypoMatch<'_>> {
        let mut matches = Vec::new();
        self.for_each_path_match(
            keywords,
            exclude_paths,
            now,
            allow_typos,
            PathQueryMode::Fallback,
            |candidate| matches.push(candidate),
        );
        matches
    }

    /// Matching never probes candidate paths. The caller owns final ranking,
    /// so first-result selection can retain only its best candidates without a
    /// preliminary shortlist that would hide a preferred destination.
    pub fn for_each_path_match<'b>(
        &'b mut self,
        keywords: &[String],
        exclude_paths: &[String],
        now: Epoch,
        allow_typos: bool,
        mode: PathQueryMode,
        mut visit: impl FnMut(TypoMatch<'b>),
    ) {
        let Some(query) = typo::TypoQuery::from_keywords(keywords) else { return };
        let mut pending = Vec::new();
        let mut has_exact = false;
        let mut has_exact_basename = false;
        for dir in self.db.dirs() {
            if !self.accepts(dir, exclude_paths) {
                continue;
            }
            let prepared = query.prepare_path(dir.path.as_ref());
            let exact = query
                .may_match_exact_prepared(&prepared)
                .then(|| typo::best_exact_match_prepared_dir(&query, dir, &prepared, now))
                .flatten();
            if let Some(candidate) = exact {
                has_exact = true;
                has_exact_basename |= candidate.exact_whole_basename_component();
                if matches!(mode, PathQueryMode::First)
                    || matches!(mode, PathQueryMode::Fallback) && has_exact_basename
                {
                    pending.clear();
                }
                visit(candidate);
            } else if allow_typos
                && match mode {
                    PathQueryMode::All => true,
                    PathQueryMode::Fallback => !has_exact_basename,
                    PathQueryMode::First => !has_exact,
                }
            {
                pending.push((dir, prepared));
            }
        }

        if !allow_typos
            || match mode {
                PathQueryMode::All => false,
                PathQueryMode::Fallback => has_exact_basename,
                PathQueryMode::First => has_exact,
            }
        {
            return;
        }
        let mut scratch = fuzzy_rank::path::fuzzy::PathMatchScratch::default();
        for (dir, prepared) in pending {
            if let Some(candidate) =
                typo::best_typo_match_prepared_dir(&query, dir, &prepared, now, &mut scratch)
            {
                visit(candidate);
            }
        }
    }

    fn accepts(&self, dir: &Dir<'_>, exclude_paths: &[String]) -> bool {
        !exclude_paths.iter().any(|path| path == dir.path.as_ref())
            && self.filter_by_base_dir(&dir.path)
            && self.filter_by_exclude(&dir.path)
    }

    fn filter_by_base_dir(&self, path: &str) -> bool {
        self.options.base_dir.as_ref().is_none_or(|base_dir| Path::new(path).starts_with(base_dir))
    }

    fn filter_by_exclude(&self, path: &str) -> bool {
        !self.options.exclude.iter().any(|pattern| pattern.matches(path))
    }
}

pub struct StreamOptions {
    exclude: Vec<Pattern>,
    base_dir: Option<String>,
}

impl StreamOptions {
    pub fn new(_now: Epoch) -> Self {
        Self { exclude: Vec::new(), base_dir: None }
    }

    pub fn with_exclude(mut self, exclude: Vec<Pattern>) -> Self {
        self.exclude = exclude;
        self
    }

    pub fn with_base_dir(mut self, base_dir: Option<String>) -> Self {
        self.base_dir = base_dir;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browse_first_agrees_with_full_sort_and_filters() {
        let root = tempfile::tempdir().unwrap();
        let mut db = Database::open_dir(root.path()).unwrap();
        for (path, rank) in
            [("/base/z", 10.0), ("/base/a", 10.0), ("/other/top", 1000.0), ("/base/blocked", 99.0)]
        {
            db.add_unchecked(path, rank, 1);
        }
        for exclusions in
            [vec![], vec!["/base/a".to_owned()], vec!["/base/a".to_owned(), "/base/z".to_owned()]]
        {
            let stream = Stream::new(
                &mut db,
                StreamOptions::new(1)
                    .with_base_dir(Some("/base".to_owned()))
                    .with_exclude(vec![Pattern::new("*/blocked").unwrap()]),
            );
            let expected =
                stream.browse_matches(&exclusions, 1).first().map(|dir| dir.path.as_ref());
            assert_eq!(stream.browse_first(&exclusions, 1).map(|dir| dir.path.as_ref()), expected);
        }
    }

    #[test]
    fn first_and_fallback_keep_the_same_literal_candidates_as_all() {
        let root = tempfile::tempdir().unwrap();
        let mut db = Database::open_dir(root.path()).unwrap();
        for path in [
            "/home/noise",
            "/home/applicationlauncher",
            "/home/applications",
            "/home/gemini-cli/packages",
            "/home/\u{e9}l\u{e9}phant",
            "/home/app launch",
            "/home/ApplicationLauncher/target",
        ] {
            db.add_unchecked(path, 1.0, 1);
        }
        for query in ["app", "app launch", "geminipackages", "\u{c9}l", "fuxxy"] {
            let words = query.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
            let mut stream = Stream::new(&mut db, StreamOptions::new(1));
            let all = stream.path_matches(&words, &[], 1, true);
            let has_exact = all.iter().any(|candidate| candidate.exact);
            let has_basename =
                all.iter().any(|candidate| candidate.exact_whole_basename_component());
            let expected_first = all
                .iter()
                .filter(|candidate| !has_exact || candidate.exact)
                .map(|candidate| candidate.dir.path.to_string())
                .collect::<Vec<_>>();
            let expected_fallback = all
                .iter()
                .filter(|candidate| !has_basename || candidate.exact)
                .map(|candidate| candidate.dir.path.to_string())
                .collect::<Vec<_>>();
            drop(all);
            let mut first = Vec::new();
            stream.for_each_path_match(&words, &[], 1, true, PathQueryMode::First, |candidate| {
                first.push(candidate.dir.path.to_string())
            });
            assert_eq!(first, expected_first, "{query}");
            let fallback = stream
                .path_fallback_matches(&words, &[], 1, true)
                .iter()
                .map(|candidate| candidate.dir.path.to_string())
                .collect::<Vec<_>>();
            assert_eq!(fallback, expected_fallback, "{query}");
        }
    }
}
