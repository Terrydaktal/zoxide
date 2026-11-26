use std::{env, fs, io, path::PathBuf, process::Command};

pub fn generate() -> io::Result<()> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest path"));
    for path in
        ["build.rs", "Cargo.toml", "Cargo.lock", "src", "FORK-VERSION", "FORK-BASE", "scripts"]
    {
        println!("cargo:rerun-if-changed={}", root.join(path).display());
    }
    println!("cargo:rerun-if-env-changed=BUILD_COUNTER_FILE");
    println!("cargo:rerun-if-env-changed=FORK_BUILD_STAMP");
    if root.join(".git").exists() {
        for reference in ["HEAD", "index", "packed-refs", "refs"] {
            let path = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["rev-parse", "--git-path", reference])
                .output()?;
            if !path.status.success() {
                return Err(io::Error::other("Cannot locate Git version dependencies"));
            }
            let path = root.join(String::from_utf8_lossy(&path.stdout).trim());
            if path.exists() {
                println!("cargo:rerun-if-changed={}", path.display());
            }
        }
    } else {
        for path in ["SOURCE-VERSION", "SOURCE-COMMIT"] {
            println!("cargo:rerun-if-changed={}", root.join(path).display());
        }
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output path"));
    let version = if let Some(stamp) = env::var_os("FORK_BUILD_STAMP") {
        let stamp = PathBuf::from(stamp);
        let commit = Command::new("bash")
            .arg(root.join("scripts/source-version.sh"))
            .arg("--commit")
            .output()?;
        if !commit.status.success() || fs::read(stamp.join("SOURCE-COMMIT"))? != commit.stdout {
            return Err(io::Error::other("Reserved build stamp does not match this source commit"));
        }
        let source = Command::new("bash").arg(root.join("scripts/source-version.sh")).output()?;
        let source = String::from_utf8(source.stdout).map_err(io::Error::other)?;
        let number = fs::read_to_string(stamp.join("BUILD-ID"))?;
        let number = number.trim().parse::<u64>().map_err(io::Error::other)?;
        let expected = format!("{}-{number}\n", source.trim().split("+g").next().unwrap());
        if fs::read_to_string(stamp.join("BUILD-VERSION"))? != expected {
            return Err(io::Error::other(
                "Reserved build stamp does not match the release version",
            ));
        }
        for name in ["SOURCE-VERSION", "SOURCE-COMMIT", "BUILD-ID", "BUILD-VERSION"] {
            fs::copy(stamp.join(name), output.join(name))?;
        }
        fs::read_to_string(output.join("BUILD-VERSION"))?
    } else {
        let result = Command::new("bash")
            .arg(root.join("scripts/build-version.sh"))
            .arg(&output)
            .output()?;
        if !result.status.success() {
            return Err(io::Error::other(format!(
                "Fork version generation failed: {}",
                String::from_utf8_lossy(&result.stderr)
            )));
        }
        String::from_utf8(result.stdout).map_err(io::Error::other)?
    };
    // Cargo's manifest stays upstream-compatible; only compiled display strings change.
    println!("cargo:rustc-env=CARGO_PKG_VERSION={}", version.trim());
    Ok(())
}
