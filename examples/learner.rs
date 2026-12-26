//! Shows how the learner gets better: cargo run --release --example learner
use decision_simulator::{
    data,
    ensemble::{Ensemble, TREES},
    rng::Rng,
    sim::{
        experiment::run_days,
        generator::Generator,
        hatchery::{Config, Policy, Simulation},
    },
    tree::Params,
};
use std::sync::Arc;

/// Many hatcheries, so luck matters less.
const HATCHERIES: u32 = 20;
const DAYS: f64 = 420.0;

fn main() {
    let rows = data::load("data/dragons").unwrap().hatched;
    let params = Params::STANDARD;
    let model = Arc::new(Ensemble::fit(&rows, TREES, &params, &mut Rng::new(9)));
    let generator = Arc::new(Generator::fit(&rows));

    for drift in [0.0, 1.0] {
        let run = |policy| -> Vec<Simulation> {
            let hatchery = |seed| {
                let config = Config {
                    seed,
                    drift,
                    policy,
                    retrain_every: if policy == Policy::Retrained { 30 } else { 0 },
                    ..Config::default()
                };
                let mut sim = Simulation::new(config, generator.clone(), model.clone(), &rows);
                run_days(&mut sim, DAYS);
                sim
            };
            (1..=HATCHERIES).map(hatchery).collect()
        };

        println!("\nScores move by {drift} in 100 days");
        println!("{:>11} {:>8} {:>8}", "eggs", "learner", "model");
        let sims = run(Policy::Learner);
        for from in [0, 100, 200, 500, 1000, 1500, 2000] {
            let share = |who: usize| {
                let guesses = sims
                    .iter()
                    .flat_map(|sim| &sim.totals.last_guesses[from..from + 100]);
                guesses.filter(|right| right[who]).count() as f64 / HATCHERIES as f64
            };
            println!(
                "{from:>4} - {:<4} {:>7.1}% {:>7.1}%",
                from + 100,
                share(0),
                share(1)
            );
        }

        for policy in [
            Policy::Random,
            Policy::Model,
            Policy::Retrained,
            Policy::Learner,
            Policy::Perfect,
        ] {
            let saved: usize = run(policy).iter().map(|sim| sim.totals.saved).sum();
            println!(
                "{:<18} {:>4} eggs saved",
                policy.name(),
                saved / HATCHERIES as usize
            );
        }
    }
}
