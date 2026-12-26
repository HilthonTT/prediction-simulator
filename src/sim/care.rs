//! What a warm nest seems to do, learned from the eggs that had one.

use crate::{
    data::{FRAIL, Shares, THRIVING},
    rng::Rng,
};

/// Care effects that are told apart, from 0 to 1.
const STEPS: usize = 41;

/// How likely every care effect is, after the eggs so far.
///
/// Nobody sees if a nest saved an egg: one that thrives may never have needed help. But the model
/// said how likely that was, so every egg makes some care effects a bit more likely than others.
#[derive(Clone)]
pub struct Belief {
    /// The chance of each effect. They add up to 1.
    chances: [f64; STEPS],
    /// Eggs it has learned from.
    pub eggs: usize,
}

impl Default for Belief {
    /// Knows nothing: every effect is equally likely.
    fn default() -> Self {
        Belief {
            chances: [1.0 / STEPS as f64; STEPS],
            eggs: 0,
        }
    }
}

fn effect(step: usize) -> f64 {
    step as f64 / (STEPS - 1) as f64
}

impl Belief {
    /// Bayes' rule for one egg. `shares` is what the model expected without a nest, and `warmth`
    /// how much of the full care it got, from 0 to 1.
    pub fn learn(&mut self, shares: &Shares, warmth: f64, outcome: usize) {
        let mut chances = self.chances;
        for (step, chance) in chances.iter_mut().enumerate() {
            let saved = shares[FRAIL] * effect(step) * warmth;
            *chance *= match outcome {
                THRIVING => shares[THRIVING] + saved,
                FRAIL => shares[FRAIL] - saved,
                _ => return, // care does nothing for a dormant egg, so it says nothing
            };
        }
        let sum: f64 = chances.iter().sum();
        if sum > 0.0 {
            self.chances = chances.map(|chance| chance / sum);
            self.eggs += 1;
        }
    }

    pub fn average(&self) -> f64 {
        let parts = self.chances.iter().enumerate();
        parts.map(|(step, chance)| effect(step) * chance).sum()
    }

    /// The real effect is in here with a chance of 90%.
    pub fn range(&self) -> (f64, f64) {
        (self.below(0.05), self.below(0.95))
    }

    /// A random effect, likely ones more often. The less it knows, the more these vary.
    pub fn draw(&self, rng: &mut Rng) -> f64 {
        self.below(rng.unit())
    }

    /// The effect that has this much of the chance at or below it.
    fn below(&self, part: f64) -> f64 {
        let mut sum = 0.0;
        let step = self.chances.iter().position(|chance| {
            sum += chance;
            sum > part
        });
        effect(step.unwrap_or(STEPS - 1))
    }
}

/// The chance that an egg was frail, now that it thrives after care that saves `saved` of those.
pub fn was_frail(shares: &Shares, saved: f64) -> f64 {
    let rescued = shares[FRAIL] * saved;
    rescued / (shares[THRIVING] + rescued).max(1e-9)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_effect_without_seeing_who_was_saved() {
        let mut rng = Rng::new(4);
        let mut belief = Belief::default();
        let (low, high) = belief.range();
        assert!(high - low > 0.85);
        for _ in 0..2000 {
            let frail = 0.3 + 0.6 * rng.unit();
            let shares = [1.0 - frail, frail, 0.0];
            let saved = rng.unit() < 0.6;
            let outcome = if rng.unit() < frail && !saved {
                FRAIL
            } else {
                THRIVING
            };
            belief.learn(&shares, 1.0, outcome);
        }
        let (low, high) = belief.range();
        assert!((belief.average() - 0.6).abs() < 0.06);
        assert!(low <= 0.6 && 0.6 <= high && high - low < 0.15);
    }

    #[test]
    fn dormant_eggs_say_nothing_about_care() {
        let mut belief = Belief::default();
        belief.learn(&[0.2, 0.3, 0.5], 1.0, 2);
        assert_eq!(belief.eggs, 0);
        assert!((belief.average() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_thriving_egg_was_only_frail_if_care_could_save_it() {
        assert_eq!(was_frail(&[0.5, 0.5, 0.0], 0.0), 0.0);
        assert_eq!(was_frail(&[0.5, 0.5, 0.0], 1.0), 0.5);
        assert_eq!(was_frail(&[0.0, 0.0, 1.0], 1.0), 0.0);
    }
}
