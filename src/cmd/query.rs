use std::io::{self, Write};

use anyhow::{Context, Result, bail};

use crate::cmd::{Query, Run};
use crate::config;
use crate::db::{Database, Epoch, PathQueryMode, Stream, StreamOptions};
use crate::error::BrokenPipeHandler;
use crate::preferences::PreferenceStore;
use crate::ranking::{PathRanker, RankedPath};
use crate::util::{self, Fzf, FzfChild};

impl Run for Query {
    fn run(&self) -> Result<()> {
        let mut db = crate::db::Database::open()?;
        let mut preferences = PreferenceStore::open()?;
        let selected = self.query(&mut db, &preferences)?;
        if self.interactive
            && let Some(path) = selected
        {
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

        if self.keywords.is_empty() {
            self.query_browse(&stream, now)
        } else if self.interactive {
            self.query_interactive(&mut stream, now, typo_fallback, preferences)
        } else if self.list {
            self.query_list(&mut stream, now, typo_fallback, preferences)
        } else {
            self.query_first(&mut stream, now, typo_fallback, preferences)
        }
    }

    fn query_browse(&self, stream: &Stream, now: Epoch) -> Result<Option<String>> {
        if !self.interactive && !self.list {
            let candidate = stream.browse_first(&self.exclude, now).context("no match found")?;
            let display =
                if self.score { candidate.display().with_score(now) } else { candidate.display() };
            writeln!(io::stdout().lock(), "{display}").pipe_exit("stdout")?;
            return Ok(Some(candidate.path.to_string()));
        }
        let candidates = stream.browse_matches(&self.exclude, now);
        if self.interactive {
            let mut fzf = Self::get_fzf()?;
            for candidate in candidates {
                if let Some(selection) = fzf.write_dir(candidate, now)? {
                    return self.write_selection(selection);
                }
            }
            return self.write_selection(fzf.wait()?);
        }
        if candidates.is_empty() && !self.list {
            bail!("no match found");
        }
        let handle = &mut io::stdout().lock();
        for candidate in candidates {
            let display =
                if self.score { candidate.display().with_score(now) } else { candidate.display() };
            writeln!(handle, "{display}").pipe_exit("stdout")?;
            if !self.list {
                return Ok(Some(candidate.path.to_string()));
            }
        }
        Ok(None)
    }

    fn query_interactive(
        &self,
        stream: &mut Stream,
        now: Epoch,
        typo_fallback: bool,
        preferences: &PreferenceStore,
    ) -> Result<Option<String>> {
        let mut fzf = Self::get_fzf()?;
        let candidates = stream.path_matches(&self.keywords, &self.exclude, now, typo_fallback);
        let ranker = PathRanker::new(preferences, &self.keywords, now);
        let mut selection = None;
        for ranked in ranker.sort(candidates) {
            if let Some(selected) = fzf.write_typo(&ranked.candidate, now)? {
                selection = Some(selected);
                break;
            }
        }
        let selection = match selection {
            Some(selection) => selection,
            None => fzf.wait()?,
        };
        self.write_selection(selection)
    }

    fn write_selection(&self, selection: String) -> Result<Option<String>> {
        let selected_row = selection.lines().next().context("could not read selection from fzf")?;
        let (_, selected_path) =
            selected_row.split_once('\t').context("could not read selection from fzf")?;
        let selected_path = selected_path.to_owned();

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
        let candidates =
            stream.path_fallback_matches(&self.keywords, &self.exclude, now, typo_fallback);
        let ranker = PathRanker::new(preferences, &self.keywords, now);
        for ranked in ranker.sort(candidates) {
            let candidate = ranked.candidate;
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
        let ranker = PathRanker::new(preferences, &self.keywords, now);
        let mut matches = Vec::new();
        stream.for_each_path_match(
            &self.keywords,
            &self.exclude,
            now,
            typo_fallback,
            PathQueryMode::First,
            |candidate| ranker.retain_best(&mut matches, candidate, 5),
        );
        match matches.as_slice() {
            [] => {}
            [candidate, ..]
                if !candidate.candidate.exact
                    && matches.get(1).is_some_and(|next| ranker.is_ambiguous(candidate, next)) =>
            {
                bail!("{}", format_ambiguous_matches(&matches));
            }
            [candidate, ..] => {
                let candidate = &candidate.candidate;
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

        let excluded_only = !self.exclude.is_empty()
            && stream.has_match_in_paths(&self.keywords, &self.exclude, now, typo_fallback);
        if excluded_only && self.exclude.len() == 1 {
            bail!("you are already in the only match")
        } else if excluded_only {
            bail!("no match outside excluded directories")
        } else {
            bail!("no match found")
        }
    }

    fn get_stream<'a>(&self, db: &'a mut Database, now: Epoch) -> Result<Stream<'a>> {
        let options = StreamOptions::new(now)
            .with_exclude(config::exclude_dirs()?)
            .with_base_dir(self.base_dir.clone());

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

fn format_ambiguous_matches(matches: &[RankedPath<'_>]) -> String {
    let mut message = String::from("ambiguous typo match");
    for ranked in matches.iter().take(5) {
        let candidate = &ranked.candidate;
        message.push_str(&format!(
            "\n  c={} i={:?} s={:?} p={:?} ratio={:.3} {}",
            candidate.core_typo_cost,
            candidate.insertions(),
            candidate.segment(),
            candidate.position,
            candidate.ratio,
            candidate.dir.path
        ));
    }
    message
}
