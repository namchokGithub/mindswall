use mindswall_core::history::{History, HistoryEntry};

#[test]
fn history_limits_entries_and_persists() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    let mut history = History::default();
    for n in 0..105 {
        history.push(HistoryEntry {
            path: format!("{n}.jpg").into(),
            timestamp: n,
            monitor: None,
            combined: Vec::new(),
        });
    }
    assert_eq!(history.entries.len(), 10);
    history.save(&path).unwrap();
    let restored = History::load(&path).unwrap();
    assert_eq!(restored.entries.first().unwrap().timestamp, 104);
    assert_eq!(restored.entries.last().unwrap().timestamp, 95);
}

#[test]
fn legacy_history_loads_only_the_ten_most_recent_and_saves_that_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    let entries: Vec<_> = (0..100)
        .rev()
        .map(|timestamp| HistoryEntry {
            path: format!("{timestamp}.jpg").into(),
            timestamp,
            monitor: None,
            combined: Vec::new(),
        })
        .collect();
    std::fs::write(&path, serde_json::to_vec(&History { entries }).unwrap()).unwrap();
    let history = History::load(&path).unwrap();
    assert_eq!(history.entries.len(), 10);
    assert_eq!(history.entries.first().unwrap().timestamp, 99);
    assert_eq!(history.entries.last().unwrap().timestamp, 90);
    history.save(&path).unwrap();
    let saved: History = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(saved.entries.len(), 10);
}

fn entry(path: &str, timestamp: u64, monitor: Option<&str>, combined: &[&str]) -> HistoryEntry {
    HistoryEntry {
        path: path.into(),
        timestamp,
        monitor: monitor.map(str::to_owned),
        combined: combined.iter().map(Into::into).collect(),
    }
}

#[test]
fn showing_a_wallpaper_again_moves_it_to_the_top_instead_of_adding_a_copy() {
    let mut history = History::default();
    history.push(entry("a.jpg", 1, None, &[]));
    history.push(entry("b.jpg", 2, None, &[]));
    history.push(entry("a.jpg", 3, Some("DISPLAY2"), &[]));
    let shown: Vec<_> = history
        .entries
        .iter()
        .map(|e| (e.path.to_str().unwrap(), e.timestamp, e.monitor.as_deref()))
        .collect();
    assert_eq!(shown, [("a.jpg", 3, Some("DISPLAY2")), ("b.jpg", 2, None)]);
}

#[test]
fn combined_wallpapers_match_only_with_the_same_images() {
    let mut history = History::default();
    history.push(entry("a.jpg", 1, None, &["b.jpg", "c.jpg"]));
    history.push(entry("a.jpg", 2, None, &[]));
    history.push(entry("a.jpg", 3, None, &["b.jpg"]));
    history.push(entry("a.jpg", 4, None, &["c.jpg", "b.jpg"]));
    let timestamps: Vec<_> = history.entries.iter().map(|e| e.timestamp).collect();
    assert_eq!(timestamps, [4, 3, 2]);
}

#[test]
fn saved_duplicates_are_removed_when_loading_and_ten_wallpapers_remain() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    let entries: Vec<_> = (0..30)
        .rev()
        .map(|n| entry(&format!("{}.jpg", n / 2), n, None, &[]))
        .collect();
    std::fs::write(&path, serde_json::to_vec(&History { entries }).unwrap()).unwrap();
    let history = History::load(&path).unwrap();
    let timestamps: Vec<_> = history.entries.iter().map(|e| e.timestamp).collect();
    assert_eq!(timestamps, [29, 27, 25, 23, 21, 19, 17, 15, 13, 11]);
}
