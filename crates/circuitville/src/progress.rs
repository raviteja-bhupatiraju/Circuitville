//! Habit and memory mechanics that are tied to real learning, not to busy-work:
//!
//! * **Streak**: a day counts when the player really does something (finishes a level, a project, or a daily review).
//!   Missing a day is forgiven by a *freeze*; one is earned for every 7 days of streak (hold at most 2), so a streak is never
//!   lost to a sick day.
//! * **Daily review**: a few quiz questions from levels the player already finished, scheduled with spaced repetition
//!   (Leitner boxes: 1, 3, 7, 14, 30 days). A wrong answer sends the question back to the start.
//! * **Trophies**: hand-written achievements for learning milestones.

use crate::profile::Profile;
use crate::quest::{campaign, Quiz};
use serde::{Deserialize, Serialize};

/// Today as a day number (days since 1970-01-01, local time).
pub fn today() -> i64 {
    use chrono::Datelike;
    chrono::Local::now().date_naive().num_days_from_ce() as i64 - 719_163
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Review {
    /// Leitner box 0..=4
    pub box_: u8,
    /// day number when it is next due
    pub due: i64,
    pub right: u32,
    pub wrong: u32,
}

pub const INTERVALS: [i64; 5] = [1, 3, 7, 14, 30];

#[derive(Clone, Debug, PartialEq)]
pub enum StreakEvent {
    /// nothing changed (already counted today)
    Same,
    /// the first day of a streak
    Started,
    /// the streak grew to this length
    Grew(u32),
    /// days were missed but freezes covered them
    Saved { used: u32, streak: u32 },
    /// the streak had run out; a new one starts
    Reset { was: u32 },
    /// a freeze was earned (also reported with the growth)
    EarnedFreeze,
}

impl Profile {
    /// Record that the player did something worth a streak day. Returns what happened (for a friendly message).
    pub fn touch(&mut self, today: i64) -> Vec<StreakEvent> {
        let mut ev = vec![];
        if self.last_active_day == today || today < self.last_active_day {
            // same day, or the clock / time zone moved backwards: never inflate the streak
            return vec![StreakEvent::Same];
        }
        if self.last_active_day == 0 {
            self.streak = 1;
            ev.push(StreakEvent::Started);
        } else {
            let gap = today.saturating_sub(self.last_active_day).clamp(1, u32::MAX as i64) as u32; // 1 = yesterday
            if gap == 1 {
                self.streak += 1;
                ev.push(StreakEvent::Grew(self.streak));
            } else {
                let missed = gap - 1;
                if self.freezes >= missed {
                    self.freezes -= missed;
                    self.streak += 1;
                    ev.push(StreakEvent::Saved { used: missed, streak: self.streak });
                } else {
                    ev.push(StreakEvent::Reset { was: self.streak });
                    self.streak = 1;
                }
            }
        }
        self.last_active_day = today;
        self.best_streak = self.best_streak.max(self.streak);
        if self.streak > 0 && self.streak % 7 == 0 && self.freezes < 2 {
            self.freezes += 1;
            ev.push(StreakEvent::EarnedFreeze);
        }
        ev
    }

    /// The streak as the player should see it today: it is still alive until the end of the day after the last activity,
    /// and freezes would cover short gaps.
    pub fn streak_now(&self, today: i64) -> u32 {
        if self.last_active_day == 0 {
            return 0;
        }
        let gap = today.saturating_sub(self.last_active_day).clamp(0, u32::MAX as i64) as u32;
        if gap <= 1 || self.freezes >= gap - 1 {
            self.streak
        } else {
            0
        }
    }

    /// Experience points: stars, quizzes, projects and reviews all count, none of them can be farmed by repeating one thing.
    pub fn xp(&self) -> u32 {
        let reviews: u32 = self.reviews.values().map(|r| r.right).sum();
        self.total_stars() * 20 + self.quiz_done.len() as u32 * 25 + self.projects_done.len() as u32 * 15 + reviews * 5
    }

    /// Mark a review answer; schedules the next time this question comes back.
    pub fn answer_review(&mut self, level: &str, correct: bool, today: i64) {
        let r = self.reviews.entry(level.to_string()).or_default();
        let old = r.box_ as usize;
        if correct {
            r.right += 1;
            r.due = today + INTERVALS[old.min(4)];
            r.box_ = r.box_.saturating_add(1).min(4);
        } else {
            r.wrong += 1;
            r.box_ = 0;
            // come back soon, but not in the same session
            r.due = today + 1;
        }
    }
}

/// How many questions are due (cheap: no shuffling), capped at `cap`.
pub fn due_count(p: &Profile, today: i64, cap: usize) -> usize {
    campaign().levels.iter().flatten().filter(|l| l.quiz.is_some() && p.completed(&l.id) && p.reviews.get(&l.id).map(|r| r.due).unwrap_or(0) <= today).count().min(cap)
}

pub struct ReviewItem {
    pub level_id: String,
    pub level_title: String,
    pub quiz: &'static Quiz,
    pub shuffled_options: Vec<usize>,
}

/// Questions due today: finished levels with a quiz, overdue ones first, questions the player got wrong most often first.
pub fn due_reviews(p: &Profile, today: i64, n: usize) -> Vec<ReviewItem> {
    let camp = campaign();
    let mut pool: Vec<(i64, u32, &'static crate::quest::Level)> = vec![];
    for l in camp.levels.iter().flatten() {
        let Some(_) = &l.quiz else { continue };
        if !p.completed(&l.id) {
            continue;
        }
        let r = p.reviews.get(&l.id);
        let due = r.map(|r| r.due).unwrap_or(0);
        if due <= today {
            pool.push((due, r.map(|r| r.wrong).unwrap_or(0), l));
        }
    }
    // overdue first, then often-wrong first; a day-seeded order keeps ties stable within one day but changes between days
    pool.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then_with(|| hash2(&a.2.id, today).cmp(&hash2(&b.2.id, today))));
    pool.into_iter()
        .take(n)
        .filter_map(|(_, _, l)| {
            let q = l.quiz.as_ref()?;
            let mut order: Vec<usize> = (0..q.options.len()).collect();
            order.sort_by_key(|i| hash2(&format!("{}{}", l.id, i), today));
            Some(ReviewItem { level_id: l.id.clone(), level_title: l.title.clone(), quiz: q, shuffled_options: order })
        })
        .collect()
}

fn hash2(s: &str, n: i64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    n.hash(&mut h);
    h.finish()
}

// ===================================================================================================== trophies

pub struct Trophy {
    pub id: String,
    pub title: String,
    pub desc: String,
}

fn t(id: &str, title: &str, desc: &str) -> Trophy {
    Trophy { id: id.into(), title: title.into(), desc: desc.into() }
}

/// Every trophy there is (world trophies are generated from the campaign).
pub fn all_trophies() -> Vec<Trophy> {
    let mut v = vec![
        t("first_spark", "First Spark", "Finish your first level."),
        t("stars_25", "Twenty-five Stars", "Collect 25 stars."),
        t("stars_50", "Fifty Stars", "Collect 50 stars."),
        t("stars_100", "A Hundred Stars", "Collect 100 stars."),
        t("shiny_5", "Shiny", "Get 3 stars on 5 different levels."),
        t("shiny_20", "Gold Standard", "Get 3 stars on 20 different levels."),
        t("self_starter", "Self-Starter", "Finish 5 levels without using a hint."),
        t("boss_1", "Boss Beater", "Finish a boss level."),
        t("boss_5", "Boss Rush", "Finish 5 boss levels."),
        t("detective", "Detective", "Fix 3 broken circuits."),
        t("quiz_10", "Quiz Whiz", "Answer 10 quick checks right."),
        t("quiz_30", "Know-It-All", "Answer 30 quick checks right."),
        t("memory_5", "Good Memory", "Get 5 daily-review questions right."),
        t("memory_25", "Elephant Memory", "Get 25 daily-review questions right."),
        t("streak_3", "On a Roll", "Learn 3 days in a row."),
        t("streak_7", "Week of Watts", "Learn 7 days in a row."),
        t("streak_30", "Electric Month", "Learn 30 days in a row."),
        t("projects_5", "Project Starter", "Finish 5 guided projects."),
        t("projects_25", "Project Pro", "Finish 25 guided projects."),
        t("parts_15", "Parts Collector", "Use 15 different kinds of parts."),
        t("parts_40", "Parts Hoarder", "Use 40 different kinds of parts."),
        t("concepts_10", "Well Rounded", "Practise 10 different ideas."),
    ];
    for w in &campaign().worlds {
        v.push(t(&format!("world:{}", w.id), &format!("{} cleared", w.title), &format!("Finish every level in {}.", w.title)));
    }
    v
}

/// Trophies the profile has now earned but not yet been given. The caller stores them with `award`.
pub fn newly_earned(p: &Profile) -> Vec<String> {
    let camp = campaign();
    let stars = p.total_stars();
    let done: Vec<&crate::quest::Level> = camp.levels.iter().flatten().filter(|l| p.completed(&l.id)).collect();
    let three = done.iter().filter(|l| p.quest.get(&l.id).map(|r| r.stars >= 3).unwrap_or(false)).count();
    let no_hint = done.iter().filter(|l| p.quest.get(&l.id).map(|r| r.hints_used == 0).unwrap_or(false)).count();
    let bosses = done.iter().filter(|l| l.kind == "boss").count();
    let debugs = done.iter().filter(|l| l.kind == "debug").count();
    let reviews: u32 = p.reviews.values().map(|r| r.right).sum();
    let mut out = vec![];
    let mut chk = |id: &str, ok: bool| {
        if ok && !p.trophies.contains_key(id) {
            out.push(id.to_string());
        }
    };
    chk("first_spark", !done.is_empty());
    chk("stars_25", stars >= 25);
    chk("stars_50", stars >= 50);
    chk("stars_100", stars >= 100);
    chk("shiny_5", three >= 5);
    chk("shiny_20", three >= 20);
    chk("self_starter", no_hint >= 5);
    chk("boss_1", bosses >= 1);
    chk("boss_5", bosses >= 5);
    chk("detective", debugs >= 3);
    chk("quiz_10", p.quiz_done.len() >= 10);
    chk("quiz_30", p.quiz_done.len() >= 30);
    chk("memory_5", reviews >= 5);
    chk("memory_25", reviews >= 25);
    chk("streak_3", p.best_streak >= 3);
    chk("streak_7", p.best_streak >= 7);
    chk("streak_30", p.best_streak >= 30);
    chk("projects_5", p.projects_done.len() >= 5);
    chk("projects_25", p.projects_done.len() >= 25);
    chk("parts_15", p.codex.len() >= 15);
    chk("parts_40", p.codex.len() >= 40);
    chk("concepts_10", p.skills().len() >= 10);
    for (wi, w) in camp.worlds.iter().enumerate() {
        let all = !camp.levels[wi].is_empty() && camp.levels[wi].iter().all(|l| p.completed(&l.id));
        chk(&format!("world:{}", w.id), all);
    }
    out
}

pub fn award(p: &mut Profile, ids: &[String], today: i64) {
    for id in ids {
        p.trophies.entry(id.clone()).or_insert(today);
    }
}
