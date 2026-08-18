use std::fs;

use assert_cmd::Command;
use predicates::str::contains;

fn bin() -> Command {
    Command::cargo_bin("zoxide").unwrap()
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
fn exact_query_keeps_lower_ranked_existing_paths_after_stale_entries() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let target = root.path().join("home/lewis/Dev/cctx");
    let stale = (0..20)
        .map(|index| root.path().join(format!("home/lewis/tasks/cctx-{index}")))
        .collect::<Vec<_>>();

    fs::create_dir_all(&target).unwrap();
    for path in &stale {
        fs::create_dir_all(path).unwrap();
        for _ in 0..8 {
            add_dir(&data_dir, path);
        }
    }
    add_dir(&data_dir, &target);
    for path in &stale {
        fs::remove_dir_all(path).unwrap();
    }

    bin()
        .env("_ZO_DATA_DIR", &data_dir)
        .arg("query")
        .arg("cctx")
        .assert()
        .success()
        .stdout(format!("{}\n", target.display()));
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
fn query_typo_fallback_ignores_missing_paths_unless_all_is_set() {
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
        .failure()
        .stderr(contains("no match found"));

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
