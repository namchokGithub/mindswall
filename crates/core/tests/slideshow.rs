use mindswall_core::{scheduler::Scheduler, slideshow::Slideshow};
use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};

#[test]
fn shuffle_has_no_repeats_per_cycle_or_at_boundary() {
    let images: Vec<PathBuf> = ["a", "b", "c", "d"].iter().map(PathBuf::from).collect();
    let mut show = Slideshow::new(images.clone(), true).unwrap();
    let first: Vec<_> = (0..4).map(|_| show.next().to_owned()).collect();
    let second: Vec<_> = (0..4).map(|_| show.next().to_owned()).collect();
    assert_eq!(first.iter().collect::<HashSet<_>>().len(), 4);
    assert_eq!(second.iter().collect::<HashSet<_>>().len(), 4);
    assert_ne!(first.last(), second.first());
}

#[test]
fn history_replays_before_advancing_queue() {
    let mut show = Slideshow::new(vec!["a".into(), "b".into(), "c".into()], false).unwrap();
    assert_eq!(show.next(), PathBuf::from("a"));
    assert_eq!(show.next(), PathBuf::from("b"));
    assert_eq!(show.previous().unwrap(), PathBuf::from("a"));
    assert_eq!(show.next(), PathBuf::from("b"));
    assert_eq!(show.next(), PathBuf::from("c"));
}

#[test]
fn reports_position_in_current_cycle_and_history() {
    let mut show = Slideshow::new(vec!["a".into(), "b".into(), "c".into()], false).unwrap();
    assert_eq!(show.position(), None);
    assert_eq!(show.total(), 3);
    show.next();
    assert_eq!(show.position(), Some(1));
    show.next();
    assert_eq!(show.position(), Some(2));
    show.previous();
    assert_eq!(show.position(), Some(1));
    show.next();
    show.next();
    assert_eq!(show.position(), Some(3));
    show.next();
    assert_eq!(show.position(), Some(1));
    show.previous();
    assert_eq!(show.position(), Some(3));
}

#[test]
fn choosing_image_updates_history_and_skips_it_in_current_queue() {
    let mut show = Slideshow::new(vec!["a".into(), "b".into(), "c".into()], false).unwrap();
    assert_eq!(show.next(), PathBuf::from("a"));
    show.select(PathBuf::from("c")).unwrap();
    assert_eq!(show.position(), Some(2));
    assert_eq!(show.current().unwrap(), PathBuf::from("c"));
    assert_eq!(show.previous().unwrap(), PathBuf::from("a"));
    assert_eq!(show.next(), PathBuf::from("c"));
    assert_eq!(show.next(), PathBuf::from("b"));
    assert_eq!(show.position(), Some(3));
}

#[test]
fn scheduler_pauses_resumes_and_handles_elapsed_deadline() {
    let now = Instant::now();
    let mut timer = Scheduler::new(Duration::from_secs(60), now);
    assert!(!timer.is_due(now + Duration::from_secs(59)));
    timer.pause(now + Duration::from_secs(20));
    assert!(!timer.is_due(now + Duration::from_secs(100)));
    timer.resume(now + Duration::from_secs(100));
    assert!(timer.is_due(now + Duration::from_secs(140)));
    timer.reset(now + Duration::from_secs(1000));
    assert!(!timer.is_due(now + Duration::from_secs(1000)));
}

fn folder(path: &str) -> mindswall_core::config::Folder {
    mindswall_core::config::Folder {
        path: PathBuf::from(path),
        enabled: true,
        recursive: true,
    }
}

/// Six images in a large folder, two in a small one, and one in a third.
fn mixed_images() -> Vec<PathBuf> {
    let mut images: Vec<PathBuf> = (0..6)
        .map(|i| PathBuf::from(format!("big/{i}.jpg")))
        .collect();
    images.extend(["small/a.jpg", "small/b.jpg", "tiny/x.jpg"].map(PathBuf::from));
    images
}

fn folder_of(path: &std::path::Path) -> String {
    path.parent().unwrap().to_string_lossy().into_owned()
}

#[test]
fn mixing_folders_takes_one_image_from_each_folder_in_turn() {
    let folders = [folder("big"), folder("small"), folder("tiny")];
    for _ in 0..20 {
        let mut show = Slideshow::new(mixed_images(), true).unwrap();
        show.set_mix(Some(&folders));
        let cycle: Vec<_> = (0..9).map(|_| show.next().to_owned()).collect();
        // Every image once per cycle.
        assert_eq!(cycle.iter().collect::<HashSet<_>>().len(), 9);
        // The first three images come from three different folders, and the
        // small folders are used up before the large one.
        let first: HashSet<_> = cycle[..3].iter().map(|path| folder_of(path)).collect();
        assert_eq!(first.len(), 3);
        assert!(cycle[5..].iter().all(|path| folder_of(path) == "big"));
    }
}

#[test]
fn mixing_folders_puts_nested_folders_in_their_own_turn() {
    // An image in a nested folder belongs to the nested folder.
    let folders = [folder("photos"), folder("photos/phone")];
    let images: Vec<PathBuf> = [
        "photos/a.jpg",
        "photos/b.jpg",
        "photos/phone/c.jpg",
        "photos/phone/d.jpg",
    ]
    .map(PathBuf::from)
    .to_vec();
    let mut show = Slideshow::new(images, true).unwrap();
    show.set_mix(Some(&folders));
    let cycle: Vec<_> = (0..4).map(|_| show.next().to_owned()).collect();
    assert_ne!(folder_of(&cycle[0]), folder_of(&cycle[1]));
    assert_ne!(folder_of(&cycle[2]), folder_of(&cycle[3]));
}

#[test]
fn a_restored_cycle_continues_with_images_not_shown_yet() {
    let images: Vec<PathBuf> = ["a", "b", "c", "d", "e"].map(PathBuf::from).to_vec();
    let mut show = Slideshow::new(images.clone(), true).unwrap();
    show.next();
    show.next();
    let played = show.played();
    assert_eq!(played.len(), 2);

    // A new run restores the cycle, ignoring images no longer there.
    let mut again = Slideshow::new(images.clone(), true).unwrap();
    let mut saved = played.clone();
    saved.push(PathBuf::from("deleted"));
    again.restore(&saved);
    assert_eq!(again.position(), None);
    let rest: Vec<_> = (0..3).map(|_| again.next().to_owned()).collect();
    assert!(rest.iter().all(|path| !played.contains(path)));
    assert_eq!(again.position(), Some(5));
    // Then a new cycle starts with every image again.
    let next: Vec<_> = (0..5).map(|_| again.next().to_owned()).collect();
    assert_eq!(next.iter().collect::<HashSet<_>>().len(), 5);
}

#[test]
fn a_finished_cycle_restores_to_a_new_cycle() {
    let images: Vec<PathBuf> = ["a", "b"].map(PathBuf::from).to_vec();
    let mut show = Slideshow::new(images.clone(), false).unwrap();
    show.restore(&images);
    assert_eq!(show.next(), PathBuf::from("a"));
    assert_eq!(show.position(), Some(1));
    // Nothing saved leaves the slideshow as it was.
    let mut fresh = Slideshow::new(images, false).unwrap();
    fresh.restore(&[]);
    assert_eq!(fresh.next(), PathBuf::from("a"));
}

#[test]
fn images_combined_or_chosen_count_as_played() {
    let images: Vec<PathBuf> = ["a", "b", "c", "d"].map(PathBuf::from).to_vec();
    let mut show = Slideshow::new(images, false).unwrap();
    show.next_available_with(|_, upcoming| -> Result<Vec<PathBuf>, ()> {
        Ok(upcoming.unwrap()[1..2].to_vec())
    })
    .unwrap();
    show.select(PathBuf::from("d")).unwrap();
    assert_eq!(show.played(), ["a", "c", "d"].map(PathBuf::from));
}

#[test]
fn a_new_cycle_starts_again_from_the_first_image_and_forgets_what_was_shown() {
    let images: Vec<PathBuf> = ["a", "b", "c", "d"].iter().map(PathBuf::from).collect();
    let mut show = Slideshow::new(images, false).unwrap();
    show.next();
    show.next();
    show.next();
    show.previous();
    assert_eq!(show.played().len(), 3);
    show.new_cycle();
    // Next starts the new cycle instead of replaying "c" from history.
    assert_eq!(show.next(), PathBuf::from("a"));
    assert_eq!(show.position(), Some(1));
    assert_eq!(show.played(), [PathBuf::from("a")]);
    // Previous still goes back to what was shown before.
    assert_eq!(show.previous().unwrap(), PathBuf::from("b"));
}

#[test]
fn a_new_cycle_shows_every_image_once_again() {
    let images: Vec<PathBuf> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(PathBuf::from)
        .collect();
    let mut show = Slideshow::new(images, true).unwrap();
    let before = show.next().to_owned();
    show.next();
    show.new_cycle();
    let cycle: HashSet<_> = (0..5).map(|_| show.next().to_owned()).collect();
    assert_eq!(cycle.len(), 5);
    assert_eq!(show.played().len(), 5);
    assert!(cycle.contains(&before));
}
