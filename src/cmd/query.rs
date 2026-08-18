use std::io::{self, Write};

use anyhow::{Context, Result, bail};

use crate::cmd::{Query, Run};
use crate::config;
use crate::db::{Database, Epoch, Stream, StreamOptions, TypoMatch};
use crate::error::BrokenPipeHandler;
use crate::preferences::PreferenceStore;
use crate::util::{self, Fzf, FzfChild};

impl Run for Query {
    fn run(&self) -> Result<()> {
        let mut db = crate::db::Database::open()?;
        let mut preferences = PreferenceStore::open()?;
        let selected = self.query(&mut db, &preferences)?;
        if let Some(path) = selected {
            preferences.record(&self.keywords.join(" "), &path, util::current_time()?);
        }
        db.save()?;
        preferences.save()
    }
}

impl Query {
    fn query(&self, db: &mut Database, preferences: &PreferenceStore) -> Result<Option<String>> {
        let now = util::current_time()?;
        let mut stream = self.get_stream(db, now)?;
        let typo_fallback = self.typo_fallback || config::typo_fallback();

        if self.interactive {
            self.query_interactive(&mut stream, now, typo_fallback, preferences)
        } else if self.list {
            self.query_list(&mut stream, now, typo_fallback, preferences)
        } else {
            self.query_first(&mut stream, now, typo_fallback, preferences)
        }
    }

    fn query_interactive(
        &self,
        stream: &mut Stream,
        now: Epoch,
        typo_fallback: bool,
        preferences: &PreferenceStore,
    ) -> Result<Option<String>> {
        let mut fzf = Self::get_fzf()?;
        let mut candidates =
            stream.path_matches(&self.keywords, self.exclude.as_deref(), now, typo_fallback);
        reorder_candidates(preferences, &self.keywords, &mut candidates);
        let mut selection = None;
        for candidate in candidates {
            if let Some(selected) = fzf.write_typo(&candidate, now)? {
                selection = Some(selected);
                break;
            }
        }
        let selection = match selection {
            Some(selection) => selection,
            None => fzf.wait()?,
        };

        let selected_row = selection.lines().next().context("could not read selection from fzf")?;
        let (_, selected_path) =
            selected_row.split_once('\t').context("could not read selection from fzf")?;
        let selected_path = selected_path.to_owned();
        if !self.all && !stream.path_exists(&selected_path) {
            bail!("selected directory no longer exists: {selected_path}");
        }

        if self.score {
            print!("{selection}");
        } else {
            print!("{selected_path}");
        }
        Ok(Some(selected_path))
    }

    fn query_list(
        &self,
        stream: &mut Stream,
        now: Epoch,
        typo_fallback: bool,
        preferences: &PreferenceStore,
    ) -> Result<Option<String>> {
        let handle = &mut io::stdout().lock();
        let mut candidates = stream.path_fallback_matches(
            &self.keywords,
            self.exclude.as_deref(),
            now,
            typo_fallback,
        );
        reorder_candidates(preferences, &self.keywords, &mut candidates);
        for candidate in candidates {
            let dir = if self.score {
                candidate.dir.display().with_score(now)
            } else {
                candidate.dir.display()
            };
            writeln!(handle, "{dir}").pipe_exit("stdout")?;
        }
        Ok(None)
    }

    fn query_first(
        &self,
        stream: &mut Stream,
        now: Epoch,
        typo_fallback: bool,
        preferences: &PreferenceStore,
    ) -> Result<Option<String>> {
        let handle = &mut io::stdout();
        let mut matches =
            stream.path_best_matches(&self.keywords, self.exclude.as_deref(), now, typo_fallback);
        reorder_candidates(preferences, &self.keywords, &mut matches);
        match matches.as_slice() {
            [] => {}
            [candidate, ..]
                if !candidate.exact
                    && matches.get(1).is_some_and(|next| is_ambiguous(candidate, next)) =>
            {
                bail!("{}", format_ambiguous_matches(&matches));
            }
            [candidate, ..] => {
                let dir = if self.score {
                    candidate.dir.display().with_score(now)
                } else {
                    candidate.dir.display()
                };
                writeln!(handle, "{dir}").pipe_exit("stdout")?;
                return Ok(Some(candidate.dir.path.to_string()));
            }
        }
        drop(matches);

        let excluded_only = self.exclude.is_some()
            && !stream.path_best_matches(&self.keywords, None, now, typo_fallback).is_empty();
        if excluded_only {
            bail!("you are already in the only match")
        } else {
            bail!("no match found")
        }
    }

    fn get_stream<'a>(&self, db: &'a mut Database, now: Epoch) -> Result<Stream<'a>> {
        let mut options = StreamOptions::new(now)
            .with_exclude(config::exclude_dirs()?)
            .with_base_dir(self.base_dir.clone());
        if !self.all {
            let resolve_symlinks = config::resolve_symlinks();
            options = options.with_resolve_symlinks(resolve_symlinks);
            // Interactive mode streams database-ranked rows to fzf without probing every
            // candidate on disk. This keeps a cold data drive from delaying the picker.
            if !self.interactive {
                options = options.with_exists(true);
            }
        }

        let stream = Stream::new(db, options);
        Ok(stream)
    }

    fn get_fzf() -> Result<FzfChild> {
        let mut fzf = Fzf::new()?;
        if let Some(fzf_opts) = config::fzf_opts() {
            fzf.env("FZF_DEFAULT_OPTS", fzf_opts)
        } else {
            fzf.args([
                // Search mode
                "--exact",
                // Search result
                "--no-sort",
                // Interface
                "--bind=ctrl-z:ignore,btab:up,tab:down",
                "--cycle",
                "--keep-right",
                "--no-mouse",
                // Layout
                "--border=sharp", // rounded edges don't display correctly on some terminals
                "--height=45%",
                "--info=inline",
                "--layout=reverse",
                // Display
                "--tabstop=1",
                // Scripting
                "--exit-0",
            ])
            .enable_preview()
        }
        .spawn()
    }
}

fn reorder_candidates(
    preferences: &PreferenceStore,
    keywords: &[String],
    candidates: &mut [TypoMatch<'_>],
) {
    let query = crate::preferences::normalize_query(&keywords.join(" "));
    let model = preferences.model();
    candidates
        .sort_unstable_by(|left, right| compare_base_candidates(preferences, &query, left, right));

    if model.is_active() {
        const RERANK_LIMIT: usize = 256;
        let limit = candidates.len().min(RERANK_LIMIT);
        candidates[..limit].sort_unstable_by(|left, right| {
            model
                .score(&right.rank_features())
                .total_cmp(&model.score(&left.rank_features()))
                .then_with(|| compare_base_candidates(preferences, &query, left, right))
        });
    }
}

fn compare_base_candidates(
    preferences: &PreferenceStore,
    query: &str,
    left: &TypoMatch<'_>,
    right: &TypoMatch<'_>,
) -> std::cmp::Ordering {
    right
        .exact_whole_basename_component()
        .cmp(&left.exact_whole_basename_component())
        .then_with(|| {
            let left_preference = preferences.preference_normalized(query, left.dir.path.as_ref());
            let right_preference =
                preferences.preference_normalized(query, right.dir.path.as_ref());
            right_preference.cmp(&left_preference)
        })
        .then_with(|| left.cmp(right))
}

fn is_ambiguous(first: &TypoMatch<'_>, second: &TypoMatch<'_>) -> bool {
    crate::db::typo::is_ambiguous(first, second)
}

fn format_ambiguous_matches(matches: &[TypoMatch<'_>]) -> String {
    let mut message = String::from("ambiguous typo match");
    for candidate in matches.iter().take(5) {
        message.push_str(&format!(
            "\n  c={} i={:?} s={:?} p={:?} ratio={:.3} {}",
            candidate.core_typo_cost,
            candidate.insertions,
            candidate.segment,
            candidate.position,
            candidate.ratio,
            candidate.dir.path
        ));
    }
    message
}
