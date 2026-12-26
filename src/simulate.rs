//! Compares ways to hand out warm nests, and prints how they did.

use crate::cli::{self, Args};
use decision_simulator::{
    data::Hatchery,
    ensemble::Ensemble,
    rng::Rng,
    sim::{
        experiment::{Plan, Progress},
        generator::Generator,
        hatchery::{Config, WarmLessons},
    },
    tree::Params,
};
use std::{
    sync::{Arc, atomic::Ordering},
    thread,
    time::Duration,
};

/// Reads the options that change the hatchery itself. Its rule, nests and seed stay the usual ones.
pub fn config(args: &mut Args) -> Result<Config, String> {
    let usual = Config::default();
    let care = args.number("care", 100.0 * usual.care_effect, 0.0..=100.0)?;
    let spread = args.number("spread", 100.0 * usual.care_spread, 0.0..=100.0)?;
    let lessons = WarmLessons::ALL.map(|lessons| (lessons.name(), lessons));
    Ok(Config {
        eggs_a_day: args.number("eggs", usual.eggs_a_day, 0.5..=20.0)?,
        care_effect: care / 100.0,
        care_spread: spread / 100.0,
        drift: args.number("drift", usual.drift, -5.0..=5.0)?,
        retrain_every: args.number("retrain", 30, 5..=1000)?,
        window: args.number("window", usual.window, 100..=1600)?,
        warm_lessons: args.choice("warm-lessons", usual.warm_lessons, &lessons)?,
        ..usual
    })
}

/// Reads the options.
pub fn plan(args: &mut Args) -> Result<Plan, String> {
    let nests = args.take("nests").unwrap_or("5,10,20".to_owned());
    let nests: Result<_, _> = nests
        .split(',')
        .map(|count| cli::number("every number in --nests", count, 0..=40))
        .collect();
    Ok(Plan {
        nests: nests?,
        // Shorter runs end before enough eggs hatch.
        days: args.number("days", 120, 20..=1000)?,
        repeats: args.number("runs", 20, 1..=500)?,
        config: config(args)?,
    })
}

pub fn run(hatchery: &Hatchery, num_trees: usize, params: &Params, plan: Plan) {
    println!(
        "{} simulated hatcheries of {} days. Takes a moment.",
        plan.runs(),
        plan.days
    );

    let generator = Arc::new(Generator::fit(&hatchery.hatched));
    let model = Ensemble::fit(&hatchery.hatched, num_trees, params, &mut Rng::new(7));
    let progress = Progress::default();
    let outcomes = thread::scope(|scope| {
        scope.spawn(|| {
            let done = || progress.done.load(Ordering::Relaxed);
            while done() < plan.runs() {
                cli::progress(done(), plan.runs());
                thread::sleep(Duration::from_millis(100));
            }
            cli::progress(plan.runs(), plan.runs());
        });
        plan.run(&generator, &Arc::new(model), &hatchery.hatched, &progress)
            .expect("nothing stops this run")
    });

    for (i, outcome) in outcomes.iter().enumerate() {
        if i == 0 || outcomes[i - 1].nests != outcome.nests {
            println!(
                "\n{:<20}{:>16}{:>18}{:>16}",
                format!("{} warm nests", outcome.nests),
                "saved per 100",
                "gain a day",
                "nests on frail"
            );
        }
        println!(
            "{:<20}{:>9.1} ±{:>5.1}{:>11.1} ±{:>5.1}{:>15.0}%",
            outcome.policy.name(),
            outcome.saved.average,
            outcome.saved.margin,
            outcome.gain.average,
            outcome.gain.margin,
            100.0 * outcome.well_used.average,
        );
    }
    println!("\nGain is the money a day on top of having no warm nests, for the same eggs.");
    println!(
        "Assumes a warm nest saves up to {:.0}% of frail eggs. The data cannot confirm that.",
        100.0 * plan.config.care_effect
    );
    if plan.config.care_spread > 0.0 {
        println!(
            "Care works {:.0} points better for imprinted eggs than for eggs without a nest bond.",
            100.0 * plan.config.care_spread
        );
    }
}
