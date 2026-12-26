//! Runs one hatchery, and tells what happened there.

use crate::{
    cli::{Args, BOLD, COLORS, DIM, paint},
    simulate,
};
use decision_simulator::{
    data::{Hatchery, NEST_BONDS},
    ensemble::Ensemble,
    rng::Rng,
    sim::{
        experiment::run_days,
        generator::Generator,
        hatchery::{Config, Policy, Simulation},
        log::{Entry, Topic},
    },
    tree::Params,
};
use std::{error::Error, fs, sync::Arc};

const FILE: &str = "output/log.csv";

pub struct Story {
    config: Config,
    days: usize,
    last: usize,
    /// None shows everything.
    topic: Option<Topic>,
}

/// Reads the options for one hatchery.
pub fn hatchery(args: &mut Args) -> Result<Config, String> {
    let rules = Policy::ALL.map(|policy| (policy.id(), policy));
    let policy = args.choice("rule", Policy::Model, &rules)?;
    let nests = args.number("nests", 10, 0..=40)?;
    let seed = args.number("seed", 1, 0..=u32::MAX)?;
    let usual = simulate::config(args)?;
    let retrain_every = match policy {
        Policy::Retrained => usual.retrain_every,
        _ => 0,
    };
    Ok(Config {
        policy,
        nests,
        seed,
        retrain_every,
        ..usual
    })
}

/// Reads the options.
pub fn plan(args: &mut Args) -> Result<Story, String> {
    let mut topics = vec![("all", None)];
    topics.extend(Topic::ALL.map(|topic| (topic.id(), Some(topic))));

    let topic = args.choice("show", None, &topics)?;
    let last = args.number("last", 40, 1..=1_000_000)?;
    let days = args.number("days", 60, 1..=1000)?;
    Ok(Story {
        config: hatchery(args)?,
        days,
        last,
        topic,
    })
}

pub fn run(
    hatchery: &Hatchery,
    num_trees: usize,
    params: &Params,
    story: &Story,
) -> Result<(), Box<dyn Error>> {
    let generator = Arc::new(Generator::fit(&hatchery.hatched));
    let model = Ensemble::fit(&hatchery.hatched, num_trees, params, &mut Rng::new(7));
    let config = story.config.clone();
    let mut sim = Simulation::new(config, generator, Arc::new(model), &hatchery.hatched);
    let start = sim.money;
    run_days(&mut sim, story.days as f64);

    let shown = |entry: &&Entry| story.topic.is_none_or(|topic| entry.topic() == topic);
    let entries: Vec<&Entry> = sim.log.iter().filter(shown).collect();
    let hidden = entries.len().saturating_sub(story.last);
    if hidden > 0 {
        let text = format!("{hidden} earlier lines are in {FILE}");
        println!("{}", paint(&text, DIM));
    }
    let mut today = None;
    for entry in &entries[hidden..] {
        // The day only shows when it changes.
        let day = entry.time as usize;
        let label = match today.replace(day) {
            Some(before) if before == day => String::new(),
            _ => format!("day {day}"),
        };
        let color = entry.class().map_or(0, |class| COLORS[class]);
        let label = paint(&format!("{label:<9}"), DIM);
        println!("{label}{}", paint(&entry.text(), color));
    }

    let totals = &sim.totals;
    let title = format!("{} after {} days", sim.config.policy.name(), story.days);
    println!("\n{}", paint(&title, BOLD));
    println!(
        "{} hatched, {} saved, {} had a warm nest, {:+.0} coins",
        totals.hatched.iter().sum::<usize>(),
        totals.saved,
        totals.warmed,
        sim.money - start
    );
    if totals.warmed > 0 {
        print_care(&sim);
    }

    fs::create_dir_all("output")?;
    fs::write(FILE, csv(&entries))?;
    println!("\nSaved {} lines to {FILE}", entries.len());
    Ok(())
}

/// What the hatched eggs say about care, next to what was made up.
fn print_care(sim: &Simulation) {
    println!(
        "\n{:<12}{:>6}{:>12}{:>14}{:>9}",
        "nest bond", "eggs", "care saves", "90% sure", "really"
    );
    for (bond, name) in NEST_BONDS.iter().enumerate() {
        let belief = &sim.care[bond];
        let (low, high) = belief.range();
        let range = format!("{:.0} to {:.0}%", 100.0 * low, 100.0 * high);
        println!(
            "{name:<12}{:>6}{:>11.0}%{range:>14}{:>8.0}%",
            belief.eggs,
            100.0 * belief.average(),
            100.0 * sim.care_for(bond)
        );
    }
}

fn csv(entries: &[&Entry]) -> String {
    let mut csv = String::from("day,topic,egg,event\n");
    for entry in entries {
        let egg = entry.egg.map_or(String::new(), |id| id.to_string());
        // The words can hold a comma.
        csv += &format!(
            "{:.2},{},{egg},\"{}\"\n",
            entry.time,
            entry.topic().id(),
            entry.text()
        );
    }
    csv
}
