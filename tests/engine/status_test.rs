//! `PathStatus` names and actions, as `sync status --output json` reports them.

use rcloud::engine::status::PathStatus;

#[test]
fn names_are_stable_snake_case() {
    let names: Vec<&str> = [
        PathStatus::Unchanged,
        PathStatus::LocalChanged,
        PathStatus::RemoteChanged,
        PathStatus::Diverged,
        PathStatus::NeverSynced,
        PathStatus::LocalMissing,
        PathStatus::RemoteUnknown,
    ]
    .iter()
    .map(PathStatus::as_str)
    .collect();

    assert_eq!(
        names,
        [
            "unchanged",
            "local_changed",
            "remote_changed",
            "diverged",
            "never_synced",
            "local_missing",
            "remote_unknown"
        ]
    );
}

#[test]
fn only_one_direction_statuses_have_an_action() {
    assert_eq!(PathStatus::LocalChanged.action(), Some("push"));
    assert_eq!(PathStatus::NeverSynced.action(), Some("push"));
    assert_eq!(PathStatus::RemoteChanged.action(), Some("pull"));
    assert_eq!(PathStatus::LocalMissing.action(), Some("pull"));
    assert_eq!(PathStatus::Diverged.action(), None);
    assert_eq!(PathStatus::Unchanged.action(), None);
    assert_eq!(PathStatus::RemoteUnknown.action(), None);
}
