//! Runs many hatcheries to see which rule for handing out nests works best.

use crate::{
    hatchery::{Settings, policy_name},
    world::World,
};
use decision_simulator::sim::experiment::{self, Estimate, Plan};
use serde::Serialize;
use std::sync::{Arc, Mutex, atomic::Ordering};

const NESTS: [usize; 6] = [2, 5, 10, 15, 20, 30];

/// How one rule did with one number of nests. Every pair is an average and its margin.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    policy: &'static str,
    nests: usize,
    profit: (f64, f64),
    gain: (f64, f64),
    saved: (f64, f64),
    well_used: (f64, f64),
}

#[derive(Serialize, Default)]
pub struct Progress {
    done: usize,
    total: usize,
}

struct Running {
    total: usize,
    progress: Arc<experiment::Progress>,
}

#[derive(Default)]
pub struct Comparison(Mutex<Option<Running>>);

impl Comparison {
    /// None if it was stopped. Starting a new one stops the old one.
    /// Asks for the world late, as that can take a moment and it should be possible to stop by then.
    pub fn run<'a>(
        &self,
        world: impl FnOnce() -> &'a World,
        settings: &Settings,
        repeats: usize,
        days: usize,
    ) -> Option<Vec<Rule>> {
        let plan = Plan {
            config: settings.config(),
            nests: NESTS.to_vec(),
            repeats: repeats.clamp(2, 200),
            days: days.clamp(20, 1000),
        };
        let progress = Arc::new(experiment::Progress::default());
        let new = Running {
            total: plan.runs(),
            progress: progress.clone(),
        };
        if let Some(old) = self.0.lock().unwrap().replace(new) {
            old.progress.stop.store(true, Ordering::Relaxed);
        }

        let world = world();
        let outcomes = plan.run(&world.generator, &world.model, &world.hatched, &progress)?;
        let pair = |estimate: Estimate| (estimate.average, estimate.margin);
        let rules = outcomes.into_iter().map(|outcome| Rule {
            policy: policy_name(outcome.policy),
            nests: outcome.nests,
            profit: pair(outcome.profit),
            gain: pair(outcome.gain),
            saved: pair(outcome.saved),
            well_used: pair(outcome.well_used),
        });
        Some(rules.collect())
    }

    pub fn progress(&self) -> Progress {
        let running = self.0.lock().unwrap();
        running
            .as_ref()
            .map_or(Progress::default(), |running| Progress {
                done: running.progress.done.load(Ordering::Relaxed),
                total: running.total,
            })
    }

    pub fn stop(&self) {
        if let Some(running) = &*self.0.lock().unwrap() {
            running.progress.stop.store(true, Ordering::Relaxed);
        }
    }
}
