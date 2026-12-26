//! A hatchery that runs in the terminal: its eggs, what it learns about care, and its log.

use super::{
    COLORS, MIXED,
    canvas::{ACCENT, BOLD, Canvas, Color, GREY, PLAIN, Rect, colored},
    keys::Key,
};
use decision_simulator::{
    data::{NEST_BONDS, Row, Shares, most_likely},
    ensemble::Ensemble,
    sim::{
        experiment::run_days,
        generator::Generator,
        hatchery::{Config, Policy, Simulation},
        log::Topic,
    },
};
use std::sync::Arc;

/// Days that pass in one step.
const STEP: f64 = 0.25;
const MOST_NESTS: usize = 30;
/// Days between two trainings of the retrained model, if nobody says.
const RETRAIN_EVERY: usize = 30;
/// How much care differs between nest bonds once you turn that on.
const SPREAD: f64 = 0.6;

const EGGS_HEIGHT: usize = 7;
const RESULTS_HEIGHT: usize = 8;

/// The running hatchery, and all it takes to start it again.
pub struct Live {
    generator: Arc<Generator>,
    model: Arc<Ensemble>,
    rows: Vec<Row>,
    pub sim: Simulation,
    pub paused: bool,
    /// What the log shows. None is everything.
    topic: Option<Topic>,
    spread: f64,
    retrain_every: usize,
}

impl Live {
    pub fn new(generator: Generator, model: Ensemble, rows: Vec<Row>, config: Config) -> Self {
        let (generator, model) = (Arc::new(generator), Arc::new(model));
        let spread = config.care_spread;
        let retrain_every = match config.retrain_every {
            0 => RETRAIN_EVERY,
            days => days,
        };
        let sim = Simulation::new(config.clone(), generator.clone(), model.clone(), &rows);
        let mut live = Live {
            generator,
            model,
            rows,
            sim,
            paused: false,
            topic: None,
            spread: if spread > 0.0 { spread } else { SPREAD },
            retrain_every,
        };
        live.restart(config, 0.0);
        live
    }

    /// Starts over and goes on until this day. The same seed brings the same eggs.
    fn restart(&mut self, config: Config, day: f64) {
        let config = Config {
            retrain_every: match config.policy {
                Policy::Retrained => self.retrain_every,
                _ => 0,
            },
            ..config
        };
        let (generator, model) = (self.generator.clone(), self.model.clone());
        self.sim = Simulation::new(config, generator, model, &self.rows);
        run_days(&mut self.sim, day);
    }

    pub fn advance(&mut self) {
        if !self.paused {
            let day = self.sim.now + STEP;
            run_days(&mut self.sim, day);
        }
    }

    /// Goes some rules down the list, and around at the end. The same eggs play again.
    fn turn(&mut self, rules: usize) {
        let now = Policy::ALL
            .iter()
            .position(|p| *p == self.sim.config.policy);
        let policy = Policy::ALL[(now.unwrap_or(0) + rules) % Policy::ALL.len()];
        let config = Config {
            policy,
            ..self.sim.config.clone()
        };
        self.restart(config, self.sim.now);
    }

    /// Reacts to the keys of this view. Returns false for any other key.
    pub fn press(&mut self, key: &Key) -> bool {
        let config = self.sim.config.clone();
        match key {
            Key::Left => self.turn(Policy::ALL.len() - 1),
            Key::Right => self.turn(1),
            Key::Up => self.sim.reconfigure(Config {
                nests: (config.nests + 1).min(MOST_NESTS),
                ..config
            }),
            Key::Down => self.sim.reconfigure(Config {
                nests: config.nests.saturating_sub(1),
                ..config
            }),
            Key::Char(b' ') => self.paused = !self.paused,
            Key::Char(b'f') => {
                let now = Topic::ALL
                    .iter()
                    .position(|topic| Some(*topic) == self.topic);
                self.topic = Topic::ALL.get(now.map_or(0, |now| now + 1)).copied();
            }
            Key::Char(b'c') => {
                let care_spread = match config.care_spread {
                    0.0 => self.spread,
                    _ => 0.0,
                };
                let config = Config {
                    care_spread,
                    ..config
                };
                self.restart(config, self.sim.now);
            }
            Key::Char(b'r') => {
                let seed = config.seed.wrapping_add(1);
                self.restart(Config { seed, ..config }, 0.0);
            }
            _ => return false,
        }
        true
    }
}

/// The color of the likely outcome, greyer when it is unsure.
fn egg_color(shares: &Shares) -> Color {
    let guess = most_likely(shares);
    let sure = ((shares[guess] - 1.0 / 3.0) * 1.5).clamp(0.0, 1.0);
    let sure = 0.15 + 0.85 * sure;
    let mix = |a: u8, b: u8| (f64::from(a) * sure + f64::from(b) * (1.0 - sure)) as u8;
    let (color, grey) = (COLORS[guess], MIXED);
    (
        mix(color.0, grey.0),
        mix(color.1, grey.1),
        mix(color.2, grey.2),
    )
}

pub fn draw(canvas: &mut Canvas, area: Rect, live: &Live) {
    let (eggs, rest) = area.split_top(EGGS_HEIGHT);
    let (middle, log) = rest.split_top(RESULTS_HEIGHT);
    let (results, care) = middle.split_left(middle.width * 9 / 20);
    draw_eggs(canvas, eggs, &live.sim);
    draw_results(canvas, results, &live.sim);
    draw_care(canvas, care, &live.sim);
    draw_log(canvas, log, live);
}

fn draw_eggs(canvas: &mut Canvas, area: Rect, sim: &Simulation) {
    let title = format!("{}, day {:.0}", sim.config.policy.name(), sim.now.floor());
    let used = sim.nests.iter().flatten().count();
    let note = format!("{used} of {} nests in use", sim.nests.len());
    let inside = canvas.panel(area, &title, &note);
    super::draw_legend(canvas, area, None, "greyer is less sure");

    let (labels, eggs) = inside.split_left(10);
    canvas.text(labels, 0, " Warm", PLAIN);
    for (i, nest) in sim.nests.iter().enumerate() {
        let egg = nest.map(|id| &sim.eggs[&id]);
        let (symbol, color) = match egg {
            Some(egg) => ('●', egg_color(sim.judged_by(egg))),
            None => ('◡', GREY),
        };
        if 2 * i < eggs.width {
            canvas.set(eggs.x + 2 * i, eggs.y, symbol, colored(color));
        }
    }

    // The oldest first, so eggs move to the left until they hatch.
    canvas.text(labels, 2, " Waiting", PLAIN);
    let waiting: Vec<_> = sim.eggs.values().filter(|egg| egg.nest.is_none()).collect();
    let (columns, rows) = (eggs.width / 2, inside.height - 2);
    let shown = waiting.len().min(columns * rows);
    for (i, egg) in waiting[..shown].iter().enumerate() {
        let (x, y) = (eggs.x + 2 * (i % columns), eggs.y + 2 + i / columns);
        canvas.set(x, y, '●', colored(egg_color(sim.judged_by(egg))));
    }
}

fn draw_results(canvas: &mut Canvas, area: Rect, sim: &Simulation) {
    let totals = &sim.totals;
    let hatched: usize = totals.hatched.iter().sum();
    let inside = canvas.panel(area, "Results", &format!("{hatched} hatched"));
    let frail = totals.saved + totals.hatched[1];
    canvas.spans(
        inside,
        0,
        &[
            (" Saved     ", PLAIN),
            (&totals.saved.to_string(), BOLD),
            (&format!(" of {frail} frail eggs"), colored(GREY)),
        ],
    );
    canvas.text(inside, 1, &format!(" Coins     {:.0}", sim.money), PLAIN);
    canvas.text(inside, 2, &format!(" Emberwood {:.0}", sim.wood), PLAIN);

    // One bar for all hatched eggs, split by outcome.
    let bar = inside.split_left(1).1;
    let width = bar.width.saturating_sub(1);
    let mut from = 0;
    let mut sum = 0;
    for (class, count) in totals.hatched.iter().enumerate() {
        sum += count;
        let to = width * sum / hatched.max(1);
        for x in from..to {
            canvas.set(bar.x + x, bar.y + 3, '▄', colored(COLORS[class]));
        }
        from = to;
    }
    draw_coins(canvas, bar, sim, width);
}

/// The money of the last days as a row of small bars.
fn draw_coins(canvas: &mut Canvas, area: Rect, sim: &Simulation, width: usize) {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let days = &sim.days[sim.days.len().saturating_sub(width)..];
    let money = || days.iter().map(|day| day.money);
    let (low, high) = (
        money().fold(f64::MAX, f64::min),
        money().fold(f64::MIN, f64::max),
    );
    for (x, value) in money().enumerate() {
        let part = (value - low) / (high - low).max(1.0);
        let bar = BARS[(part * (BARS.len() - 1) as f64).round() as usize];
        canvas.set(area.x + x, area.y + 5, bar, colored(ACCENT));
    }
    if !days.is_empty() {
        let text = format!("Coins, last {} days", days.len());
        canvas.text(area, 4, &text, colored(GREY));
    }
}

/// What the hatchery believes about care for each nest bond, next to the truth.
fn draw_care(canvas: &mut Canvas, area: Rect, sim: &Simulation) {
    let inside = canvas.panel(area, "Frail eggs a nest saves", "by nest bond");
    let (names, rest) = inside.split_left(11);
    let (scale, numbers) = rest.split_left(rest.width.saturating_sub(6));
    let place = |part: f64| (part * scale.width.saturating_sub(1) as f64).round() as usize;

    for (bond, name) in NEST_BONDS.iter().enumerate() {
        let belief = &sim.care[bond];
        let (low, high) = belief.range();
        let y = scale.y + bond;
        canvas.text(names, bond, &format!(" {name}"), PLAIN);
        for x in 0..scale.width {
            let sure = (place(low)..=place(high)).contains(&x);
            let (symbol, color) = if sure { ('━', ACCENT) } else { ('·', GREY) };
            canvas.set(scale.x + x, y, symbol, colored(color));
        }
        canvas.set(scale.x + place(belief.average()), y, '●', colored(ACCENT));
        canvas.set(scale.x + place(sim.care_for(bond)), y, '┃', BOLD);
        let average = format!("{:>4.0}%", 100.0 * belief.average());
        canvas.text(numbers, bond, &average, PLAIN);
    }
    let eggs: usize = sim.care.iter().map(|belief| belief.eggs).sum();
    canvas.spans(
        inside,
        5,
        &[
            (" ●", colored(ACCENT)),
            (&format!(" learned from {eggs} eggs  "), colored(GREY)),
            ("┃", BOLD),
            (" really", colored(GREY)),
        ],
    );
}

fn draw_log(canvas: &mut Canvas, area: Rect, live: &Live) {
    let topic = live.topic.map_or("everything", Topic::id);
    let inside = canvas.panel(area, "Log", &format!("f shows {topic}"));
    let wanted = |topic| live.topic.is_none_or(|wanted| wanted == topic);
    let entries = live.sim.log.iter().rev();
    let entries = entries.filter(|entry| wanted(entry.topic()));
    // The newest at the top, where it is easy to find.
    for (row, entry) in entries.take(inside.height).enumerate() {
        let mark = match entry.class() {
            Some(class) => ("■ ", colored(COLORS[class])),
            None => ("· ", colored(GREY)),
        };
        let style = if row == 0 { BOLD } else { PLAIN };
        let day = format!(" {:>6.1}  ", entry.time);
        canvas.spans(
            inside,
            row,
            &[(&day, colored(GREY)), mark, (&entry.text(), style)],
        );
    }
    if live.sim.log.is_empty() {
        canvas.text(inside, 0, " Waiting for the first egg", colored(GREY));
    }
}

/// The rules, with the current one marked.
pub fn draw_rules(canvas: &mut Canvas, area: Rect, live: &Live) {
    let inside = canvas.panel(area, "Nests go to", "");
    for (row, policy) in Policy::ALL.into_iter().enumerate() {
        let style = if policy == live.sim.config.policy {
            super::SELECTED
        } else {
            PLAIN
        };
        let width = inside.width.saturating_sub(1);
        let text = format!(" {:<width$}", policy.name());
        canvas.text(inside, row, &text, style);
    }
    let facts = [
        format!("Care saves {:.0}%", 100.0 * live.sim.config.care_effect),
        match live.sim.config.care_spread {
            0.0 => "for every egg".to_owned(),
            spread => format!("{:.0} between bonds", 100.0 * spread),
        },
        format!("Eggs of seed {}", live.sim.config.seed),
    ];
    for (row, fact) in facts.iter().enumerate() {
        let row = Policy::ALL.len() + 1 + row;
        canvas.text(inside, row, &format!(" {fact}"), colored(GREY));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use decision_simulator::{data, rng::Rng, tree::Params};

    fn live(policy: Policy) -> Live {
        let rows = data::load("data/dragons").unwrap().hatched;
        let model = Ensemble::fit(&rows, 5, &Params::STANDARD, &mut Rng::new(7));
        let config = Config {
            policy,
            ..Config::default()
        };
        Live::new(Generator::fit(&rows), model, rows, config)
    }

    #[test]
    fn another_rule_gets_the_same_eggs_on_the_same_day() {
        let mut live = live(Policy::Model);
        for _ in 0..120 {
            live.advance();
        }
        let arrivals = |live: &Live| {
            let entries = live.sim.log.iter();
            entries
                .filter(|entry| entry.topic() == Topic::Arrivals)
                .count()
        };
        let (day, eggs) = (live.sim.now, arrivals(&live));
        assert!(live.press(&Key::Right));
        assert_eq!(live.sim.config.policy, Policy::Retrained);
        assert_eq!((live.sim.now, arrivals(&live)), (day, eggs));
        for _ in 0..Policy::ALL.len() - 1 {
            live.press(&Key::Right);
        }
        assert_eq!(live.sim.config.policy, Policy::Model);
        assert!(!live.press(&Key::Char(b'q')));
    }

    #[test]
    fn fits_on_every_screen() {
        let mut live = live(Policy::Explorer);
        for (width, height) in [(80, 22), (200, 60)] {
            for nests in [0, 10, 60] {
                let config = live.sim.config.clone();
                live.sim.reconfigure(Config { nests, ..config });
                let mut canvas = Canvas::new(width, height);
                let area = canvas.area;
                draw(&mut canvas, area, &live);
                draw_rules(&mut canvas, area, &live);
                live.sim.advance_to(live.sim.now + 30.0);
            }
        }
    }
}
