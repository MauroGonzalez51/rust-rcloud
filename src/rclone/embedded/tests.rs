use super::*;
use crate::ports::TransferProgress;
use std::sync::Mutex;

fn runner() -> LibRcloneRunner {
    LibRcloneRunner::new()
}

fn path(dir: &tempfile::TempDir, name: &str) -> String {
    dir.path().join(name).to_string_lossy().into_owned()
}

#[test]
fn splits_paths_into_parent_and_name() {
    assert_eq!(split("/a/b/c.txt"), ("/a/b".into(), "c.txt".into()));
    assert_eq!(split("/c.txt"), ("/".into(), "c.txt".into()));
    assert_eq!(split("remote:dir/obj"), ("remote:dir".into(), "obj".into()));
    assert_eq!(split("remote:obj"), ("remote:".into(), "obj".into()));
    assert_eq!(split("dir/"), (".".into(), "dir".into()));
}

#[test]
fn transfers_a_file_under_the_destination_name() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "hello").unwrap();

    let outcome = runner()
        .transfer(&path(&dir, "a.txt"), &path(&dir, "b.txt"), &[], false)
        .unwrap();

    assert!(outcome.success());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "hello"
    );
}

#[test]
fn transfers_a_directory_mirroring_its_contents() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src/sub")).unwrap();
    std::fs::write(dir.path().join("src/sub/a.txt"), "hello").unwrap();

    let outcome = runner()
        .transfer(&path(&dir, "src"), &path(&dir, "dst"), &[], false)
        .unwrap();

    assert!(outcome.success());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("dst/sub/a.txt")).unwrap(),
        "hello"
    );
}

#[test]
fn a_missing_source_is_a_failed_transfer_not_an_error() {
    let dir = tempfile::tempdir().unwrap();

    let outcome = runner()
        .transfer(&path(&dir, "nope"), &path(&dir, "dst"), &[], false)
        .unwrap();

    assert!(!outcome.success());
    assert!(
        !runner()
            .copy_to(&path(&dir, "nope"), &path(&dir, "dst"))
            .unwrap()
    );
}

#[test]
fn overwrite_rewrites_an_identical_destination() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one").unwrap();
    let (src, dst) = (path(&dir, "a.txt"), path(&dir, "b.txt"));
    assert!(runner().transfer(&src, &dst, &[], false).unwrap().success());

    std::fs::write(dir.path().join("b.txt"), "xxx").unwrap();
    let past = std::time::SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(dir.path().join("b.txt"))
        .unwrap()
        .set_modified(past)
        .unwrap();
    std::fs::File::options()
        .write(true)
        .open(dir.path().join("a.txt"))
        .unwrap()
        .set_modified(past)
        .unwrap();

    assert!(runner().transfer(&src, &dst, &[], true).unwrap().success());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "one"
    );
}

#[test]
fn lists_entries_with_a_slash_on_directories() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("a.txt"), "x").unwrap();

    let mut entries = runner().list(&dir.path().to_string_lossy()).unwrap();
    entries.sort();

    assert_eq!(entries, ["a.txt", "sub/"]);
    assert!(runner().list(&path(&dir, "missing")).unwrap().is_empty());
}

#[test]
fn reads_and_deletes_a_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "hello").unwrap();
    let file = path(&dir, "a.txt");

    assert_eq!(
        runner().read_file(&file).unwrap().as_deref(),
        Some(&b"hello"[..])
    );
    assert!(
        runner()
            .read_file(&path(&dir, "missing"))
            .unwrap()
            .is_none()
    );

    runner().delete_file(&file).unwrap();
    assert!(!dir.path().join("a.txt").exists());
    runner().delete_file(&file).unwrap();
}

#[test]
fn purges_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("sub/a.txt"), "x").unwrap();

    runner().purge(&path(&dir, "sub")).unwrap();

    assert!(!dir.path().join("sub").exists());
}

#[test]
fn reads_metadata_of_an_object() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "x").unwrap();

    let metadata = runner().metadata(&path(&dir, "a.txt")).unwrap().unwrap();

    assert!(metadata.contains_key("mtime"), "{metadata:?}");
    assert!(runner().metadata(&path(&dir, "missing")).unwrap().is_none());
}

#[test]
fn reports_the_features_of_a_backend() {
    let features = runner().features(":local").unwrap();

    assert!(features.contains("IsLocal"), "{features:?}");
}

#[test]
fn knows_its_version() {
    assert!(LibRcloneRunner::version().unwrap().starts_with('v'));
}

struct Recorder {
    updates: Arc<Mutex<Vec<TransferStats>>>,
}

struct RecorderBar(Arc<Mutex<Vec<TransferStats>>>);

impl TransferProgress for RecorderBar {
    fn update(&mut self, stats: &TransferStats) {
        self.0.lock().unwrap().push(*stats);
    }
}

impl TransferObserver for Recorder {
    fn wants_bar(&self) -> bool {
        true
    }

    fn begin(&self) -> Box<dyn TransferProgress> {
        Box::new(RecorderBar(Arc::clone(&self.updates)))
    }
}

#[test]
fn a_transfer_with_a_bar_reports_its_bytes() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("big.bin"), vec![7u8; 3 * 1024 * 1024]).unwrap();
    let updates = Arc::new(Mutex::new(Vec::new()));
    let runner = runner().with_observer(Arc::new(Recorder {
        updates: Arc::clone(&updates),
    }));

    let outcome = runner
        .transfer(&path(&dir, "big.bin"), &path(&dir, "copy.bin"), &[], false)
        .unwrap();

    assert!(outcome.success());
    let last = *updates.lock().unwrap().last().expect("the bar was fed");
    assert_eq!(last.bytes, 3 * 1024 * 1024);
    assert_eq!(last.total_bytes, 3 * 1024 * 1024);
}

#[test]
fn a_failed_transfer_with_a_bar_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let updates = Arc::new(Mutex::new(Vec::new()));
    let runner = runner().with_observer(Arc::new(Recorder { updates }));

    let outcome = runner
        .transfer(&path(&dir, "nope"), &path(&dir, "dst"), &[], false)
        .unwrap();

    assert!(!outcome.success());
}
