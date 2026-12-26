//! Repeats a comparison while two made-up settings change, to see where its answer holds.

use super::{
    experiment::{Estimate, Outcome, Plan, Progress},
    generator::Generator,
    hatchery::{Config, Policy},
};
use crate::{data::Row, ensemble::Ensemble};
use std::sync::Arc;

pub struct Sweep {
    /// What stays the same. Its care effect and drift are replaced.
    pub plan: Plan,
    pub care: Vec<f64>,
    pub drift: Vec<f64>,
}

/// One comparison of all rules, with one value for each setting.
pub struct Cell {
    pub care: f64,
    pub drift: f64,
    pub outcomes: Vec<Outcome>,
}

impl Sweep {
    /// How many times the hatchery will run.
    pub fn runs(&self) -> usize {
        self.care.len() * self.drift.len() * self.plan.runs()
    }

    /// Tries every care effect with every drift. None if it was stopped.
    pub fn run(
        &self,
        generator: &Arc<Generator>,
        model: &Arc<Ensemble>,
        lessons: &[Row],
        progress: &Progress,
    ) -> Option<Vec<Cell>> {
        let mut cells = Vec::new();
        for &care in &self.care {
            for &drift in &self.drift {
                let plan = Plan {
                    config: Config {
                        care_effect: care,
                        drift,
                        ..self.plan.config.clone()
                    },
                    ..self.plan.clone()
                };
                cells.push(Cell {
                    care,
                    drift,
                    outcomes: plan.run(generator, model, lessons, progress)?,
                });
            }
        }
        Some(cells)
    }
}

impl Cell {
    /// The rule that gains the most, then every rule that may be just as good.
    /// Leaves out perfect knowledge, as nobody has that.
    pub fn winners(&self) -> Vec<&Outcome> {
        let mut rules: Vec<&Outcome> = self
            .outcomes
            .iter()
            .filter(|outcome| outcome.policy != Policy::Perfect)
            .collect();
        rules.sort_by(|a, b| b.gain.average.total_cmp(&a.gain.average));
        let best = rules[0];
        rules.retain(|rule| {
            // Both met the same eggs, so compare them run by run.
            let pairs = best.gains.iter().zip(&rule.gains);
            let lead = Estimate::of(&pairs.map(|(a, b)| a - b).collect::<Vec<_>>());
            lead.average <= lead.margin
        });
        rules
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data, rng::Rng, tree::Params};

    #[test]
    fn nests_only_pay_off_when_care_works() {
        let rows = data::load("data/dragons").unwrap().hatched;
        let model = Ensemble::fit(&rows, 30, &Params::STANDARD, &mut Rng::new(7));
        let sweep = Sweep {
            plan: Plan {
                config: Config::default(),
                nests: vec![10],
                repeats: 4,
                days: 120,
            },
            care: vec![0.0, 1.0],
            drift: vec![0.0],
        };
        let generator = Arc::new(Generator::fit(&rows));
        let progress = Progress::default();
        let cells = sweep.run(&generator, &Arc::new(model), &rows, &progress);
        let cells = cells.unwrap();

        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0].winners()[0].policy, Policy::Nobody);
        let good_care = cells[1].winners();
        assert!(good_care.iter().all(|rule| rule.policy != Policy::Nobody));
        assert!(good_care.iter().all(|rule| rule.policy != Policy::Random));
    }
}
