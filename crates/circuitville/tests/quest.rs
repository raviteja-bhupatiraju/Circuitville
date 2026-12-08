//! Every hand-authored level must be winnable: run its reference solution through the simulator and check the stars.

use circuitville::model::Circuit;
use circuitville::profile::Profiles;
use circuitville::quest::{campaign, QuestRun};
use circuitville::sim::{shared, RunState, SimHw};
use std::time::{Duration, Instant};

#[test]
fn campaign_is_well_formed() {
    let c = campaign();
    assert!(c.worlds.len() >= 3, "worlds: {}", c.worlds.len());
    let mut ids = std::collections::HashSet::new();
    for (wi, w) in c.worlds.iter().enumerate() {
        assert!(!c.levels[wi].is_empty(), "{} has levels", w.id);
        for l in &c.levels[wi] {
            assert!(ids.insert(l.id.clone()), "duplicate level id {}", l.id);
            assert_eq!(l.world, w.id);
            assert!(!l.goals.is_empty() && !l.tutorial.is_empty() && !l.briefing.is_empty(), "{} needs goals, tutorial, briefing", l.id);
            for r in &l.requires {
                assert!(c.find(r).is_some(), "{} requires unknown {r}", l.id);
            }
            assert!(l.kind != "predict" || l.predict.is_some(), "{}", l.id);
        }
    }
}

fn play_solution(id: &str) -> (u32, bool) {
    let level = campaign().find(id).unwrap();
    let arc = shared();
    let mut run = {
        let mut s = arc.lock().unwrap();
        QuestRun::start(level, &mut s)
    };
    let sol = &level.solution;
    let speed = 20.0;
    {
        let mut s = arc.lock().unwrap();
        s.load_circuit(Circuit::from_project(&sol.circuit));
        if let Some(c) = &sol.code {
            s.code = c.clone();
        }
        s.clock.set_speed(speed);
        run.guess = sol.guess;
    }
    let code = arc.lock().unwrap().code.clone();
    // the script (scripted inputs) is set up first: a program that finishes instantly must not have its output wiped afterwards
    arc.lock().unwrap().start_script(&sol.script, level.start.pi);
    let handle = if level.start.pi {
        arc.lock().unwrap().begin_run();
        let a2 = arc.clone();
        Some(std::thread::spawn(move || {
            let mut hw = SimHw(a2.clone());
            let out = minipy::run_program(&code, "main.py", &mut hw);
            a2.lock().unwrap().end_run(RunState::Idle);
            matches!(out, minipy::RunOutcome::Error(_))
        }))
    } else {
        None
    };
    let end = Instant::now() + Duration::from_secs_f64(sol.seconds / speed + 2.5);
    while Instant::now() < end {
        {
            let mut s = arc.lock().unwrap();
            s.tick();
            run.update(&mut s);
        }
        if run.complete() && Instant::now() + Duration::from_millis(1) > end {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    arc.lock().unwrap().stop = true;
    let failed = handle.map(|h| h.join().unwrap_or(true)).unwrap_or(false);
    if run.outcome.is_none() {
        let s = arc.lock().unwrap();
        println!("   [{}] NOT WON goals {:?} console {:?} state {:?} problems {:?}", id, run.goal_done, s.console.iter().map(|l| l.text.clone()).collect::<Vec<_>>(), s.run_state, s.problems().iter().map(|p| p.message.clone()).collect::<Vec<_>>());
    }
    if let Some(o) = &run.outcome { println!("   [{}] time {:.2}s bonus {:?}", id, o.time_s, o.bonus_met); }
    (run.outcome.as_ref().map(|o| o.stars).unwrap_or(0), failed)
}

#[test]
fn every_level_solution_earns_its_stars() {
    let mut bad = vec![];
    for ls in campaign().levels.iter().filter(|ls| std::env::var("ONLY").map(|w| ls.iter().any(|l| l.id.starts_with(&w))).unwrap_or(true)) {
        for l in ls {
            let (stars, failed) = play_solution(&l.id);
            println!("{:22} wants {} got {} {}", l.id, l.solution.stars, stars, if failed { "(program error)" } else { "" });
            if stars < l.solution.stars || failed {
                bad.push(l.id.clone());
            }
        }
    }
    assert!(bad.is_empty(), "levels whose reference solution fails: {bad:?}");
}

#[test]
fn profiles_keep_separate_progress() {
    let dir = std::env::temp_dir().join(format!("circuitville-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Profiles::load(dir.clone());
    assert!(p.is_empty());
    p.create("Ada", [1, 2, 3]);
    p.active_mut().unwrap().record("w1-1-light-it", 2, 12.0, 3, 0);
    p.create("Ben", [4, 5, 6]);
    p.active_mut().unwrap().record("w1-1-light-it", 1, 30.0, 4, 1);
    p.save_all();
    let q = Profiles::load(dir.clone());
    assert_eq!(q.list.len(), 2);
    assert_eq!(q.list[0].quest["w1-1-light-it"].stars, 2);
    assert_eq!(q.list[1].quest["w1-1-light-it"].stars, 1);
    assert_eq!(q.active().unwrap().name, "Ben", "active profile is remembered");
    // better result is kept, worse one is not
    let mut a = q.list[0].clone();
    a.record("w1-1-light-it", 1, 5.0, 2, 0);
    assert_eq!(a.quest["w1-1-light-it"].stars, 2);
    let _ = std::fs::remove_dir_all(dir);
}
