//! The hatchery that runs on the first screen.

use crate::{forest::number, world::World};
use decision_simulator::{
    data::{self, CHECKS, FRAIL, NEST_BONDS, Row, SHELL_PATTERNS, Shares},
    ensemble::{Ensemble, TREES},
    explain::explain,
    rng::Rng,
    sim::{
        hatchery::{Config, DAYS_TO_HATCH, Egg, Policy, Simulation, Vendor, WarmLessons},
        log::Entry,
    },
    tree::Params,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Points in the chart of the coins.
const POINTS: usize = 80;
/// Hatchlings in the list of the newest.
const NEWEST: usize = 8;
/// Eggs per point in the chart of the learner.
const LESSON: usize = 50;
/// Lines of the log to show.
const LINES: usize = 80;
/// Eggs that a guess is compared with to explain it.
const OTHERS: usize = 200;

/// The settings as the window knows them.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub seed: u32,
    pub policy: String,
    pub eggs_a_day: f64,
    pub keepers: usize,
    pub nests: usize,
    pub min_frail: f64,
    pub care_effect: f64,
    pub care_spread: f64,
    pub warm_days: f64,
    pub skip_chance: f64,
    pub fast_wood: bool,
    pub drift: f64,
    pub retrain_every: usize,
    pub window: usize,
    pub warm_lessons: String,
}

impl Default for Settings {
    fn default() -> Self {
        let config = Config::default();
        Settings {
            seed: config.seed,
            policy: config.policy.id().to_owned(),
            eggs_a_day: config.eggs_a_day,
            keepers: config.keepers,
            nests: config.nests,
            min_frail: config.min_frail,
            care_effect: config.care_effect,
            care_spread: config.care_spread,
            warm_days: config.warm_days,
            skip_chance: config.skip_chance,
            fast_wood: config.vendor == Vendor::Village,
            drift: config.drift,
            retrain_every: config.retrain_every,
            window: config.window,
            warm_lessons: config.warm_lessons.name().to_owned(),
        }
    }
}

impl Settings {
    /// Keeps every number in a range the simulation can handle.
    pub fn config(&self) -> Config {
        let mut policies = Policy::ALL.into_iter();
        let policy = policies.find(|policy| policy.id() == self.policy);
        let mut lessons = WarmLessons::ALL.into_iter();
        let lessons = lessons.find(|lessons| lessons.name() == self.warm_lessons);
        Config {
            seed: self.seed,
            policy: policy.unwrap_or(Policy::Model),
            eggs_a_day: self.eggs_a_day.clamp(0.5, 20.0),
            keepers: self.keepers.min(10),
            nests: self.nests.min(40),
            min_frail: self.min_frail.clamp(0.0, 1.0),
            care_effect: self.care_effect.clamp(0.0, 1.0),
            care_spread: self.care_spread.clamp(0.0, 1.0),
            warm_days: self.warm_days.clamp(1.0, 14.0),
            skip_chance: self.skip_chance.clamp(0.0, 1.0),
            vendor: if self.fast_wood {
                Vendor::Village
            } else {
                Vendor::Caravan
            },
            drift: self.drift.clamp(-5.0, 5.0),
            retrain_every: self.retrain_every,
            window: self.window.clamp(100, 1600),
            warm_lessons: lessons.unwrap_or(WarmLessons::Skip),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    day: f64,
    eggs: Vec<SmallEgg>,
    nests: usize,
    wood: f64,
    money: f64,
    hatched: [usize; 3],
    saved: usize,
    /// Predictions and right ones, after each round of checkups.
    judged: Vec<(usize, usize)>,
    newest: Vec<Hatched>,
    coins: Vec<(f64, f64)>,
    /// Eggs hatched, then how often the learner and the model were right about the last ones.
    learning: Vec<(usize, f64, f64)>,
    care: Vec<Care>,
}

/// What the hatched eggs say about care for one nest bond.
#[derive(Serialize)]
struct Care {
    bond: &'static str,
    /// Eggs it learned from.
    eggs: usize,
    average: f64,
    /// The real effect is in here with a chance of 90%.
    range: (f64, f64),
    /// The effect in this made-up world. Nobody in the hatchery knows it.
    really: f64,
}

/// A line of the log.
#[derive(Serialize)]
pub struct Line {
    /// Its place in the log, which never changes.
    id: usize,
    day: f64,
    egg: Option<u32>,
    text: String,
    /// The outcome it mentions.
    class: Option<usize>,
}

/// What the overview shows of an egg.
#[derive(Serialize)]
struct SmallEgg {
    id: u32,
    nest: Option<usize>,
    shares: Shares,
    progress: f64,
    shell: usize,
}

#[derive(Serialize)]
struct Hatched {
    id: u32,
    outcome: usize,
    saved: bool,
}

/// Everything about one egg.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EggView {
    id: u32,
    shares: Shares,
    shell: &'static str,
    shell_index: usize,
    bond: &'static str,
    /// Coins a nest should bring in, for an egg that can still get one.
    worth: Option<f64>,
    /// Its own lines in the log, oldest first.
    story: Vec<Line>,
    known: usize,
    checks: usize,
    nested: bool,
    warm: f64,
    days_left: f64,
    /// Days after arrival, and the shares from then on.
    opinions: Vec<(f64, Shares)>,
    outcome: Option<usize>,
    saved: bool,
    /// Every score, empty if it is not known.
    scores: Vec<Option<f64>>,
}

/// Why an egg got its guess.
#[derive(Serialize)]
pub struct Why {
    /// What an average egg gets, with the same checks done.
    usual: Shares,
    shares: Shares,
    /// Everything that is known about the egg. All effects together lead from usual to shares.
    reasons: Vec<Reason>,
}

#[derive(Serialize)]
struct Reason {
    column: usize,
    name: String,
    value: String,
    /// The average, for a number.
    usual: Option<String>,
    effect: Shares,
}

pub struct Hatchery {
    simulation: Simulation,
}

fn line((id, entry): (usize, &Entry)) -> Line {
    Line {
        id,
        day: entry.time,
        egg: entry.egg,
        text: entry.text(),
        class: entry.class(),
    }
}

fn train(lessons: &[Row]) -> Arc<Ensemble> {
    let mut rng = Rng::new(3);
    Arc::new(Ensemble::fit(lessons, TREES, &Params::STANDARD, &mut rng))
}

impl Hatchery {
    pub fn new(world: &World, settings: &Settings) -> Self {
        let (generator, model) = (world.generator.clone(), world.model.clone());
        Hatchery {
            simulation: Simulation::new(settings.config(), generator, model, &world.hatched),
        }
    }

    pub fn configure(&mut self, settings: &Settings) {
        self.simulation.reconfigure(settings.config());
    }

    pub fn advance(&mut self, days: f64) {
        let until = self.simulation.now + days.max(0.0);
        self.simulation.advance_to(until);
        while let Some(lessons) = self.simulation.lessons() {
            self.simulation.trained(train(&lessons));
            self.simulation.advance_to(until);
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let simulation = &self.simulation;
        let totals = &simulation.totals;
        let eggs = simulation.eggs.values().map(|egg| SmallEgg {
            id: egg.id,
            nest: egg.nest,
            shares: *simulation.judged_by(egg),
            progress: egg.progress(simulation.now),
            shell: egg.known[CHECKS] as usize,
        });
        let newest = simulation.hatchlings.iter().rev().take(NEWEST);
        let step = simulation.days.len().div_ceil(POINTS).max(1);
        // Counting back from today keeps the newest day in the chart.
        let mut coins: Vec<(f64, f64)> = simulation
            .days
            .iter()
            .rev()
            .step_by(step)
            .map(|day| (day.day, day.money))
            .collect();
        coins.reverse();

        Snapshot {
            day: simulation.now,
            eggs: eggs.collect(),
            nests: simulation.nests.len(),
            wood: simulation.wood,
            money: simulation.money,
            hatched: totals.hatched,
            saved: totals.saved,
            judged: totals.judged[1..].to_vec(),
            newest: newest
                .map(|hatchling| Hatched {
                    id: hatchling.egg.id,
                    outcome: hatchling.outcome,
                    saved: hatchling.outcome != hatchling.egg.fate,
                })
                .collect(),
            coins,
            learning: totals
                .last_guesses
                .as_chunks::<LESSON>()
                .0
                .iter()
                .enumerate()
                .map(|(i, eggs)| {
                    let share = |who: usize| {
                        let right = eggs.iter().filter(|guesses| guesses[who]).count();
                        right as f64 / LESSON as f64
                    };
                    ((i + 1) * LESSON, share(0), share(1))
                })
                .collect(),
            care: (NEST_BONDS.iter().zip(&simulation.care).enumerate())
                .map(|(i, (bond, belief))| Care {
                    bond,
                    eggs: belief.eggs,
                    average: belief.average(),
                    range: belief.range(),
                    really: simulation.care_for(i),
                })
                .collect(),
        }
    }

    fn by_learner(&self) -> bool {
        self.simulation.config.policy == Policy::Learner
    }

    /// The newest lines about a topic, or about everything. The newest comes first.
    pub fn log(&self, topic: Option<&str>) -> Vec<Line> {
        let lines = self.simulation.log.iter().enumerate().rev();
        let wanted = lines.filter(|(_, entry)| topic.is_none_or(|t| entry.topic().id() == t));
        wanted.take(LINES).map(line).collect()
    }

    pub fn egg(&self, id: u32) -> Option<EggView> {
        let (egg, outcome) = self.find(id)?;
        Some(self.view(egg, outcome))
    }

    /// An egg, and what came out if it has hatched.
    fn find(&self, id: u32) -> Option<(&Egg, Option<usize>)> {
        if let Some(egg) = self.simulation.eggs.get(&id) {
            return Some((egg, None));
        }
        let mut hatchlings = self.simulation.hatchlings.iter().rev();
        let hatchling = hatchlings.find(|hatchling| hatchling.egg.id == id)?;
        Some((&hatchling.egg, Some(hatchling.outcome)))
    }

    /// Asks whoever hands out the nests about any egg.
    fn guess(&self, features: &[f64]) -> Shares {
        if self.by_learner() {
            self.simulation.learner.shares(features)
        } else {
            self.simulation.model.shares(features)
        }
    }

    pub fn why(&self, world: &World, id: u32) -> Option<Why> {
        let egg = &self.find(id)?.0.known;
        let others = &world.hatched[..OTHERS];
        let explanation = explain(egg, others, &mut Rng::new(id), |egg| self.guess(egg));
        let reasons = explanation.effects.into_iter().map(|(column, effect)| {
            let (value, usual) = match data::options(column) {
                Some(names) => (names[egg[column] as usize].to_owned(), None),
                None => {
                    let usual = format!("{:.1}", world.averages[column]);
                    (number(egg[column]), Some(usual))
                }
            };
            Reason {
                column,
                name: world.columns[column].clone(),
                value,
                usual,
                effect,
            }
        });
        Some(Why {
            usual: explanation.usual,
            shares: self.guess(egg),
            reasons: reasons.collect(),
        })
    }

    /// The guess if this egg had other scores. Checks that are not done stay that way.
    pub fn what_if(&self, id: u32, scores: &[Option<f64>]) -> Option<Shares> {
        let mut egg = self.find(id)?.0.known.clone();
        for (known, score) in egg[..CHECKS].iter_mut().zip(scores) {
            if let (false, Some(score)) = (known.is_nan(), score) {
                *known = score.clamp(1.0, 10.0);
            }
        }
        Some(self.guess(&egg))
    }

    fn view(&self, egg: &Egg, outcome: Option<usize>) -> EggView {
        let shell = egg.known[CHECKS] as usize;
        let days_left = egg.arrived + DAYS_TO_HATCH - self.simulation.now;
        let shares = *self.simulation.judged_by(egg);
        EggView {
            id: egg.id,
            shares,
            shell: SHELL_PATTERNS[shell],
            shell_index: shell,
            bond: NEST_BONDS[egg.bond()],
            worth: (outcome.is_none() && egg.nest.is_none() && days_left >= 1.0).then(|| {
                let care = self.simulation.expected_care(egg.bond());
                self.simulation.worth(egg, shares[FRAIL], care)
            }),
            story: (self.simulation.log.iter().enumerate())
                .filter(|(_, entry)| entry.egg == Some(egg.id))
                .map(line)
                .collect(),
            known: egg.known[..CHECKS].iter().filter(|v| !v.is_nan()).count(),
            checks: CHECKS,
            nested: egg.nest.is_some(),
            warm: egg.warm,
            days_left: days_left.max(0.0),
            opinions: (egg.opinions.iter().zip(&egg.learner))
                .map(|((time, model), learner)| {
                    let shares = if self.by_learner() { learner } else { model };
                    (time - egg.arrived, *shares)
                })
                .collect(),
            outcome,
            saved: outcome.is_some_and(|outcome| outcome != egg.fate),
            scores: (egg.known[..CHECKS].iter())
                .map(|score| (!score.is_nan()).then_some(*score))
                .collect(),
        }
    }
}
