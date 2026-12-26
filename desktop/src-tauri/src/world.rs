//! Everything that is trained and measured once, when the app starts.

use decision_simulator::{
    data::{self, CHECKS, CLASSES, Row, STAGES, Shares, most_likely},
    ensemble::{Ensemble, TREES},
    forest::RandomForest,
    knn::NearestNeighbors,
    metrics,
    rng::Rng,
    sim::generator::Generator,
    tree::{Counts, Params, majority},
};
use std::{sync::Arc, thread};

const NEIGHBORS: usize = 25;
const MADE_UP: usize = 3000;

/// How one model does on one set of eggs.
pub struct Score {
    pub name: &'static str,
    /// Accuracy with the first 4, 8, 12 and 16 scores known.
    pub accuracy: [f64; STAGES.len()],
    /// With every score known: `table[actual][predicted]`.
    pub confusion: [Counts; CLASSES.len()],
}

pub struct World {
    pub columns: Vec<String>,
    pub hatched: Vec<Row>,
    /// The average of every column over the hatched eggs.
    pub averages: Vec<f64>,
    pub train: Vec<Row>,
    pub test: Vec<Row>,
    /// Learned from the training eggs only.
    pub forest: RandomForest,
    pub judge: Arc<Ensemble>,
    /// Learned from every hatched egg, to work in the hatchery.
    pub model: Arc<Ensemble>,
    pub generator: Arc<Generator>,
    /// Test accuracy of each tree alone, and of the vote up to each tree.
    pub alone: Vec<f64>,
    pub together: Vec<f64>,
    pub real_scores: Vec<Score>,
    pub made_up_scores: Vec<Score>,
    /// Accuracy lost without each column, highest first.
    pub importance: Vec<(String, f64)>,
}

impl World {
    pub fn load() -> Self {
        let hatchery = data::parse(
            include_str!("../../../data/dragons/HatchedEggs.csv"),
            include_str!("../../../data/dragons/IncubatingEggs.csv"),
            include_str!("../../../data/dragons/EggInfo.csv"),
        )
        .expect("the eggs are part of the app");
        let hatched = hatchery.hatched;
        let (train, test) = data::split(hatched.clone(), &mut Rng::new(42));

        let (forest, judge, model) = thread::scope(|scope| {
            let forest = scope
                .spawn(|| RandomForest::fit(&train, TREES, &Params::STANDARD, &mut Rng::new(7)));
            let judge =
                scope.spawn(|| Ensemble::fit(&train, TREES, &Params::STANDARD, &mut Rng::new(8)));
            let model =
                scope.spawn(|| Ensemble::fit(&hatched, TREES, &Params::STANDARD, &mut Rng::new(9)));
            (
                forest.join().unwrap(),
                judge.join().unwrap(),
                model.join().unwrap(),
            )
        });

        let neighbors = NearestNeighbors::fit(&train, NEIGHBORS);
        // These come from the training eggs too, so the test eggs stay unseen.
        let rules = Generator::fit(&train);
        let mut rng = Rng::new(11);
        let made_up: Vec<Row> = (0..MADE_UP).map(|_| rules.egg(0.0, &mut rng)).collect();

        let mut importance: Vec<(String, f64)> = hatchery
            .columns
            .iter()
            .enumerate()
            .map(|(column, name)| {
                let predict = |egg: &[f64]| judge.predict(egg);
                let lost = metrics::importance(&test, column, predict, &mut rng);
                (name.clone(), lost)
            })
            .collect();
        importance.sort_by(|a, b| b.1.total_cmp(&a.1));

        let (alone, together) = growth(&forest, &test);
        World {
            columns: hatchery.columns,
            real_scores: compare(&judge, &neighbors, None, &test),
            made_up_scores: compare(&judge, &neighbors, Some(&rules), &made_up),
            generator: Arc::new(Generator::fit(&hatched)),
            forest,
            judge: Arc::new(judge),
            model: Arc::new(model),
            averages: data::averages(&hatched),
            hatched,
            train,
            test,
            alone,
            together,
            importance,
        }
    }
}

fn growth(forest: &RandomForest, eggs: &[Row]) -> (Vec<f64>, Vec<f64>) {
    let mut votes = vec![Counts::default(); eggs.len()];
    forest
        .trees
        .iter()
        .map(|tree| {
            let (mut alone, mut together) = (0, 0);
            for (votes, (egg, label)) in votes.iter_mut().zip(eggs) {
                let answer = tree.predict(egg);
                votes[answer] += 1;
                alone += usize::from(answer == *label);
                together += usize::from(majority(votes) == *label);
            }
            let share = |right: usize| right as f64 / eggs.len() as f64;
            (share(alone), share(together))
        })
        .unzip()
}

type Model<'a> = Box<dyn Fn(&[f64]) -> Shares + Sync + 'a>;

fn compare(
    judge: &Ensemble,
    neighbors: &NearestNeighbors,
    rules: Option<&Generator>,
    eggs: &[Row],
) -> Vec<Score> {
    let mut models: Vec<(&'static str, Model)> = vec![
        ("Always Thriving", Box::new(|_| [1.0, 0.0, 0.0])),
        ("Nearest neighbors", Box::new(|egg| neighbors.shares(egg))),
        ("Random forest", Box::new(|egg| judge.opinions(egg)[0])),
        (
            "Logistic regression",
            Box::new(|egg| judge.opinions(egg)[1]),
        ),
        ("Forest and logistic", Box::new(|egg| judge.shares(egg))),
    ];
    if let Some(rules) = rules {
        models.push(("The true rules", Box::new(|egg| rules.shares(egg))));
    }

    let stages = STAGES.map(|stage| {
        let mut eggs = eggs.to_vec();
        for (egg, _) in &mut eggs {
            egg[stage..CHECKS].fill(f64::NAN);
        }
        eggs
    });
    thread::scope(|scope| {
        let running: Vec<_> = models
            .iter()
            .map(|(name, shares)| {
                let stages = &stages;
                scope.spawn(move || {
                    let predict = |egg: &[f64]| most_likely(&shares(egg));
                    Score {
                        name,
                        accuracy: std::array::from_fn(|i| metrics::accuracy(&stages[i], predict)),
                        confusion: metrics::confusion(&stages[STAGES.len() - 1], predict),
                    }
                })
            })
            .collect();
        running.into_iter().map(|run| run.join().unwrap()).collect()
    })
}
