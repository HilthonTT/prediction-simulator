use crate::{
    data::{self, Row, Shares},
    forest::RandomForest,
    logistic::LogisticRegression,
    rng::Rng,
    tree::Params,
};

/// Trees in every forest, unless a test wants fewer.
pub const TREES: usize = 100;

/// The models for eggs that have had their first `checks` scores.
struct Stage {
    checks: usize,
    forest: RandomForest,
    logistic: LogisticRegression,
}

/// A random forest and a logistic regression for every checkup stage.
/// Both have an equal say, and an egg is only judged on scores its stage has.
pub struct Ensemble {
    averages: Vec<f64>,
    stages: [Stage; data::STAGES.len()],
}

impl Ensemble {
    pub fn fit(rows: &[Row], num_trees: usize, params: &Params, rng: &mut Rng) -> Self {
        let stages = data::STAGES.map(|checks| {
            let rows: Vec<Row> = rows
                .iter()
                .map(|(features, label)| (data::at_stage(features, checks), *label))
                .collect();
            Stage {
                checks,
                forest: RandomForest::fit(&rows, num_trees, params, rng),
                logistic: LogisticRegression::fit(&rows),
            }
        });

        Ensemble {
            averages: data::averages(rows),
            stages,
        }
    }

    /// Fills an egg's missing scores with the averages of the training eggs.
    pub fn filled(&self, features: &[f64]) -> Vec<f64> {
        let mut features = features.to_vec();
        data::prepare(&mut features, &self.averages);
        features
    }

    /// What the forest and the logistic regression each say. Missing scores may be NaN.
    pub fn opinions(&self, features: &[f64]) -> [Shares; 2] {
        let mut features = features.to_vec();
        let checks = data::prepare(&mut features, &self.averages);
        let features = data::at_stage(&features, checks);

        let stage = self.stages.iter().find(|stage| stage.checks == checks);
        let stage = stage.expect("every stage has its models");
        [
            stage.forest.shares(&features),
            stage.logistic.shares(&features),
        ]
    }

    /// How likely each class is, with an equal say for both models.
    pub fn shares(&self, features: &[f64]) -> Shares {
        let [forest, logistic] = self.opinions(features);
        std::array::from_fn(|class| (forest[class] + logistic[class]) / 2.0)
    }

    pub fn predict(&self, features: &[f64]) -> usize {
        data::most_likely(&self.shares(features))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_missing_scores() {
        // Every score and trait is the same number, and high eggs are of class 1.
        let rows: Vec<Row> = (0..40)
            .map(|i| {
                (
                    vec![(i % 4) as f64; data::CHECKS + 5],
                    usize::from(i % 4 > 1),
                )
            })
            .collect();
        let params = Params {
            max_depth: 3,
            min_leaf: 1,
            max_features: 5,
        };
        let model = Ensemble::fit(&rows, 10, &params, &mut Rng::new(1));

        for scores in [0, 4, 7, data::CHECKS] {
            for (value, class) in [(0.0, 0), (3.0, 1)] {
                let mut egg = vec![value; data::CHECKS + 5];
                egg[scores..data::CHECKS].fill(f64::NAN);
                assert_eq!(model.predict(&egg), class);
                let total: f64 = model.shares(&egg).iter().sum();
                assert!((total - 1.0).abs() < 1e-9);
            }
        }
    }
}
