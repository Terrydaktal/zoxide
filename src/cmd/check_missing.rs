use std::io::ErrorKind;

use anyhow::{Result, bail};

use crate::cmd::{CheckMissing, Run};
use crate::error::SilentExit;

impl Run for CheckMissing {
    fn run(&self) -> Result<()> {
        // This is called only after cd failed on this explicitly selected path.
        // Do not remove it from the database: a removable mount may be offline.
        let missing = match std::fs::metadata(&self.path) {
            Ok(metadata) => !metadata.is_dir(),
            Err(error) => matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
        };
        if missing { Ok(()) } else { bail!(SilentExit { code: 1 }) }
    }
}
