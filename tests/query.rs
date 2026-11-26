use std::fs;

use assert_cmd::Command;
use predicates::str::contains;

#[derive(Clone, Copy)]
struct PathRegressionCase {
    query: &'static str,
    expected: &'static str,
}

const PATH_REGRESSION_CANDIDATES: &[(&str, usize)] = &[
    ("home/lewis/Dev", 64),
    ("home/lewis/Dev/markdownviewer", 8),
    ("home/lewis/Dev/tree", 32),
    ("home/lewis/tasks/tplinkwirelesstransmitter", 16),
    ("home/lewis/repos/nvtop", 12),
    ("home/lewis/.gemini/antigravity-cli/conversations", 20),
    ("home/lewis/.gemini/antigravity-cli/log", 2),
    ("home/lewis/.gemini/antigravity-cli/brain/session/scratch", 2),
    ("home/lewis/Dev/aimodeinteract", 24),
    ("home/lewis/Dev/daterepair", 2),
    ("home/lewis/tasks/agentdvr", 2),
    ("home/lewis/tasks/antigravitylogin", 2),
    ("home/lewis/Dev/wordelites", 32),
    ("home/lewis/Dev/wordelites/wordelites-server", 2),
    ("home/lewis/Dev/wordelites/wordelites-android/app/src/main/assets", 40),
    ("home/lewis/Dev/applicationlauncher", 40),
    ("home/lewis/.local/share/applications", 8),
    ("home/lewis/Dev/applicationlauncher/target/release", 20),
    ("home/lewis/Dev/applicationlauncher/alacritty", 2),
    ("home/lewis/tasks/chromelaunch", 2),
    ("home/lewis/tasks/displayresolutionissue", 2),
    ("home/lewis/Dev/audioplayer", 10),
    ("home/lewis/tasks/audioplaybackissue", 20),
    ("home/lewis/Dev/fuzzy-rank", 10),
    ("home/lewis/tasks/fuzzysearchissue", 2),
    ("home/lewis/repos/zoxide", 10),
    ("home/lewis/tasks/windowsvirtualmachine", 24),
    ("home/lewis/tasks/qwen", 8),
    ("home/lewis/Dev/cctv", 8),
    ("home/lewis/tasks/cachyos", 20),
    ("home/lewis/repos/codex", 12),
    ("home/lewis/.codex/sessions", 24),
];

const PATH_REGRESSION_CASES: &[PathRegressionCase] = &[
    PathRegressionCase {
        query: "applicationlauncher",
        expected: "home/lewis/Dev/applicationlauncher",
    },
    PathRegressionCase { query: "application", expected: "home/lewis/Dev/applicationlauncher" },
    PathRegressionCase { query: "appliatoin", expected: "home/lewis/Dev/applicationlauncher" },
    PathRegressionCase { query: "app laucnh", expected: "home/lewis/Dev/applicationlauncher" },
    PathRegressionCase { query: "applaunch", expected: "home/lewis/Dev/applicationlauncher" },
    PathRegressionCase { query: "applunch", expected: "home/lewis/Dev/applicationlauncher" },
    PathRegressionCase { query: "ap laun", expected: "home/lewis/Dev/applicationlauncher" },
    PathRegressionCase { query: "dev applaunch", expected: "home/lewis/Dev/applicationlauncher" },
    PathRegressionCase { query: "app", expected: "home/lewis/Dev/applicationlauncher" },
    PathRegressionCase { query: "audioplayer", expected: "home/lewis/Dev/audioplayer" },
    PathRegressionCase { query: "audoplayer", expected: "home/lewis/Dev/audioplayer" },
    PathRegressionCase { query: "cctv", expected: "home/lewis/Dev/cctv" },
    PathRegressionCase { query: "cctx", expected: "home/lewis/Dev/cctv" },
    PathRegressionCase { query: "dwv", expected: "home/lewis/Dev" },
    PathRegressionCase { query: "tree", expected: "home/lewis/Dev/tree" },
    PathRegressionCase { query: "trre", expected: "home/lewis/Dev/tree" },
    PathRegressionCase { query: "nvtop", expected: "home/lewis/repos/nvtop" },
    PathRegressionCase { query: "nvtio", expected: "home/lewis/repos/nvtop" },
    PathRegressionCase { query: "dav", expected: "home/lewis/Dev" },
    PathRegressionCase { query: "wordelites", expected: "home/lewis/Dev/wordelites" },
    PathRegressionCase { query: "wordelitess", expected: "home/lewis/Dev/wordelites" },
    PathRegressionCase { query: "wordelitesss", expected: "home/lewis/Dev/wordelites" },
    PathRegressionCase { query: "fuxxy", expected: "home/lewis/Dev/fuzzy-rank" },
    PathRegressionCase { query: "zoxide", expected: "home/lewis/repos/zoxide" },
    PathRegressionCase { query: "zoxie", expected: "home/lewis/repos/zoxide" },
    PathRegressionCase { query: "qwen", expected: "home/lewis/tasks/qwen" },
    PathRegressionCase { query: "wqwen", expected: "home/lewis/tasks/qwen" },
    PathRegressionCase { query: "codex rep", expected: "home/lewis/repos/codex" },
];

const ADVERSARIAL_PATH_FEEDBACK: &[(&str, &str)] = &[
    ("app", "home/lewis/Dev/wordelites/wordelites-android/app/src/main/assets"),
    ("audoplayer", "home/lewis/tasks/audioplaybackissue"),
    ("cctv", "home/lewis/tasks/cachyos"),
    ("cctx", "home/lewis/tasks/cachyos"),
    ("dwv", "home/lewis/Dev/markdownviewer"),
    ("tree", "home/lewis/tasks/tplinkwirelesstransmitter"),
    ("trre", "home/lewis/tasks/tplinkwirelesstransmitter"),
    ("nvtio", "home/lewis/.gemini/antigravity-cli/conversations"),
    ("dav", "home/lewis/Dev/aimodeinteract"),
    ("wordelites", "home/lewis/Dev/wordelites/wordelites-server"),
    ("zoxie", "home/lewis/tasks/windowsvirtualmachine"),
    ("wqwen", "home/lewis/tasks/tplinkwirelesstransmitter"),
    ("codex rep", "home/lewis/.codex/sessions"),
];

fn bin() -> Command {
    Command::cargo_bin("zoxide").unwrap()
}

#[test]
fn literal_admission_keeps_compounds_with_alternative_early_prefixes() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let path = root.path().join("ab/aba/bcd");
    fs::create_dir_all(&path).unwrap();
    add_dir(&data_dir, &path);
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .env("_ZO_TYPO_FALLBACK", "0")
        .args(["query", "ababcd"])
        .assert()
        .success()
        .stdout(format!("{}\n", path.display()));
}

#[test]
fn excluded_only_diagnostics_keep_their_existing_messages() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let first = root.path().join("one/uniquefolder");
    let second = root.path().join("two/uniquefolder");
    fs::create_dir_all(&first).unwrap();
    add_dir(&data_dir, &first);
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--exclude"])
        .arg(&first)
        .arg("uniquefolder")
        .assert()
        .failure()
        .stderr(contains("you are already in the only match"));
    fs::create_dir_all(&second).unwrap();
    add_dir(&data_dir, &second);
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--exclude"])
        .arg(&first)
        .arg("--exclude")
        .arg(&second)
        .arg("uniquefolder")
        .assert()
        .failure()
        .stderr(contains("no match outside excluded directories"));
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .env("_ZO_TYPO_FALLBACK", "0")
        .args(["query", "--exclude"])
        .arg(&first)
        .arg("no-such-query-token")
        .assert()
        .failure()
        .stderr(contains("no match found"));
}

fn add_dir(data_dir: &std::path::Path, path: &std::path::Path) {
    bin()
        .env("_ZO_DATA_DIR", data_dir)
        .arg("add")
        .arg(path)
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

fn populate_path_regression_corpus(root: &std::path::Path, data_dir: &std::path::Path) {
    for (relative_path, visits) in PATH_REGRESSION_CANDIDATES {
        let path = root.join(relative_path);
        fs::create_dir_all(&path).unwrap();
        for _ in 0..*visits {
            add_dir(data_dir, &path);
        }
    }
}

fn assert_path_regression_corpus(root: &std::path::Path, data_dir: &std::path::Path) {
    for case in PATH_REGRESSION_CASES {
        let expected = root.join(case.expected);
        let mut command = bin();
        command
            .env("_ZO_DATA_DIR", data_dir)
            .arg("query")
            .args(case.query.split_whitespace())
            .assert()
            .success()
            .stdout(format!("{}\n", expected.display()));
    }
}

fn give_path_feedback(
    root: &std::path::Path,
    data_dir: &std::path::Path,
    query: &str,
    relative_path: &str,
) {
    let path = root.join(relative_path);
    bin()
        .env("_ZO_DATA_DIR", data_dir)
        .arg("feedback")
        .args(query.split_whitespace())
        .args(["--path", path.to_str().unwrap()])
        .assert()
        .success()
        .stdout("");
}

#[test]
fn query_typo_fallback_preserves_normal_match_and_can_be_disabled() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let target = root.path().join("home/lewis/xfce4-terminal");
    let launcher = root.path().join("home/lewis/applicationlauncher");
    let config = root.path().join("home/lewis/tasks/config");
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(&launcher).unwrap();
    fs::create_dir_all(&config).unwrap();
    add_dir(&data_dir, &target);
    add_dir(&data_dir, &launcher);
    add_dir(&data_dir, &config);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("xfce4-terminal")
        .assert()
        .success()
        .stdout(format!("{}\n", target.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("xfce4-terinal")
        .assert()
        .success()
        .stdout(format!("{}\n", target.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("xgce4-tremriianl")
        .assert()
        .success()
        .stdout(format!("{}\n", target.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("zgce4")
        .assert()
        .success()
        .stdout(format!("{}\n", target.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("xzfce-ter")
        .assert()
        .success()
        .stdout(format!("{}\n", target.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "zgce4", "terminal"])
        .assert()
        .success()
        .stdout(format!("{}\n", target.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("app")
        .arg("laucnh")
        .assert()
        .success()
        .stdout(format!("{}\n", launcher.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("applaunch")
        .assert()
        .success()
        .stdout(format!("{}\n", launcher.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("tasks")
        .arg("cinfig")
        .assert()
        .success()
        .stdout(format!("{}\n", config.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .env("_ZO_TYPO_FALLBACK", "0")
        .arg("query")
        .arg("xfce4-terinal")
        .assert()
        .failure()
        .stderr(contains("no match found"));
}

#[test]
fn interactive_query_shows_exact_and_typo_distances() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let exact = root.path().join("home/lewis/xfce4-terminal");
    let near = root.path().join("home/lewis/xfce4-terminao");
    fs::create_dir_all(&exact).unwrap();
    fs::create_dir_all(&near).unwrap();
    add_dir(&data_dir, &exact);
    add_dir(&data_dir, &near);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .env("_ZO_FZF_OPTS", "--filter=xfce4-term")
        .args(["query", "--interactive", "--score", "xfce4", "terminal"])
        .assert()
        .success()
        .stdout(contains("c=0  s=[2] p=[2, 0, 0] i=[0, 0]"))
        .stdout(contains(format!("\t{}", exact.display())))
        .stdout(contains("c=4  s=[2] p=[2, 0, 0] i=[0, 0]"))
        .stdout(contains(format!("\t{}", near.display())));
}

#[test]
fn query_typo_fallback_honors_exclude_and_base_dir() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let inside = root.path().join("workspace/inside/xfce4-terminal");
    let outside = root.path().join("workspace/outside/xfce4-terminal");
    fs::create_dir_all(&inside).unwrap();
    fs::create_dir_all(&outside).unwrap();
    add_dir(&data_dir, &inside);
    add_dir(&data_dir, &outside);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("--exclude")
        .arg(&inside)
        .arg("xfce4-terinal")
        .assert()
        .success()
        .stdout(format!("{}\n", outside.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("--base-dir")
        .arg(root.path().join("workspace/inside"))
        .arg("xfce4-terinal")
        .assert()
        .success()
        .stdout(format!("{}\n", inside.display()));
}

#[test]
fn typo_fallback_uses_alignment_segment_score_then_insertions() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let applications = root.path().join("home/lewis/.local/share/applications");
    let launcher = root.path().join("home/lewis/Dev/applicationlauncher");
    let release = root.path().join("home/lewis/Dev/applicationlauncher/target/release");
    fs::create_dir_all(&applications).unwrap();
    fs::create_dir_all(&launcher).unwrap();
    fs::create_dir_all(&release).unwrap();
    for _ in 0..3 {
        add_dir(&data_dir, &applications);
    }
    for _ in 0..12 {
        add_dir(&data_dir, &launcher);
    }
    for _ in 0..4 {
        add_dir(&data_dir, &release);
    }

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "appliatoin"])
        .assert()
        .success()
        .stdout(format!(
            "{}\n{}\n{}\n",
            launcher.display(),
            applications.display(),
            release.display()
        ));
}

#[test]
fn exact_whole_basename_beats_higher_score_ancestor_token_match() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let direct = root.path().join("home/lewis/Dev/wordelites");
    let descendant = direct.join("wordelites-server");
    fs::create_dir_all(&descendant).unwrap();
    add_dir(&data_dir, &direct);
    for _ in 0..20 {
        add_dir(&data_dir, &descendant);
    }

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "wordelites"])
        .assert()
        .success()
        .stdout(format!("{}\n{}\n", direct.display(), descendant.display()));
}

#[test]
fn explicit_feedback_personalizes_same_basename_without_overriding_exact_basename_policy() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let first = root.path().join("home/lewis/one/config");
    let second = root.path().join("home/lewis/two/config");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    add_dir(&data_dir, &first);
    add_dir(&data_dir, &second);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "config"])
        .assert()
        .success()
        .stdout(format!("{}\n", first.display()));

    for _ in 0..2 {
        bin()
            .env("_ZO_DATA_DIR", &data_dir)
            .args(["feedback", "config", "--path", second.to_str().unwrap()])
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "config"])
        .assert()
        .success()
        .stdout(format!("{}\n", second.display()));
}

#[test]
fn learned_model_cannot_override_exact_basename_with_ancestor_match() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let exact = root.path().join("home/lewis/Dev/cctv");
    let ancestor = root.path().join("home/lewis/trash/cctv-history/assets");
    fs::create_dir_all(&exact).unwrap();
    fs::create_dir_all(&ancestor).unwrap();
    add_dir(&data_dir, &exact);
    add_dir(&data_dir, &ancestor);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["feedback", "cctv", "--path", ancestor.to_str().unwrap()])
        .assert()
        .success()
        .stdout("")
        .stderr("");

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "cctv"])
        .assert()
        .success()
        .stdout(format!("{}\n", exact.display()));
}

#[test]
fn feedback_cannot_override_better_typo_alignment_within_the_same_class() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let cases = [
        (
            "zoxie",
            root.path().join("home/lewis/repos/zoxide"),
            root.path().join("home/lewis/tasks/windowsvirtualmachine"),
        ),
        (
            "wqwen",
            root.path().join("home/lewis/tasks/qwen"),
            root.path().join("home/lewis/tasks/tplinkwirelesstransmitter"),
        ),
    ];

    for (_, expected, incorrect) in &cases {
        fs::create_dir_all(expected).unwrap();
        fs::create_dir_all(incorrect).unwrap();
        add_dir(&data_dir, expected);
        add_dir(&data_dir, incorrect);
    }

    for (query, expected, incorrect) in &cases {
        bin()
            .env("_ZO_DATA_DIR", &data_dir)
            .args(["feedback", query, "--path", incorrect.to_str().unwrap()])
            .assert()
            .success()
            .stdout("")
            .stderr("");

        bin()
            .env("_ZO_DATA_DIR", &data_dir)
            .args(["query", query])
            .assert()
            .success()
            .stdout(format!("{}\n", expected.display()));
    }
}

#[test]
fn feedback_reports_when_path_is_not_a_match() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let existing = root.path().join("home/lewis/Dev/cctv");
    let missing = root.path().join("home/lewis/Dev/not-in-database");
    fs::create_dir_all(&existing).unwrap();
    add_dir(&data_dir, &existing);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["feedback", "cctv", "--path", missing.to_str().unwrap()])
        .assert()
        .success()
        .stdout("")
        .stderr(contains("recorded preference only"));
}

#[test]
fn feedback_can_reach_a_candidate_below_the_first_result_shortlist() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let preferred = root.path().join("home/lewis/preferred/target");
    let alternatives = (0..300)
        .map(|index| root.path().join(format!("home/lewis/alternative-{index}/target")))
        .collect::<Vec<_>>();

    fs::create_dir_all(&preferred).unwrap();
    add_dir(&data_dir, &preferred);
    for alternative in &alternatives {
        fs::create_dir_all(alternative).unwrap();
    }
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["add", "--score", "8"])
        .args(&alternatives)
        .assert()
        .success();

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["feedback", "target", "--path", preferred.to_str().unwrap()])
        .assert()
        .success()
        .stdout("")
        .stderr("");

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "target"])
        .assert()
        .success()
        .stdout(format!("{}\n", preferred.display()));

    let output = bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "target"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8(output).unwrap().lines().next(), preferred.to_str());
}

#[test]
fn first_list_and_interactive_queries_share_typo_exact_evidence() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let expected = root.path().join("alpha/gamut");
    let incorrect = root.path().join("alphi/gamma");
    for path in [&expected, &incorrect] {
        fs::create_dir_all(path).unwrap();
        add_dir(&data_dir, path);
    }
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "alpha", "gamam"])
        .assert()
        .success()
        .stdout(format!("{}\n", expected.display()));
    let output = bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "alpha", "gamam"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8(output).unwrap().lines().next(), expected.to_str());
    let output = bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .env("_ZO_FZF_OPTS", "--filter= --no-sort")
        .args(["query", "--interactive", "--score", "alpha", "gamam"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let output = String::from_utf8(output).unwrap();
    assert_eq!(
        output.lines().next().unwrap().split_once('\t').unwrap().1,
        expected.to_str().unwrap()
    );
}

#[test]
fn empty_query_browses_database_without_path_matching_or_existence_checks() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let first = root.path().join("first");
    let second = root.path().join("second");
    for path in [&first, &second] {
        fs::create_dir_all(path).unwrap();
        add_dir(&data_dir, path);
    }
    add_dir(&data_dir, &second);
    fs::remove_dir(&second).unwrap();
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .assert()
        .success()
        .stdout(format!("{}\n", second.display()));
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list"])
        .assert()
        .success()
        .stdout(format!("{}\n{}\n", second.display(), first.display()));
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .env("_ZO_FZF_OPTS", "--filter= --no-sort")
        .args(["query", "--interactive"])
        .assert()
        .success()
        .stdout(second.to_str().unwrap().to_owned());
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--exclude"])
        .arg(&second)
        .assert()
        .success()
        .stdout(format!("{}\n", first.display()));
}

#[test]
fn explicit_feedback_resolves_an_ambiguous_typo_tie() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let first = root.path().join("one/cctv");
    let second = root.path().join("two/cctv");
    for path in [&first, &second] {
        fs::create_dir_all(path).unwrap();
        add_dir(&data_dir, path);
    }
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "cctx"])
        .assert()
        .failure()
        .stderr(contains("ambiguous typo match"));
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["feedback", "cctx", "--path"])
        .arg(&second)
        .assert()
        .success();
    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "cctx"])
        .assert()
        .success()
        .stdout(format!("{}\n", second.display()));
}

#[test]
fn selected_path_check_only_accepts_missing_or_non_directory_paths() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("file");
    fs::write(&file, "not a directory").unwrap();
    for path in [root.path().join("missing"), file.clone(), file.join("child")] {
        bin().arg("__check-missing").arg(path).assert().success().stdout("").stderr("");
    }
    bin().arg("__check-missing").arg(root.path()).assert().code(1).stdout("").stderr("");
}

#[cfg(target_os = "linux")]
#[test]
fn query_and_feedback_never_probe_candidate_paths_under_strace() {
    if std::process::Command::new("strace").arg("--version").output().is_err() {
        eprintln!("strace unavailable; skipping syscall-level no-probe regression");
        return;
    }
    #[derive(serde::Serialize)]
    struct DiskDir<'a> {
        path: &'a str,
        rank: f64,
        last_accessed: u64,
    }
    let root = tempfile::tempdir().unwrap();
    let sentinel = "/__zoxide_never_probe__/";
    let dirs = [
        DiskDir {
            path: "/__zoxide_never_probe__/one/applicationlauncher",
            rank: 100.0,
            last_accessed: 1,
        },
        DiskDir {
            path: "/__zoxide_never_probe__/two/applicationlauncher",
            rank: 1.0,
            last_accessed: 1,
        },
    ];
    let mut bytes = bincode::serialize(&3u32).unwrap();
    bytes.extend(bincode::serialize(dirs.as_slice()).unwrap());
    fs::write(root.path().join("db.zo"), bytes).unwrap();
    for args in [
        vec!["query", "app"],
        vec!["query", "applaunch"],
        vec!["query", "--list", "app"],
        vec!["query", "--list"],
        vec!["query", "--interactive", "app"],
        vec!["feedback", "app", "--path", dirs[1].path],
    ] {
        let trace = root.path().join("trace");
        Command::new("strace")
            .env("_ZO_DATA_DIR", root.path())
            .env("_ZO_FZF_OPTS", "--filter= --no-sort")
            .args(["-f", "-s", "4096", "-e", "trace=%file", "-o"])
            .arg(&trace)
            .arg(assert_cmd::cargo::cargo_bin("zoxide"))
            .args(&args)
            .assert()
            .success();
        let trace = fs::read_to_string(trace).unwrap();
        assert!(
            !trace
                .lines()
                .filter(|line| !line.contains("execve("))
                .any(|line| line.contains(sentinel)),
            "candidate filesystem probe for {args:?}:\n{trace}"
        );
    }
}

#[cfg(unix)]
#[test]
fn fish_retries_missing_selected_paths_without_deleting_database_entries() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let paths: Vec<_> = ["one/electron", "two/electron", "three/electron"]
        .iter()
        .map(|path| root.path().join(path))
        .collect();
    for (i, path) in paths.iter().enumerate() {
        fs::create_dir_all(path).unwrap();
        bin()
            .env("_ZO_DATA_DIR", &data_dir)
            .args(["add", "--score"])
            .arg((10 - i).to_string())
            .arg(path)
            .assert()
            .success();
    }
    fs::remove_dir(&paths[0]).unwrap();
    fs::remove_dir(&paths[1]).unwrap();
    let before = fs::read(data_dir.join("db.zo")).unwrap();
    let init = bin()
        .args(["init", "fish", "--hook", "none"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let init_path = root.path().join("init.fish");
    fs::write(&init_path, init).unwrap();
    let binary = assert_cmd::cargo::cargo_bin("zoxide");
    let path = std::env::join_paths(
        std::iter::once(binary.parent().unwrap().to_path_buf())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    Command::new("fish")
        .env("PATH", path)
        .env("_ZO_DATA_DIR", &data_dir)
        .current_dir(root.path())
        .args(["--no-config", "-c", "source $argv[1]; __zoxide_z electron; and pwd", "--"])
        .arg(&init_path)
        .assert()
        .success()
        .stdout(format!("{}\n", paths[2].display()))
        .stderr("");
    assert_eq!(fs::read(data_dir.join("db.zo")).unwrap(), before);
}

#[test]
fn weak_exact_match_does_not_hide_a_typo_candidate() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let weak_exact = root.path().join("home/lewis/tasks/applicationlauncher");
    let typo_basename = root.path().join("home/lewis/Dev/aqpl");
    fs::create_dir_all(&weak_exact).unwrap();
    fs::create_dir_all(&typo_basename).unwrap();
    add_dir(&data_dir, &weak_exact);
    add_dir(&data_dir, &typo_basename);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "appl"])
        .assert()
        .success()
        .stdout(contains(weak_exact.to_str().unwrap()))
        .stdout(contains(typo_basename.to_str().unwrap()));
}

#[test]
fn non_interactive_typo_fallback_does_not_prune_better_low_score_match() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let target = root.path().join("home/lewis/Dev/cctv");
    fs::create_dir_all(&target).unwrap();
    add_dir(&data_dir, &target);

    let decoys = (0..129)
        .map(|index| root.path().join(format!("home/lewis/tasks/cachyos-{index}")))
        .collect::<Vec<_>>();
    for decoy in &decoys {
        fs::create_dir_all(decoy).unwrap();
    }
    for _ in 0..2 {
        let mut command = bin();
        command.env("_ZO_DATA_DIR", &data_dir).arg("add").args(&decoys);
        command.assert().success().stdout("").stderr("");
    }

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "cctx"])
        .assert()
        .success()
        .stdout(format!("{}\n", target.display()));
}

#[test]
fn database_only_query_does_not_probe_a_higher_ranked_stale_entry() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let target = root.path().join("home/lewis/Dev/cctx");
    let stale = root.path().join("home/lewis/tasks/cctx");

    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(&stale).unwrap();
    for _ in 0..8 {
        add_dir(&data_dir, &stale);
    }
    add_dir(&data_dir, &target);
    fs::remove_dir_all(&stale).unwrap();

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("cctx")
        .assert()
        .success()
        .stdout(format!("{}\n", stale.display()));
}

#[test]
fn normal_query_prefers_better_path_position_before_higher_frecency() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let exact = root.path().join("home/lewis/tasks/config");
    let suffix = root.path().join("home/lewis/tasks/redragonmouseconfig");
    fs::create_dir_all(&exact).unwrap();
    fs::create_dir_all(&suffix).unwrap();
    add_dir(&data_dir, &exact);
    for _ in 0..8 {
        add_dir(&data_dir, &suffix);
    }

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "tasks", "config"])
        .assert()
        .success()
        .stdout(format!("{}\n{}\n", exact.display(), suffix.display()));
}

#[test]
fn normal_query_uses_shallower_path_depth_as_last_tiebreak() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let shallower = root.path().join("home/lewis/tasks/config");
    let deeper = root.path().join("home/lewis/tasks/cache/config");
    fs::create_dir_all(&shallower).unwrap();
    fs::create_dir_all(&deeper).unwrap();
    add_dir(&data_dir, &shallower);
    add_dir(&data_dir, &deeper);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "config"])
        .assert()
        .success()
        .stdout(format!("{}\n{}\n", shallower.display(), deeper.display()));
}

#[test]
fn short_query_with_mixed_matches_does_not_panic() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let higher_score_match = root.path().join("home/lewis/projects");
    let lower_score_match = root.path().join("home/lewis/personal");
    let non_match = root.path().join("home/lewis/tasks/config");
    fs::create_dir_all(&higher_score_match).unwrap();
    fs::create_dir_all(&lower_score_match).unwrap();
    fs::create_dir_all(&non_match).unwrap();
    for _ in 0..4 {
        add_dir(&data_dir, &higher_score_match);
    }
    add_dir(&data_dir, &lower_score_match);
    add_dir(&data_dir, &non_match);

    bin().env("_ZO_DATA_DIR", &data_dir).args(["query", "--list", "p"]).assert().success().stdout(
        format!(
            "{}\n{}\n{}\n",
            higher_score_match.display(),
            lower_score_match.display(),
            non_match.display()
        ),
    );
}

#[test]
fn database_only_typo_query_returns_missing_paths_without_probing() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let missing = root.path().join("home/lewis/other-terminal");
    fs::create_dir_all(&missing).unwrap();
    add_dir(&data_dir, &missing);
    fs::remove_dir_all(&missing).unwrap();

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("other-terinal")
        .assert()
        .success()
        .stdout(format!("{}\n", missing.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("--all")
        .arg("other-terinal")
        .assert()
        .success()
        .stdout(format!("{}\n", missing.display()));
}

#[test]
fn non_interactive_query_stops_before_typo_fallback_when_exact_results_exist() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let basename = root.path().join("home/lewis/Dev/applicationlauncher");
    let nested = root.path().join("home/lewis/Dev/applicationlauncher/target/release");
    fs::create_dir_all(&basename).unwrap();
    fs::create_dir_all(&nested).unwrap();
    add_dir(&data_dir, &basename);
    add_dir(&data_dir, &nested);

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .args(["query", "--list", "ap", "laun"])
        .assert()
        .success()
        .stdout(format!("{}\n{}\n", basename.display(), nested.display()));

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .env("_ZO_TYPO_FALLBACK", "0")
        .args(["query", "--list", "ap", "laun"])
        .assert()
        .success()
        .stdout(format!("{}\n{}\n", basename.display(), nested.display()));
}

#[test]
fn reported_path_regressions_select_the_expected_destination() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    populate_path_regression_corpus(root.path(), &data_dir);

    assert_path_regression_corpus(root.path(), &data_dir);
}

#[test]
fn reported_path_regressions_survive_an_active_learned_model() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    populate_path_regression_corpus(root.path(), &data_dir);

    give_path_feedback(root.path(), &data_dir, "application", "home/lewis/Dev/applicationlauncher");

    assert_path_regression_corpus(root.path(), &data_dir);
}

#[test]
fn adversarial_feedback_cannot_reintroduce_reported_path_regressions() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    populate_path_regression_corpus(root.path(), &data_dir);

    for (query, incorrect_path) in ADVERSARIAL_PATH_FEEDBACK {
        give_path_feedback(root.path(), &data_dir, query, incorrect_path);
    }

    assert_path_regression_corpus(root.path(), &data_dir);
}
