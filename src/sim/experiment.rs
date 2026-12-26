//! Runs the hatchery many times to compare policies on the same eggs.

use super::{
    generator::Generator,
    hatchery::{Config, Policy, Simulation},
};
use crate::{
    data::Row,
    ensemble::{Ensemble, TREES},
    rng::Rng,
    tree::Params,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

/// Days between two trainings of the retrained model, if the config does not say.
const RETRAIN_EVERY: usize = 30;

/// Runs a hatchery, and trains its model again whenever that is due.
pub fn run_days(sim: &mut Simulation, days: f64) {
    sim.advance_to(days);
    while let Some(lessons) = sim.lessons() {
        let mut rng = Rng::new(3);
        let model = Ensemble::fit(&lessons, TREES, &Params::STANDARD, &mut rng);
        sim.trained(Arc::new(model));
        sim.advance_to(days);
    }
}

#[derive(Clone)]
pub struct Plan {
    /// Everything the policies share. Its policy, nests and seed are replaced.
    pub config: Config,
    pub nests: Vec<usize>,
    pub repeats: usize,
    pub days: usize,
}

/// An average, and how far the real one could be from it (95% sure).
#[derive(Clone, Copy, Debug, Default)]
pub struct Estimate {
    pub average: f64,
    pub margin: f64,
}

impl Estimate {
    pub fn of(values: &[f64]) -> Self {
        let count = values.len() as f64;
        let average = values.iter().sum::<f64>() / count;
        let squares: f64 = values.iter().map(|value| (value - average).powi(2)).sum();
        let margin = if values.len() > 1 {
            1.96 * (squares / (count - 1.0) / count).sqrt()
        } else {
            0.0
        };
        Estimate { average, margin }
    }
}

/// How one policy did with one number of nests.
#[derive(Clone)]
pub struct Outcome {
    pub policy: Policy,
    pub nests: usize,
    /// Money earned a day.
    pub profit: Estimate,
    /// Profit a day on top of having no warm nests, for the same eggs.
    pub gain: Estimate,
    /// The gain of every run. The same place in another rule's list had the same eggs.
    pub gains: Vec<f64>,
    /// Eggs saved out of 100 hatched.
    pub saved: Estimate,
    /// Share of the nests that went to eggs that were really frail.
    pub well_used: Estimate,
}

#[derive(Default)]
pub struct Progress {
    pub done: AtomicUsize,
    pub stop: AtomicBool,
}

impl Plan {
    /// How many times the hatchery will run.
    pub fn runs(&self) -> usize {
        self.nests.len() * Policy::ALL.len() * self.repeats
    }

    /// Runs everything on all processor cores. None if it was stopped.
    pub fn run(
        &self,
        generator: &Arc<Generator>,
        model: &Arc<Ensemble>,
        lessons: &[Row],
        progress: &Progress,
    ) -> Option<Vec<Outcome>> {
        let results: Mutex<Vec<Option<[f64; 3]>>> = Mutex::new(vec![None; self.runs()]);
        let next = AtomicUsize::new(0);
        let workers = thread::available_parallelism().map_or(4, |n| n.get());

        thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        let run = next.fetch_add(1, Ordering::Relaxed);
                        if run >= self.runs() || progress.stop.load(Ordering::Relaxed) {
                            return;
                        }
                        let result = self.run_once(run, generator, model, lessons);
                        results.lock().unwrap()[run] = Some(result);
                        progress.done.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });

        let results: Option<Vec<[f64; 3]>> = results.into_inner().unwrap().into_iter().collect();
        Some(self.summarize(&results?))
    }

    /// Every run has its own policy, number of nests and seed.
    fn run_once(
        &self,
        run: usize,
        generator: &Arc<Generator>,
        model: &Arc<Ensemble>,
        lessons: &[Row],
    ) -> [f64; 3] {
        let group = run / self.repeats;
        let policy = Policy::ALL[group % Policy::ALL.len()];
        let retrain_every = match (policy, self.config.retrain_every) {
            (Policy::Retrained, 0) => RETRAIN_EVERY,
            (Policy::Retrained, days) => days,
            _ => 0,
        };
        let config = Config {
            policy,
            nests: self.nests[group / Policy::ALL.len()],
            seed: 1000 + (run % self.repeats) as u32,
            retrain_every,
            ..self.config.clone()
        };
        let mut sim = Simulation::new(config, generator.clone(), model.clone(), lessons);
        let start = sim.money;
        run_days(&mut sim, self.days as f64);

        let hatched: usize = sim.totals.hatched.iter().sum();
        [
            (sim.money - start) / self.days as f64,
            100.0 * sim.totals.saved as f64 / hatched.max(1) as f64,
            sim.totals.warmed_frail as f64 / sim.totals.warmed.max(1) as f64,
        ]
    }

    fn summarize(&self, results: &[[f64; 3]]) -> Vec<Outcome> {
        let groups: Vec<&[[f64; 3]]> = results.chunks(self.repeats).collect();
        groups
            .iter()
            .enumerate()
            .map(|(group, runs)| {
                // Policy::ALL starts with no nests at all.
                let without = groups[group - group % Policy::ALL.len()];
                let column =
                    |i: usize| Estimate::of(&runs.iter().map(|r| r[i]).collect::<Vec<_>>());
                let gains: Vec<f64> = runs.iter().zip(without).map(|(a, b)| a[0] - b[0]).collect();
                Outcome {
                    policy: Policy::ALL[group % Policy::ALL.len()],
                    nests: self.nests[group / Policy::ALL.len()],
                    profit: column(0),
                    gain: Estimate::of(&gains),
                    gains,
                    saved: column(1),
                    well_used: column(2),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;

    #[test]
    fn training_again_helps_when_scores_change() {
        let rows = data::load("data/dragons").unwrap().hatched;
        let params = Params::STANDARD;
        let model = Arc::new(Ensemble::fit(&rows, 30, &params, &mut Rng::new(7)));
        let generator = Arc::new(Generator::fit(&rows));
        let saved = |policy, retrain_every| {
            let config = Config {
                policy,
                retrain_every,
                drift: 1.0,
                ..Config::default()
            };
            let mut sim = Simulation::new(config, generator.clone(), model.clone(), &rows);
            run_days(&mut sim, 300.0);
            assert_eq!(sim.now, 300.0);
            sim.totals.saved
        };
        assert!(saved(Policy::Retrained, 30) > saved(Policy::Model, 0));
    }

    #[test]
    fn margin_shrinks_with_more_values() {
        let few = Estimate::of(&[1.0, 3.0]);
        let many = Estimate::of(&[1.0, 3.0].repeat(50));
        assert_eq!((few.average, many.average), (2.0, 2.0));
        assert!(many.margin < few.margin / 5.0);
    }
}
