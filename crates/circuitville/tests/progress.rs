//! Streaks, spaced-repetition review and trophies.
use circuitville::profile::Profile;
use circuitville::progress::{self, StreakEvent};
use circuitville::quest::campaign;

#[test]
fn streak_grows_is_forgiving_and_resets() {
    let mut p = Profile::default();
    assert_eq!(p.touch(100), vec![StreakEvent::Started]);
    assert_eq!(p.touch(100), vec![StreakEvent::Same], "twice a day counts once");
    assert_eq!(p.touch(101), vec![StreakEvent::Grew(2)]);
    // a missed day with no freeze ends the streak
    assert_eq!(p.touch(103), vec![StreakEvent::Reset { was: 2 }]);
    assert_eq!(p.streak, 1);
    // build to a full week: a freeze is earned
    for d in 104..=109 {
        p.touch(d);
    }
    assert_eq!(p.streak, 7);
    assert_eq!(p.freezes, 1, "one freeze per week of streak");
    // one missed day is covered by the freeze
    let ev = p.touch(111);
    assert_eq!(ev, vec![StreakEvent::Saved { used: 1, streak: 8 }]);
    assert_eq!(p.freezes, 0);
    assert_eq!(p.best_streak, 8);
    // shown streak: alive today and tomorrow, gone after that (no freezes left)
    assert_eq!(p.streak_now(111), 8);
    assert_eq!(p.streak_now(112), 8);
    assert_eq!(p.streak_now(114), 0);
}

#[test]
fn review_uses_finished_levels_and_spaces_them_out() {
    let mut p = Profile::default();
    assert!(progress::due_reviews(&p, 500, 5).is_empty(), "nothing finished, nothing to review");
    let camp = campaign();
    for l in camp.levels.iter().flatten().take(6) {
        p.record(&l.id, 1, 10.0, 3, 0);
    }
    let due = progress::due_reviews(&p, 500, 3);
    assert_eq!(due.len(), 3);
    let first = due[0].level_id.clone();
    let mut sorted = due[0].shuffled_options.clone();
    sorted.sort();
    assert_eq!(sorted, (0..due[0].quiz.options.len()).collect::<Vec<_>>(), "shuffle keeps every option");
    p.answer_review(&first, true, 500);
    assert_eq!(p.reviews[&first].due, 501, "box 1 = tomorrow");
    p.answer_review(&first, true, 501);
    assert_eq!(p.reviews[&first].due, 504, "box 2 = 3 days");
    assert!(!progress::due_reviews(&p, 502, 10).iter().any(|r| r.level_id == first), "not due yet");
    p.answer_review(&first, false, 504);
    assert_eq!(p.reviews[&first].box_, 0, "a wrong answer starts over");
    assert_eq!(p.reviews[&first].due, 505);
    assert_eq!(p.reviews[&first].wrong, 1);
}

#[test]
fn trophies_are_earned_once_from_real_progress() {
    let mut p = Profile::default();
    assert!(progress::newly_earned(&p).is_empty());
    let camp = campaign();
    let first = camp.levels.iter().flatten().next().unwrap();
    p.record(&first.id, 3, 5.0, 2, 0);
    let t = progress::newly_earned(&p);
    assert!(t.contains(&"first_spark".to_string()));
    progress::award(&mut p, &t, 10);
    assert!(progress::newly_earned(&p).iter().all(|x| x != "first_spark"), "never awarded twice");
    // finishing every level of a world earns its trophy
    for l in &camp.levels[0] {
        p.record(&l.id, 1, 5.0, 2, 0);
    }
    assert!(progress::newly_earned(&p).contains(&format!("world:{}", camp.worlds[0].id)));
    // every trophy id is unique
    let all = progress::all_trophies();
    let mut ids: Vec<&String> = all.iter().map(|t| &t.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all.len());
    assert!(p.xp() > 0);
}
