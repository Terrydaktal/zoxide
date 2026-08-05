use std::io::{self, Write};

use anyhow::{Context, Result, bail};

use crate::cmd::{Query, Run};
use crate::config;
use crate::db::{Database, Epoch, Stream, StreamOptions, TypoMatch};
use crate::error::BrokenPipeHandler;
use crate::util::{self, Fzf, FzfChild};

impl Run for Query {
    fn run(&self) -> Result<()> {
        let mut db = crate::db::Database::open()?;
        self.query(&mut db).and(db.save())
    }
}

impl Query {
    fn query(&self, db: &mut Database) -> Result<()> {
        let now = util::current_time()?;
        let mut stream = self.get_stream(db, now)?;
        let typo_fallback = self.typo_fallback || config::typo_fallback();

        if self.interactive {
            self.query_interactive(&mut stream, now, typo_fallback)
        } else if self.list {
            self.query_list(&mut stream, now, typo_fallback)
        } else {
            self.query_first(&mut stream, now, typo_fallback)
        }
    }

    fn query_interactive(
        &self,
        stream: &mut Stream,
        now: Epoch,
        typo_fallback: bool,
    ) -> Result<()> {
        let mut fzf = Self::get_fzf()?;
        let mut selection = None;
        for candidate in
            stream.path_matches(&self.keywords, self.exclude.as_deref(), now, typo_fallback)
        {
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
        if !self.all && !stream.path_exists(selected_path) {
            bail!("selected directory no longer exists: {selected_path}");
        }

        if self.score {
            print!("{selection}");
        } else {
            print!("{selected_path}");
        }
        Ok(())
    }

    fn query_list(&self, stream: &mut Stream, now: Epoch, typo_fallback: bool) -> Result<()> {
        let handle = &mut io::stdout().lock();
        for candidate in stream.path_fallback_matches(
            &self.keywords,
            self.exclude.as_deref(),
            now,
            typo_fallback,
        ) {
            let dir = if self.score {
                candidate.dir.display().with_score(now)
            } else {
                candidate.dir.display()
            };
            writeln!(handle, "{dir}").pipe_exit("stdout")?;
        }
        Ok(())
    }

    fn query_first(&self, stream: &mut Stream, now: Epoch, typo_fallback: bool) -> Result<()> {
        let handle = &mut io::stdout();
        let matches =
            stream.path_best_matches(&self.keywords, self.exclude.as_deref(), now, typo_fallback);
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
                return writeln!(handle, "{dir}").pipe_exit("stdout");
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
