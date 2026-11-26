use branchlight::git_actions::{git, perform, Action, State};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "branchlight-sync-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        run(&root, &["init", "-b", "main"]);
        identity(&root);
        commit(&root, "base.txt", "base");
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(root: &Path, args: &[&str]) -> String {
    git(root, args).unwrap()
}
fn identity(root: &Path) {
    for (key, val) in [
        ("user.name", "Branchlight Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
        ("core.hooksPath", "unused-test-hooks"),
    ] {
        run(root, &["config", key, val]);
    }
}
fn commit(root: &Path, path: &str, value: &str) {
    fs::write(root.join(path), value).unwrap();
    run(root, &["add", "--", path]);
    run(root, &["commit", "-m", value]);
}

#[test]
fn publish_pull_stash_and_fetch_with_a_local_remote() {
    let fixture = Fixture::new();
    let root = &fixture.0;
    let remote = root.join(".git/remote.git");
    run(
        root,
        &["init", "--bare", "-b", "main", remote.to_str().unwrap()],
    );
    run(root, &["remote", "add", "origin", remote.to_str().unwrap()]);
    perform(root, "main", Action::Push).unwrap();
    assert_eq!(State::read(root).unwrap().upstream, "origin/main");
    let peer = root.join(".git/peer");
    run(
        root,
        &[
            "clone",
            "--",
            remote.to_str().unwrap(),
            peer.to_str().unwrap(),
        ],
    );
    identity(&peer);
    commit(&peer, "from-peer", "peer");
    perform(&peer, "main", Action::Push).unwrap();
    perform(root, "main", Action::Fetch).unwrap();
    assert_eq!(State::read(root).unwrap().ahead, Some((0, 1)));
    perform(root, "main", Action::Pull).unwrap();
    assert_eq!(fs::read_to_string(root.join("from-peer")).unwrap(), "peer");
    let path = "space [1].txt";
    fs::write(root.join(path), "save").unwrap();
    perform(root, "main", Action::Stash("work in progress".into())).unwrap();
    assert!(!root.join(path).exists());
    let state = State::read(root).unwrap();
    assert!(state.stashes[0].1.contains("work in progress"));
    perform(root, "main", Action::Apply(state.stashes[0].0.clone())).unwrap();
    assert_eq!(fs::read_to_string(root.join(path)).unwrap(), "save");
    assert_eq!(State::read(root).unwrap().stashes.len(), 1);
}

#[test]
fn resolve_merge_rebase_continue_and_abort() {
    let fixture = Fixture::new();
    let root = &fixture.0;
    run(root, &["switch", "-c", "topic"]);
    commit(root, "base.txt", "topic");
    run(root, &["switch", "main"]);
    commit(root, "base.txt", "main");
    let start = run(root, &["rev-parse", "HEAD"]);
    let topic = "refs/heads/topic".to_owned();
    assert!(perform(root, "main", Action::Merge(topic.clone())).is_err());
    let state = State::read(root).unwrap();
    assert_eq!(state.conflicts, ["base.txt"]);
    assert_eq!(state.sequence, Some("merge"));
    perform(root, "main", Action::Abort).unwrap();
    assert_eq!(run(root, &["rev-parse", "HEAD"]), start);
    assert!(perform(root, "main", Action::Merge(topic.clone())).is_err());
    perform(
        root,
        "main",
        Action::Resolve("base.txt".into(), Some("--theirs")),
    )
    .unwrap();
    perform(root, "main", Action::Continue).unwrap();
    assert_eq!(fs::read_to_string(root.join("base.txt")).unwrap(), "topic");
    run(root, &["switch", "-c", "replay", start.trim()]);
    assert!(perform(root, "replay", Action::Rebase(topic)).is_err());
    let state = State::read(root).unwrap();
    assert_eq!(state.sequence, Some("rebase"));
    perform(
        root,
        &state.branch,
        Action::Resolve("base.txt".into(), Some("--theirs")),
    )
    .unwrap();
    perform(root, &state.branch, Action::Continue).unwrap();
    assert_eq!(State::read(root).unwrap().branch, "replay");
    assert_eq!(fs::read_to_string(root.join("base.txt")).unwrap(), "main");
    run(root, &["switch", "-c", "squash-source"]);
    commit(root, "new.txt", "squashed");
    run(root, &["switch", "replay"]);
    perform(
        root,
        "replay",
        Action::Squash("refs/heads/squash-source".into()),
    )
    .unwrap();
    assert!(run(root, &["diff", "--cached", "--name-only"]).contains("new.txt"));
}

#[test]
fn text_resolution_detects_external_edits_before_saving() {
    let fixture = Fixture::new();
    let root = &fixture.0;
    run(root, &["switch", "-c", "edits"]);
    commit(root, "base.txt", "incoming");
    run(root, &["switch", "main"]);
    commit(root, "base.txt", "current");
    assert!(perform(root, "main", Action::Merge("refs/heads/edits".into())).is_err());
    let text = branchlight::git_actions::read_conflict(root, "base.txt").unwrap();
    assert!(text.contains("<<<<<<<"));
    fs::write(root.join("base.txt"), "external edit").unwrap();
    assert!(perform(
        root,
        "main",
        Action::SaveResolution("base.txt".into(), text, "final".into())
    )
    .is_err());
    assert_eq!(
        fs::read_to_string(root.join("base.txt")).unwrap(),
        "external edit"
    );
    perform(
        root,
        "main",
        Action::SaveResolution("base.txt".into(), "external edit".into(), "combined".into()),
    )
    .unwrap();
    perform(root, "main", Action::Continue).unwrap();
    assert_eq!(run(root, &["show", "HEAD:base.txt"]), "combined");
}
