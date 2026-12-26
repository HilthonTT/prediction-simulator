//! Tries many care effects and drifts, and prints which rule gains the most.

use crate::{
    cli::{self, Args},
    simulate,
};
use decision_simulator::{
    data::Hatchery,
    ensemble::Ensemble,
    rng::Rng,
    sim::{
        experiment::Progress,
        generator::Generator,
        sweep::{Cell, Sweep},
    },
    tree::Params,
};
use std::{
    error::Error,
    fs,
    sync::{Arc, atomic::Ordering},
    thread,
    time::Duration,
};

const FILE: &str = "output/sweep.csv";

/// Reads the options. The ones that do not change are the same as for simulate.
pub fn plan(args: &mut Args) -> Result<Sweep, String> {
    let care = list(args, "care", "10,30,50,70,90", 0.0, 100.0)?;
    let drift = list(args, "drift", "0,0.5,1", -5.0, 5.0)?;
    let nests = args.number("nests", 10, 1..=40)?;
    // Scores need time to change.
    let days = args.number("days", 300, 20..=1000)?;
    let mut plan = simulate::plan(args)?;
    plan.nests = vec![nests];
    plan.days = days;
    Ok(Sweep {
        plan,
        care: care.iter().map(|percent| percent / 100.0).collect(),
        drift,
    })
}

fn list(args: &mut Args, name: &str, usual: &str, low: f64, high: f64) -> Result<Vec<f64>, String> {
    let text = args.take(name).unwrap_or(usual.to_owned());
    let label = format!("every number in --{name}");
    text.split(',')
        .map(|value| cli::number(&label, value, low..=high))
        .collect()
}

pub fn run(
    hatchery: &Hatchery,
    num_trees: usize,
    params: &Params,
    sweep: &Sweep,
) -> Result<(), Box<dyn Error>> {
    let total = sweep.runs();
    println!(
        "{total} simulated hatcheries of {} days, with {} warm nests. Can take minutes.\n",
        sweep.plan.days, sweep.plan.nests[0]
    );

    let generator = Arc::new(Generator::fit(&hatchery.hatched));
    let model = Ensemble::fit(&hatchery.hatched, num_trees, params, &mut Rng::new(7));
    let progress = Progress::default();
    let cells = thread::scope(|scope| {
        scope.spawn(|| {
            let done = || progress.done.load(Ordering::Relaxed);
            while done() < total {
                cli::progress(done(), total);
                thread::sleep(Duration::from_millis(100));
            }
            cli::progress(total, total);
        });
        sweep
            .run(&generator, &Arc::new(model), &hatchery.hatched, &progress)
            .expect("nothing stops this run")
    });

    print!("{:<8}", "care");
    for drift in &sweep.drift {
        print!("{:<26}", format!("drift {drift}"));
    }
    println!();
    for row in cells.chunks(sweep.drift.len()) {
        print!("{:<8}", format!("{:.0}%", 100.0 * row[0].care));
        for cell in row {
            let winners = cell.winners();
            let tie = if winners.len() > 1 { " ~" } else { "" };
            let best = winners[0];
            let text = format!("{}{tie} {:.1}", best.policy.name(), best.gain.average);
            print!("{text:<26}");
        }
        println!();
    }
    println!("\nThe rule that gains the most, and its coins a day on top of having no warm nests.");
    println!("~ means that another rule may be just as good.");

    fs::create_dir_all("output")?;
    fs::write(FILE, csv(&cells))?;
    println!("Saved every rule to {FILE}");
    Ok(())
}

fn csv(cells: &[Cell]) -> String {
    let mut csv = String::from("care,drift,rule,gain,gain_margin,saved,saved_margin,best\n");
    for cell in cells {
        let winners = cell.winners();
        for rule in &cell.outcomes {
            let best = match winners.iter().position(|w| w.policy == rule.policy) {
                Some(0) => "yes",
                Some(_) => "maybe",
                None => "no",
            };
            csv += &format!(
                "{:.2},{},{},{:.2},{:.2},{:.2},{:.2},{best}\n",
                cell.care,
                cell.drift,
                rule.policy.name(),
                rule.gain.average,
                rule.gain.margin,
                rule.saved.average,
                rule.saved.margin,
            );
        }
    }
    csv
}
