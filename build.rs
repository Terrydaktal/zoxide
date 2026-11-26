#[path = "scripts/cargo-version.rs"]
mod fork_version;

#[path = "src/cmd/cmd.rs"]
mod cmd;

use std::{env, fs, io, path::Path};

use clap::CommandFactory as _;
use clap_complete::{
    Generator,
    shells::{Bash, Elvish, Fish, PowerShell, Zsh},
};
use clap_complete_fig::Fig;
use clap_complete_nushell::Nushell;
use cmd::Cmd;

fn main() -> io::Result<()> {
    fork_version::generate()?;
    // Since we are generating completions in the package directory, we need to
    // set this so that Cargo doesn't rebuild every time.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/cmd/cmd.rs");
    generate_completions()
}

fn generate_completions() -> io::Result<()> {
    const BIN_NAME: &str = env!("CARGO_PKG_NAME");
    let cmd = &mut Cmd::command();

    generate_if_changed(Bash, cmd, BIN_NAME)?;
    generate_if_changed(Elvish, cmd, BIN_NAME)?;
    generate_if_changed(Fig, cmd, BIN_NAME)?;
    generate_if_changed(Fish, cmd, BIN_NAME)?;
    generate_if_changed(Nushell, cmd, BIN_NAME)?;
    generate_if_changed(PowerShell, cmd, BIN_NAME)?;
    generate_if_changed(Zsh, cmd, BIN_NAME)?;

    Ok(())
}

fn generate_if_changed(
    generator: impl Generator,
    cmd: &mut clap::Command,
    name: &str,
) -> io::Result<()> {
    let path = Path::new("contrib/completions").join(generator.file_name(name));
    let mut contents = Vec::new();
    clap_complete::generate(generator, cmd, name, &mut contents);
    if fs::read(&path).is_ok_and(|existing| existing == contents) {
        return Ok(());
    }
    fs::write(path, contents)
}
