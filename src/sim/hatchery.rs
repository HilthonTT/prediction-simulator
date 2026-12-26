use super::{generator::Generator, queue::Queue};
use crate::{
    data::{CHECKS, CLASSES, Row, STAGES, Shares, most_likely},
    ensemble::Ensemble,
    network::Learner,
    rng::Rng,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

const THRIVING: usize = 0;
const FRAIL: usize = 1;

/// Days after arrival when each round of four checkups is due.
const ROUND_DAYS: [f64; STAGES.len()] = [1.0, 4.0, 7.0, 10.0];
pub const DAYS_TO_HATCH: f64 = 14.0;
/// What a hatchling of each class brings in.
const PRICES: [f64; CLASSES.len()] = [100.0, 20.0, 0.0];
const EGG_COST: f64 = 10.0;
/// What a keeper earns a day.
const WAGE: f64 = 50.0;
/// Rounds of checkups one keeper can do in a day.
const ROUNDS_A_DAY: f64 = 10.0;
/// Emberwood a warm nest burns in a day.
const WOOD_A_DAY: f64 = 3.0;
/// Share of the stored emberwood that goes damp every day.
const DAMP: f64 = 0.01;
/// Order more wood when there is less than this many days of it, counting what is on its way.
const WOOD_DAYS: f64 = 8.0;

/// How to choose which eggs get a warm nest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Nobody,
    Random,
    Oldest,
    Model,
    /// The same, but trained again and again on the newest eggs.
    Retrained,
    /// A neural network that starts knowing nothing, and learns from every egg that hatches.
    Learner,
    /// Knows the real outcome of every egg. Shows the most a model could do.
    Perfect,
}

impl Policy {
    pub const ALL: [Policy; 7] = [
        Policy::Nobody,
        Policy::Random,
        Policy::Oldest,
        Policy::Model,
        Policy::Retrained,
        Policy::Learner,
        Policy::Perfect,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Policy::Nobody => "No warm nests",
            Policy::Random => "Random eggs",
            Policy::Oldest => "Oldest eggs first",
            Policy::Model => "Model picks",
            Policy::Retrained => "Retrained model",
            Policy::Learner => "Learner picks",
            Policy::Perfect => "Perfect knowledge",
        }
    }
}

/// Who sells the emberwood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Village,
    Caravan,
}

impl Vendor {
    pub const ALL: [Vendor; 2] = [Vendor::Village, Vendor::Caravan];

    pub fn name(self) -> &'static str {
        match self {
            Vendor::Village => "Village",
            Vendor::Caravan => "Caravan",
        }
    }

    pub fn price(self) -> f64 {
        match self {
            Vendor::Village => 2.0,
            Vendor::Caravan => 1.2,
        }
    }

    /// Days between ordering and delivery.
    pub fn days(self) -> f64 {
        match self {
            Vendor::Village => 0.5,
            Vendor::Caravan => 6.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub seed: u32,
    pub eggs_a_day: f64,
    pub keepers: usize,
    pub nests: usize,
    pub policy: Policy,
    /// The model only gives a nest to eggs with at least this share for Frail.
    pub min_frail: f64,
    /// Chance that a frail egg thrives after enough warm days. Made up, as the data has no care.
    pub care_effect: f64,
    /// Warm days needed for the full effect. Fewer days help less.
    pub warm_days: f64,
    /// Chance that a keeper skips one score.
    pub skip_chance: f64,
    pub vendor: Vendor,
    /// How much all scores move in 100 days.
    pub drift: f64,
    /// Days between two trainings with the newest eggs, or 0 for never.
    pub retrain_every: usize,
    /// How many of the newest eggs a training looks at. Fewer follow a changing world faster.
    pub window: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            seed: 1,
            eggs_a_day: 6.0,
            keepers: 3,
            nests: 10,
            policy: Policy::Model,
            min_frail: 0.4,
            care_effect: 0.7,
            warm_days: 5.0,
            skip_chance: 0.03,
            vendor: Vendor::Caravan,
            drift: 0.0,
            retrain_every: 0,
            window: 400,
        }
    }
}

enum Event {
    Arrival,
    /// An egg is due for its next round of checkups.
    Due(u32),
    /// A keeper has finished a round for this egg.
    Checked(u32),
    Hatch(u32),
    Delivery(f64),
    Evening,
}

#[derive(Clone)]
pub struct Egg {
    pub id: u32,
    pub arrived: f64,
    /// Every score, also the ones the keepers do not know yet.
    truth: Vec<f64>,
    /// What the keepers know. A missing score is NaN.
    pub known: Vec<f64>,
    /// What the egg becomes without a warm nest.
    pub fate: usize,
    /// Rounds of checkups done.
    pub rounds: usize,
    /// The model's shares over time. The first is from the traits alone.
    pub opinions: Vec<(f64, Shares)>,
    /// What the learner thought at the same times.
    pub learner: Vec<Shares>,
    pub nest: Option<usize>,
    pub warm: f64,
    /// Decides if care works, drawn on arrival so every policy meets the same eggs.
    luck: f64,
    skips: Vec<bool>,
}

impl Egg {
    pub fn shares(&self) -> &Shares {
        &self.opinions[self.opinions.len() - 1].1
    }

    pub fn learner_shares(&self) -> &Shares {
        &self.learner[self.learner.len() - 1]
    }

    /// How far it is, from 0 on arrival to 1 when it hatches.
    pub fn progress(&self, now: f64) -> f64 {
        ((now - self.arrived) / DAYS_TO_HATCH).clamp(0.0, 1.0)
    }
}

/// An egg that has hatched.
pub struct Hatchling {
    pub egg: Egg,
    pub outcome: usize,
    pub day: f64,
}

/// The hatchery at the end of a day.
#[derive(Clone, Copy)]
pub struct Day {
    pub day: f64,
    pub money: f64,
    pub wood: f64,
    pub waiting: usize,
    pub hatched: [usize; CLASSES.len()],
    pub saved: usize,
}

#[derive(Clone, Default)]
pub struct Totals {
    pub hatched: [usize; CLASSES.len()],
    /// Frail eggs that thrived thanks to a warm nest.
    pub saved: usize,
    /// Eggs that had a nest, and how many of those were really frail.
    pub warmed: usize,
    pub warmed_frail: usize,
    /// Per number of rounds done: how many predictions, and how many matched the egg's fate.
    pub judged: [(usize, usize); STAGES.len() + 1],
    /// Per hatched egg: was the last guess of the learner right, and that of the model?
    pub last_guesses: Vec<[bool; 2]>,
}

pub struct Simulation {
    pub config: Config,
    generator: Arc<Generator>,
    pub model: Arc<Ensemble>,
    pub learner: Learner,
    queue: Queue<Event>,
    pub now: f64,
    pub eggs: BTreeMap<u32, Egg>,
    /// The egg in each warm nest.
    pub nests: Vec<Option<u32>>,
    /// Eggs that wait for a keeper.
    pub waiting: VecDeque<u32>,
    pub busy: usize,
    pub money: f64,
    pub wood: f64,
    wood_coming: f64,
    pub hatchlings: Vec<Hatchling>,
    pub days: Vec<Day>,
    pub totals: Totals,
    /// The newest eggs with a known outcome, for the next training.
    lessons: VecDeque<Row>,
    retrain_due: bool,
    pub trainings: usize,
    next_id: u32,
    egg_rng: Rng,
    policy_rng: Rng,
}

impl Simulation {
    pub fn new(
        config: Config,
        generator: Arc<Generator>,
        model: Arc<Ensemble>,
        lessons: &[Row],
    ) -> Self {
        let mut queue = Queue::default();
        queue.plan(0.0, Event::Arrival);
        queue.plan(1.0, Event::Evening);
        Simulation {
            generator,
            model,
            learner: Learner::new(Rng::new(config.seed ^ 0x1EA2)),
            queue,
            now: 0.0,
            eggs: BTreeMap::new(),
            nests: vec![None; config.nests],
            waiting: VecDeque::new(),
            busy: 0,
            money: 1000.0,
            wood: config.nests as f64 * WOOD_A_DAY * WOOD_DAYS,
            wood_coming: 0.0,
            hatchlings: Vec::new(),
            days: Vec::new(),
            totals: Totals::default(),
            lessons: lessons[lessons.len().saturating_sub(config.window)..]
                .iter()
                .cloned()
                .collect(),
            retrain_due: false,
            trainings: 0,
            next_id: 1,
            egg_rng: Rng::new(config.seed),
            policy_rng: Rng::new(config.seed ^ 0x5EED),
            config,
        }
    }

    /// Lets everything happen up to this time. Stops early when it is time to train again.
    pub fn advance_to(&mut self, until: f64) {
        while !self.retrain_due {
            let Some((time, event)) = self.queue.next_before(until) else {
                self.now = self.now.max(until);
                return;
            };
            self.now = time;
            match event {
                Event::Arrival => self.arrive(),
                Event::Due(id) => {
                    if self.eggs.contains_key(&id) {
                        self.waiting.push_back(id);
                    }
                }
                Event::Checked(id) => self.checked(id),
                Event::Hatch(id) => self.hatch(id),
                Event::Delivery(wood) => {
                    self.wood += wood;
                    self.wood_coming -= wood;
                }
                Event::Evening => self.evening(),
            }
            self.send_keepers();
        }
    }

    /// The eggs to learn from, when it is time to train again. Answer with `trained`.
    pub fn lessons(&self) -> Option<Vec<Row>> {
        self.retrain_due
            .then(|| self.lessons.iter().cloned().collect())
    }

    pub fn trained(&mut self, model: Arc<Ensemble>) {
        self.model = model;
        self.retrain_due = false;
        self.trainings += 1;
        let ids: Vec<u32> = self.eggs.keys().copied().collect();
        for id in ids {
            self.judge(id);
        }
    }

    /// Changes settings while the hatchery runs. The seed only matters at the start.
    pub fn reconfigure(&mut self, config: Config) {
        for id in self.nests.drain(config.nests.min(self.nests.len())..) {
            if let Some(egg) = id.and_then(|id| self.eggs.get_mut(&id)) {
                egg.nest = None;
            }
        }
        self.nests.resize(config.nests, None);
        self.config = config;
    }

    fn arrive(&mut self) {
        let next = self.now + self.egg_rng.wait(self.config.eggs_a_day);
        self.queue.plan(next, Event::Arrival);

        let shift = self.config.drift * self.now / 100.0;
        let (truth, fate) = self.generator.egg(shift, &mut self.egg_rng);
        let mut known = truth.clone();
        known[..CHECKS].fill(f64::NAN);
        let id = self.next_id;
        self.next_id += 1;
        self.money -= EGG_COST;
        self.eggs.insert(
            id,
            Egg {
                id,
                arrived: self.now,
                truth,
                known,
                fate,
                rounds: 0,
                opinions: Vec::new(),
                learner: Vec::new(),
                nest: None,
                warm: 0.0,
                luck: self.egg_rng.unit(),
                skips: (0..CHECKS)
                    .map(|_| self.egg_rng.unit() < self.config.skip_chance)
                    .collect(),
            },
        );
        self.judge(id);
        self.queue.plan(self.now + ROUND_DAYS[0], Event::Due(id));
        self.queue.plan(self.now + DAYS_TO_HATCH, Event::Hatch(id));
    }

    /// Asks the model about an egg, with what the keepers know now.
    fn judge(&mut self, id: u32) {
        let egg = self.eggs.get_mut(&id).expect("only judges eggs in here");
        // Other policies do not look at the model, but the screen does.
        egg.opinions.push((self.now, self.model.shares(&egg.known)));
        egg.learner.push(self.learner.shares(&egg.known));
    }

    /// Gives waiting eggs to keepers who have nothing to do.
    fn send_keepers(&mut self) {
        while self.busy < self.config.keepers {
            let Some(id) = self.waiting.pop_front() else {
                return;
            };
            if self.eggs.contains_key(&id) {
                self.busy += 1;
                let done = self.now + 1.0 / ROUNDS_A_DAY;
                self.queue.plan(done, Event::Checked(id));
            }
        }
    }

    fn checked(&mut self, id: u32) {
        self.busy -= 1;
        let Some(egg) = self.eggs.get_mut(&id) else {
            return; // it hatched during the checkup
        };
        let first = if egg.rounds == 0 {
            0
        } else {
            STAGES[egg.rounds - 1]
        };
        for score in first..STAGES[egg.rounds] {
            if !egg.skips[score] {
                egg.known[score] = egg.truth[score];
            }
        }
        egg.rounds += 1;
        if let Some(days) = ROUND_DAYS.get(egg.rounds) {
            let due = (egg.arrived + days).max(self.now);
            self.queue.plan(due, Event::Due(id));
        }
        self.judge(id);
        let egg = &self.eggs[&id];
        let judged = &mut self.totals.judged[egg.rounds];
        judged.0 += 1;
        judged.1 += usize::from(most_likely(egg.shares()) == egg.fate);
    }

    /// How well an amount of warmth works, from 0 to 1.
    fn warmth_effect(&self, days: f64) -> f64 {
        (days / self.config.warm_days).min(1.0)
    }

    fn hatch(&mut self, id: u32) {
        let egg = self.eggs.remove(&id).expect("an egg hatches once");
        if let Some(nest) = egg.nest {
            self.nests[nest] = None;
        }
        let chance = self.config.care_effect * self.warmth_effect(egg.warm);
        let saved = egg.fate == FRAIL && egg.luck < chance;
        let outcome = if saved { THRIVING } else { egg.fate };

        let guesses = [egg.learner_shares(), egg.shares()];
        let right = guesses.map(|shares| most_likely(shares) == egg.fate);
        self.totals.last_guesses.push(right);
        if egg.warm == 0.0 {
            // Care changes outcomes, so only eggs without it show what the scores mean.
            self.learner.hatched(&egg.known, outcome);
        }

        self.money += PRICES[outcome];
        self.totals.hatched[outcome] += 1;
        self.totals.saved += usize::from(saved);
        if egg.warm > 0.0 {
            self.totals.warmed += 1;
            self.totals.warmed_frail += usize::from(egg.fate == FRAIL);
        } else if self.config.retrain_every > 0 {
            // Care changes outcomes, so only eggs without it show what the scores mean.
            let row = (self.model.filled(&egg.known), outcome);
            self.lessons.push_back(row);
            while self.lessons.len() > self.config.window {
                self.lessons.pop_front();
            }
        }
        self.hatchlings.push(Hatchling {
            egg,
            outcome,
            day: self.now,
        });
    }

    fn evening(&mut self) {
        self.queue.plan(self.now + 1.0, Event::Evening);
        self.money -= WAGE * self.config.keepers as f64;

        self.wood *= 1.0 - DAMP;
        for id in self.nests.iter().flatten() {
            if self.wood >= WOOD_A_DAY {
                self.wood -= WOOD_A_DAY;
                self.eggs.get_mut(id).expect("nests hold eggs").warm += 1.0;
            }
        }
        self.empty_nests();
        self.order_wood();
        self.fill_nests();

        self.days.push(Day {
            day: self.now,
            money: self.money,
            wood: self.wood,
            waiting: self.waiting.len(),
            hatched: self.totals.hatched,
            saved: self.totals.saved,
        });
        let every = self.config.retrain_every;
        self.retrain_due = every > 0 && self.days.len().is_multiple_of(every);
    }

    /// Takes out eggs that are warm enough, as more days would not help them.
    fn empty_nests(&mut self) {
        for nest in &mut self.nests {
            let Some(egg) = nest.and_then(|id| self.eggs.get_mut(&id)) else {
                continue;
            };
            if egg.warm >= self.config.warm_days {
                egg.nest = None;
                *nest = None;
            }
        }
    }

    fn order_wood(&mut self) {
        if self.config.policy == Policy::Nobody {
            return;
        }
        let vendor = self.config.vendor;
        let a_day = self.config.nests as f64 * WOOD_A_DAY;
        let wanted = a_day * (WOOD_DAYS + vendor.days());
        let missing = wanted - self.wood - self.wood_coming;
        // Orders come in loads of at least two days.
        if missing >= 2.0 * a_day && a_day > 0.0 {
            self.money -= missing * vendor.price();
            self.wood_coming += missing;
            let arrives = self.now + vendor.days();
            self.queue.plan(arrives, Event::Delivery(missing));
        }
    }

    /// Gives every free nest to the egg this policy wants there. It stays until it is warm enough.
    fn fill_nests(&mut self) {
        for nest in 0..self.nests.len() {
            if self.nests[nest].is_some() {
                continue;
            }
            let Some(id) = self.choose() else {
                return;
            };
            self.nests[nest] = Some(id);
            self.eggs.get_mut(&id).expect("chosen from the eggs").nest = Some(nest);
        }
    }

    fn choose(&mut self) -> Option<u32> {
        // An egg about to hatch gets no warm day anymore.
        let days_left = |egg: &Egg| (egg.arrived + DAYS_TO_HATCH - self.now).floor();
        let free: Vec<&Egg> = self
            .eggs
            .values()
            .filter(|egg| egg.nest.is_none() && days_left(egg) >= 1.0)
            .filter(|egg| egg.warm < self.config.warm_days)
            .collect();
        let effect = |egg: &Egg| self.warmth_effect(egg.warm + days_left(egg));
        let best = |worth: &dyn Fn(&Egg) -> f64| {
            free.iter()
                .map(|egg| (worth(egg), egg.id))
                .filter(|(worth, _)| *worth > 0.0)
                .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
                .map(|(_, id)| id)
        };

        match self.config.policy {
            Policy::Nobody => None,
            Policy::Random if free.is_empty() => None,
            Policy::Random => Some(free[self.policy_rng.below(free.len())].id),
            Policy::Oldest => free.first().map(|egg| egg.id),
            Policy::Model | Policy::Retrained => best(&|egg| {
                let frail = egg.shares()[FRAIL];
                if frail < self.config.min_frail {
                    return 0.0;
                }
                frail * effect(egg)
            }),
            Policy::Learner => best(&|egg| {
                let frail = egg.learner_shares()[FRAIL];
                if frail < self.config.min_frail {
                    return 0.0;
                }
                frail * effect(egg)
            }),
            Policy::Perfect => best(&|egg| {
                let frail = if egg.fate == FRAIL { 1.0 } else { 0.0 };
                frail * effect(egg)
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data, tree::Params};

    fn parts() -> (Arc<Generator>, Arc<Ensemble>, Vec<Row>) {
        let rows = data::load("data/dragons").unwrap().hatched;
        let params = Params {
            max_depth: 6,
            min_leaf: 3,
            max_features: 5,
        };
        let model = Ensemble::fit(&rows, 10, &params, &mut Rng::new(7));
        (Arc::new(Generator::fit(&rows)), Arc::new(model), rows)
    }

    #[test]
    fn policies_meet_the_same_eggs_and_better_knowledge_saves_more() {
        let (generator, model, rows) = parts();
        let run = |policy| {
            let config = Config {
                policy,
                ..Config::default()
            };
            let mut sim = Simulation::new(config, generator.clone(), model.clone(), &rows);
            sim.advance_to(150.0);
            sim
        };
        let sims = Policy::ALL.map(run);
        let fates = |sim: &Simulation| -> Vec<(u32, usize)> {
            sim.hatchlings
                .iter()
                .map(|hatchling| (hatchling.egg.id, hatchling.egg.fate))
                .collect()
        };
        assert!(sims.iter().all(|sim| fates(sim) == fates(&sims[0])));

        let [nobody, random, _, chosen, _, learner, perfect] = sims.map(|sim| sim.totals.saved);
        assert_eq!(nobody, 0);
        assert!(random < chosen && chosen <= perfect);
        assert!(random < learner && learner <= perfect);
    }

    #[test]
    fn nests_and_eggs_agree_and_nothing_is_lost() {
        let (generator, model, rows) = parts();
        let mut sim = Simulation::new(Config::default(), generator, model, &rows);
        for step in 1..400 {
            if step == 200 {
                let nests = 4;
                sim.reconfigure(Config {
                    nests,
                    ..sim.config.clone()
                });
            }
            sim.advance_to(step as f64 / 4.0);
            for (nest, id) in sim.nests.iter().enumerate() {
                if let Some(id) = id {
                    assert_eq!(sim.eggs[id].nest, Some(nest));
                }
            }
            let nested = sim.eggs.values().filter(|egg| egg.nest.is_some()).count();
            assert_eq!(nested, sim.nests.iter().flatten().count());
            assert!(sim.busy <= sim.config.keepers && sim.wood >= 0.0);
            assert_eq!(
                sim.eggs.len() + sim.hatchlings.len() + 1,
                sim.next_id as usize
            );
        }
    }

    #[test]
    fn waits_for_a_new_model_when_training_is_due() {
        let (generator, model, rows) = parts();
        let config = Config {
            retrain_every: 20,
            ..Config::default()
        };
        let mut sim = Simulation::new(config, generator, model.clone(), &rows);
        sim.advance_to(50.0);
        assert_eq!(sim.now, 20.0);
        let lessons = sim.lessons().unwrap();
        assert_eq!(lessons.len(), sim.config.window);
        assert!(
            lessons
                .iter()
                .all(|(egg, _)| egg.iter().all(|v| !v.is_nan()))
        );
        sim.trained(model);
        sim.advance_to(30.0);
        assert_eq!((sim.now, sim.trainings), (30.0, 1));
    }
}
