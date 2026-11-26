use anyhow::Result;

use crate::cmd::{Feedback, Run};
use crate::db::{Database, Stream, StreamOptions};
use crate::preferences::PreferenceStore;
use crate::util;

impl Run for Feedback {
    fn run(&self) -> Result<()> {
        let mut preferences = PreferenceStore::open()?;
        let now = util::current_time()?;
        let mut db = Database::open()?;
        // Feedback only needs database candidates. Probing every stored path
        // would wake external mounts just to build the training set.
        let mut stream = Stream::new(&mut db, StreamOptions::new(now));
        let candidates = stream.path_matches(&self.keywords, &[], now, true);
        let matched = if let Some(preferred) =
            candidates.iter().find(|candidate| candidate.dir.path == self.path)
        {
            let preferred_features = preferred.rank_features();
            let other_features = candidates
                .iter()
                .filter(|candidate| candidate.dir.path != self.path)
                .filter(|candidate| preferred.cmp_model_guard(candidate).is_eq())
                .map(|candidate| candidate.rank_features())
                .collect::<Vec<_>>();
            preferences.learn_preference(&preferred_features, &other_features);
            true
        } else {
            false
        };
        preferences.record(&self.keywords.join(" "), &self.path, now);
        preferences.save()?;
        if !matched {
            eprintln!(
                "zoxide: feedback path was not a matched candidate; recorded preference only"
            );
        }
        Ok(())
    }
}
