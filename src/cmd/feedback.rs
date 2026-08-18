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
        let mut stream = Stream::new(&mut db, StreamOptions::new(now).with_exists(true));
        let candidates = stream.path_matches(&self.keywords, None, now, true);
        if let Some(preferred) = candidates.iter().find(|candidate| candidate.dir.path == self.path)
        {
            let preferred_features = preferred.rank_features();
            let other_features = candidates
                .iter()
                .filter(|candidate| candidate.dir.path != self.path)
                .map(|candidate| candidate.rank_features())
                .collect::<Vec<_>>();
            preferences.learn_preference(&preferred_features, other_features);
        }
        preferences.record(&self.keywords.join(" "), &self.path, now);
        preferences.save()
    }
}
