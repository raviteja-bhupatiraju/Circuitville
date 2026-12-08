//! Cooperative scheduler: all waiting goes through `wait_loop`, which services background
//! tasks (blink / pulse / beep), polls inputs for edges and runs user callbacks.
use crate::interp::Interp;
use crate::value::*;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub vals: [f64; 3],
    pub dur: f64,
}

pub struct Task {
    pub id: u32,
    pub dev: Rc<Native>,
    pub seq: Vec<Step>,
    pub idx: usize,
    /// cycles still to run (None = forever)
    pub left: Option<u64>,
    pub deadline: f64,
    pub done: bool,
}

#[derive(Default)]
pub struct Sched {
    pub tasks: Vec<Task>,
    /// all live gpiozero devices (for input polling)
    pub devices: Vec<Rc<Native>>,
    pub events: VecDeque<(Value, Vec<Value>)>,
    pub in_callback: u32,
    pub next_task_id: u32,
}

const EPS: f64 = 1e-9;
const POLL_DT: f64 = 0.01;
const FAST_POLL_DT: f64 = 0.002;

impl<'h> Interp<'h> {
    /// One pass of background work: due tasks, input edges, callbacks.
    pub fn service(&mut self) -> R<()> {
        self.check_stop()?;
        self.run_tasks();
        self.poll_devices();
        self.poll_rpi();
        self.drain_events()
    }

    fn run_tasks(&mut self) {
        let now = self.hw.now();
        let mut i = 0;
        while i < self.sched.tasks.len() {
            let mut guard = 0;
            loop {
                let t = &mut self.sched.tasks[i];
                if t.done || t.deadline > now + EPS || guard > 10_000 {
                    break;
                }
                guard += 1;
                t.idx += 1;
                if t.idx >= t.seq.len() {
                    if let Some(l) = &mut t.left {
                        *l = l.saturating_sub(1);
                        if *l == 0 {
                            t.done = true;
                            break;
                        }
                    }
                    t.idx = 0;
                }
                let step = t.seq[t.idx];
                t.deadline += step.dur;
                let dev = t.dev.clone();
                self.gz_apply(&dev, step.vals);
            }
            i += 1;
        }
        self.sched.tasks.retain(|t| !t.done);
    }

    fn drain_events(&mut self) -> R<()> {
        if self.sched.in_callback > 0 {
            return Ok(());
        }
        while let Some((cb, args)) = self.sched.events.pop_front() {
            self.sched.in_callback += 1;
            let r = self.call_value(&cb, args, vec![]);
            self.sched.in_callback -= 1;
            r?;
        }
        Ok(())
    }

    pub fn start_task(&mut self, dev: &Rc<Native>, seq: Vec<Step>, cycles: Option<u64>) -> u32 {
        self.cancel_tasks(dev.id);
        let id = self.sched.next_task_id;
        self.sched.next_task_id += 1;
        let seq: Vec<Step> = seq
            .into_iter()
            .map(|s| Step {
                vals: s.vals,
                dur: s.dur.max(0.001),
            })
            .collect();
        if seq.is_empty() {
            return id;
        }
        let first = seq[0];
        let now = self.hw.now();
        self.sched.tasks.push(Task {
            id,
            dev: dev.clone(),
            seq,
            idx: 0,
            left: cycles,
            deadline: now + first.dur,
            done: false,
        });
        self.gz_apply(dev, first.vals);
        id
    }

    pub fn cancel_tasks(&mut self, dev_id: u32) {
        self.sched.tasks.retain(|t| t.dev.id != dev_id);
    }

    pub fn task_active(&self, id: u32) -> bool {
        self.sched.tasks.iter().any(|t| t.id == id && !t.done)
    }

    pub fn has_background_work(&self) -> bool {
        !self.sched.tasks.is_empty() || self.gz_has_callbacks() || self.rpi_has_callbacks()
    }

    fn next_wakeup(&self) -> f64 {
        let mut t = f64::INFINITY;
        for task in &self.sched.tasks {
            t = t.min(task.deadline);
        }
        t.min(self.gz_next_deadline())
    }

    /// Block (in simulated time) until `cond` is true or `deadline` passes.
    /// Returns Ok(true) if the condition was met, Ok(false) on timeout.
    pub fn wait_loop(
        &mut self,
        deadline: Option<f64>,
        poll: bool,
        cond: &mut dyn FnMut(&mut Interp<'h>) -> R<bool>,
    ) -> R<bool> {
        loop {
            self.service()?;
            if cond(self)? {
                return Ok(true);
            }
            let now = self.hw.now();
            if let Some(t) = deadline {
                if now >= t - EPS {
                    return Ok(false);
                }
            }
            let mut dt = f64::INFINITY;
            if let Some(t) = deadline {
                dt = t - now;
            }
            dt = dt.min(self.next_wakeup() - now);
            if poll || self.gz_needs_poll() || self.rpi_needs_poll() {
                dt = dt.min(if self.gz_needs_fast_poll() {
                    FAST_POLL_DT
                } else {
                    POLL_DT
                });
            }
            if !dt.is_finite() {
                dt = 0.05;
            }
            dt = dt.max(1e-6);
            if !self.pause(dt) {
                self.raise_stop()?;
                return Ok(false);
            }
        }
    }

    pub fn sleep_secs(&mut self, secs: f64) -> R<()> {
        self.check_stop()?;
        let target = self.hw.now() + secs;
        self.wait_loop(Some(target), false, &mut |_| Ok(false))?;
        Ok(())
    }

    /// After the main script ends: keep servicing while callbacks / background tasks exist.
    pub fn keep_alive(&mut self) -> R<()> {
        while self.has_background_work() {
            self.wait_loop(None, true, &mut |it| Ok(!it.has_background_work()))?;
        }
        Ok(())
    }

    pub fn pause_forever(&mut self) -> R<()> {
        self.wait_loop(None, true, &mut |_| Ok(false))?;
        Ok(())
    }
}
