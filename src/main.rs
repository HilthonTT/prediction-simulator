mod cli;
mod log;
mod simulate;
mod sweep;
mod tui;
mod why;

use cli::Args;
use data::{CLASSES, Hatchery};
use decision_simulator::{data, ensemble, evaluate, forest, metrics, rng, sim, tree};
use ensemble::{Ensemble, TREES};
use forest::RandomForest;
use rng::Rng;
use sim::generator::Generator;
use std::{env, error::Error, fs, process::ExitCode};
use tree::Params;

const PARAMS: Params = Params::STANDARD;

fn main() -> ExitCode {
    cli::stop_quietly();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            eprintln!("Use 'help' to see what is possible.");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = Args::parse(env::args().skip(1))?;
    if args.command == "help" {
        println!("{}", cli::HELP);
        return Ok(());
    }

    // Find mistakes before the slow work starts.
    let folder = args.take("data").unwrap_or("data/dragons".to_owned());
    let plan = match args.command.as_str() {
        "simulate" => Some(simulate::plan(&mut args)?),
        _ => None,
    };
    let sweep = match args.command.as_str() {
        "sweep" => Some(sweep::plan(&mut args)?),
        _ => None,
    };
    let story = match args.command.as_str() {
        "log" => Some(log::plan(&mut args)?),
        _ => None,
    };
    let live = match args.command.as_str() {
        "watch" => Some(log::hatchery(&mut args)?),
        _ => None,
    };
    args.done(if args.command == "why" { usize::MAX } else { 0 })?;
    let hatchery = data::load(&folder).map_err(|error| {
        format!("{error}\nStart it in the project folder, or point to the eggs with --data.")
    })?;

    match args.command.as_str() {
        "why" => {
            let (id, changes) = why::parse(&hatchery, &args.words)?;
            why::run(&hatchery, &final_model(&hatchery), &id, &changes);
            Ok(())
        }
        "simulate" => {
            simulate::run(&hatchery, TREES, &PARAMS, plan.expect("made above"));
            Ok(())
        }
        "sweep" => sweep::run(&hatchery, TREES, &PARAMS, &sweep.expect("made above")),
        "log" => log::run(&hatchery, TREES, &PARAMS, &story.expect("made above")),
        "evaluate" => {
            evaluate::run(&hatchery, TREES, &PARAMS, cli::progress);
            Ok(())
        }
        "watch" => {
            let (train, test) = split(&hatchery);
            let forest = RandomForest::fit(&train, TREES, &PARAMS, &mut Rng::new(7));
            let live = tui::LiveHatchery::new(
                Generator::fit(&hatchery.hatched),
                final_model(&hatchery),
                hatchery.hatched.clone(),
                live.expect("made above"),
            );
            tui::watch(&forest, &hatchery.columns, &test, live)
        }
        _ => predict(&hatchery),
    }
}

fn split(hatchery: &Hatchery) -> (Vec<data::Row>, Vec<data::Row>) {
    data::split(hatchery.hatched.clone(), &mut Rng::new(42))
}

/// The real predictions do not need a test, so they learn from all hatched eggs.
fn final_model(hatchery: &Hatchery) -> Ensemble {
    Ensemble::fit(&hatchery.hatched, TREES, &PARAMS, &mut Rng::new(9))
}

fn predict(hatchery: &Hatchery) -> Result<(), Box<dyn Error>> {
    let (train, test) = split(hatchery);
    let mut rng = Rng::new(7);
    let forest = RandomForest::fit(&train, TREES, &PARAMS, &mut rng);
    let model = Ensemble::fit(&train, TREES, &PARAMS, &mut rng);
    let predict = |features: &[f64]| model.predict(features);
    let test_with_gaps = data::with_gaps(&test, &hatchery.incubating);

    println!("Accuracy on test eggs");
    for (name, accuracy) in [
        (
            "Forest alone",
            metrics::accuracy(&test, |f| forest.predict(f)),
        ),
        (
            "With logistic regression",
            metrics::accuracy(&test, predict),
        ),
        (
            "Same, scores missing",
            metrics::accuracy(&test_with_gaps, predict),
        ),
    ] {
        println!("{name:<26}{:>5.1}%", 100.0 * accuracy);
    }

    println!(
        "\n{:<16}{:>10}{:>10}{:>10}",
        "really, called", CLASSES[0], CLASSES[1], CLASSES[2]
    );
    for (name, row) in CLASSES.iter().zip(metrics::confusion(&test, predict)) {
        println!("{name:<16}{:>10}{:>10}{:>10}", row[0], row[1], row[2]);
    }

    let mut ranked: Vec<(&String, f64)> = hatchery
        .columns
        .iter()
        .enumerate()
        .map(|(i, name)| (name, metrics::importance(&test, i, predict, &mut rng)))
        .collect();

    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("\nAccuracy lost without each column, top 5");
    for (name, lost) in &ranked[..5] {
        println!("{name:<20}{:>5.1} points", 100.0 * lost);
    }

    let model = final_model(hatchery);

    let mut csv = String::from("EggID,Prediction,SharePercent\n");
    for (id, features) in &hatchery.incubating {
        let class = model.predict(features);
        let share = 100.0 * model.shares(features)[class];
        csv += &format!("{id},{},{share:.0}\n", CLASSES[class]);
    }

    fs::create_dir_all("output")?;
    fs::write("output/predictions.csv", csv)?;
    println!(
        "\nSaved {} predictions to output/predictions.csv\nSee the reasons for one of them with: cargo run -- why {}",
        hatchery.incubating.len(),
        hatchery.incubating[0].0
    );

    Ok(())
}
