use super::{
    care::{Belief, was_frail},
    generator::Generator,
    log::{Entry, Happening},
    queue::Queue,
};
use crate::{
    data::{
        CHECKS, CLASSES, FRAIL, NEST_BOND, NEST_BONDS, Row, STAGES, Shares, THRIVING, most_likely,
    },
    ensemble::Ensemble,
    network::Learner,
    rng::Rng,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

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
    /// The model, but an egg only gets a nest if that should earn more than its wood costs.
    Worth,
    /// The same, but it has to find out how well care works by trying.
    Explorer,
    /// Knows the real outcome of every egg, and how well care works. Shows the most coins that
    /// anyone could earn.
    Perfect,
}

impl Policy {
    pub const ALL: [Policy; 9] = [
        Policy::Nobody,
        Policy::Random,
        Policy::Oldest,
        Policy::Model,
        Policy::Retrained,
        Policy::Learner,
        Policy::Worth,
        Policy::Explorer,
        Policy::Perfect,
    ];

    /// How to type it.
    pub fn id(self) -> &'static str {
        match self {
            Policy::Nobody => "nobody",
            Policy::Random => "random",
            Policy::Oldest => "oldest",
            Policy::Model => "model",
            Policy::Retrained => "retrained",
            Policy::Learner => "learner",
            Policy::Worth => "worth",
            Policy::Explorer => "explorer",
            Policy::Perfect => "perfect",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Policy::Nobody => "No warm nests",
            Policy::Random => "Random eggs",
            Policy::Oldest => "Oldest eggs first",
            Policy::Model => "Model picks",
            Policy::Retrained => "Retrained model",
            Policy::Learner => "Learner picks",
            Policy::Worth => "Worth the wood",
            Policy::Explorer => "Explorer picks",
            Policy::Perfect => "Perfect knowledge",
        }
    }
}

/// What to learn from eggs that had a warm nest. Care may have changed how they hatched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmLessons {
    /// Nothing. But the nests go to frail eggs, so those become rare among the examples.
    Skip,
    /// How they hatched. Then the scores of a saved egg seem to mean that it thrives.
    Naive,
    /// What they would have been without a nest, as far as anyone can tell.
    Correct,
}

impl WarmLessons {
    pub const ALL: [WarmLessons; 3] = [WarmLessons::Skip, WarmLessons::Naive, WarmLessons::Correct];

    /// How to type it.
    pub fn name(self) -> &'static str {
        match self {
            WarmLessons::Skip => "skip",
            WarmLessons::Naive => "naive",
            WarmLessons::Correct => "correct",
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
    /// How much better care works for an imprinted egg than for one without a nest bond. The
    /// average frail egg keeps the effect above.
    pub care_spread: f64,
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
    pub warm_lessons: WarmLessons,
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
            care_spread: 0.0,
            warm_days: 5.0,
            skip_chance: 0.03,
            vendor: Vendor::Caravan,
            drift: 0.0,
            retrain_every: 0,
            window: 400,
            warm_lessons: WarmLessons::Skip,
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

    /// Its nest bond, from 0 for none to 3 for imprinted.
    pub fn bond(&self) -> usize {
        self.known[NEST_BOND] as usize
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
    /// Everything that happened, oldest first.
    pub log: Vec<Entry>,
    /// How well care seems to work for each nest bond.
    pub care: [Belief; NEST_BONDS.len()],
    /// The effects the explorer goes by today.
    tries: [f64; NEST_BONDS.len()],
    /// The newest eggs with a known outcome, for the next training.
    lessons: VecDeque<Row>,
    retrain_due: bool,
    pub trainings: usize,
    next_id: u32,
    egg_rng: Rng,
    policy_rng: Rng,
    lesson_rng: Rng,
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
            log: Vec::new(),
            care: Default::default(),
            tries: Default::default(),
            lessons: lessons[lessons.len().saturating_sub(config.window)..]
                .iter()
                .cloned()
                .collect(),
            retrain_due: false,
            trainings: 0,
            next_id: 1,
            egg_rng: Rng::new(config.seed),
            policy_rng: Rng::new(config.seed ^ 0x5EED),
            lesson_rng: Rng::new(config.seed ^ 0x1E55),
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
                    self.note(None, Happening::Delivered { wood });
                }
                Event::Evening => self.evening(),
            }
            self.send_keepers();
        }
    }

    fn note(&mut self, egg: Option<u32>, what: Happening) {
        let time = self.now;
        self.log.push(Entry { time, egg, what });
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
        let eggs = self.lessons.len();
        self.note(None, Happening::Trained { eggs });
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
        self.note(Some(id), Happening::Arrived);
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
        let (round, shares) = (egg.rounds, *self.judged_by(egg));
        let guess = most_likely(&shares);
        let share = shares[guess];
        self.note(
            Some(id),
            Happening::Checked {
                round,
                guess,
                share,
            },
        );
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
        let chance = self.care_for(egg.bond()) * self.warmth_effect(egg.warm);
        let saved = egg.fate == FRAIL && egg.luck < chance;
        let outcome = if saved { THRIVING } else { egg.fate };

        let guesses = [egg.learner_shares(), egg.shares()];
        let right = guesses.map(|shares| most_likely(shares) == egg.fate);
        self.totals.last_guesses.push(right);
        if let Some(label) = self.lesson(&egg, outcome) {
            self.learner.hatched(&egg.known, label);
            if self.config.retrain_every > 0 {
                self.lessons
                    .push_back((self.model.filled(&egg.known), label));
                while self.lessons.len() > self.config.window {
                    self.lessons.pop_front();
                }
            }
        }

        self.note(Some(id), Happening::Hatched { outcome, saved });
        self.money += PRICES[outcome];
        self.totals.hatched[outcome] += 1;
        self.totals.saved += usize::from(saved);
        if egg.warm > 0.0 {
            self.totals.warmed += 1;
            self.totals.warmed_frail += usize::from(egg.fate == FRAIL);
            let (shares, warmth) = (*self.judged_by(&egg), self.warmth_effect(egg.warm));
            self.care[egg.bond()].learn(&shares, warmth, outcome);
        }
        self.hatchlings.push(Hatchling {
            egg,
            outcome,
            day: self.now,
        });
    }

    /// The outcome to learn from an egg, if any.
    fn lesson(&mut self, egg: &Egg, outcome: usize) -> Option<usize> {
        if egg.warm == 0.0 {
            return Some(outcome);
        }
        match self.config.warm_lessons {
            WarmLessons::Skip => None,
            WarmLessons::Naive => Some(outcome),
            // Only an egg that thrives can owe that to its nest.
            WarmLessons::Correct if outcome == THRIVING => {
                let saved = self.care[egg.bond()].average() * self.warmth_effect(egg.warm);
                let frail = was_frail(self.judged_by(egg), saved);
                let was_frail = self.lesson_rng.unit() < frail;
                Some(if was_frail { FRAIL } else { THRIVING })
            }
            WarmLessons::Correct => Some(outcome),
        }
    }

    /// The last guess of whoever hands out the nests. Rules without a guess use the model's.
    pub fn judged_by<'a>(&self, egg: &'a Egg) -> &'a Shares {
        if self.config.policy == Policy::Learner {
            egg.learner_shares()
        } else {
            egg.shares()
        }
    }

    /// The chance that enough warm days save a frail egg with this nest bond.
    pub fn care_for(&self, bond: usize) -> f64 {
        let usual = self.generator.average_bond(FRAIL);
        let closer = (bond as f64 - usual) / (NEST_BONDS.len() - 1) as f64;
        (self.config.care_effect + self.config.care_spread * closer).clamp(0.0, 1.0)
    }

    /// The care effect that the rule goes by.
    pub fn expected_care(&self, bond: usize) -> f64 {
        match self.config.policy {
            Policy::Explorer => self.care[bond].average(),
            Policy::Perfect => self.care_for(bond),
            _ => self.config.care_effect,
        }
    }

    /// Days in which this egg can still get warm. An egg about to hatch has none.
    fn days_left(&self, egg: &Egg) -> f64 {
        (egg.arrived + DAYS_TO_HATCH - self.now).floor()
    }

    /// Coins a nest should bring in for an egg, less the wood it burns.
    pub fn worth(&self, egg: &Egg, frail: f64, care: f64) -> f64 {
        let days = (self.config.warm_days - egg.warm).min(self.days_left(egg));
        let days = days.max(0.0);
        let warmer = self.warmth_effect(egg.warm + days) - self.warmth_effect(egg.warm);
        let saved = frail * care * warmer * (PRICES[THRIVING] - PRICES[FRAIL]);
        saved - days * WOOD_A_DAY * self.config.vendor.price()
    }

    fn evening(&mut self) {
        self.queue.plan(self.now + 1.0, Event::Evening);
        self.money -= WAGE * self.config.keepers as f64;

        self.wood *= 1.0 - DAMP;
        let mut cold = 0;
        for id in self.nests.iter().flatten() {
            if self.wood >= WOOD_A_DAY {
                self.wood -= WOOD_A_DAY;
                self.eggs.get_mut(id).expect("nests hold eggs").warm += 1.0;
            } else {
                cold += 1;
            }
        }
        if cold > 0 {
            self.note(None, Happening::Cold { nests: cold });
        }
        self.empty_nests();
        if self.config.policy == Policy::Explorer {
            // Thompson sampling: act on one possible effect a day. What it is unsure about gets
            // tried now and then, and what surely does not work is left alone.
            let rng = &mut self.policy_rng;
            self.tries = self.care.each_ref().map(|belief| belief.draw(rng));
        }
        self.fill_nests();
        self.order_wood();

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
        for nest in 0..self.nests.len() {
            let Some(egg) = self.nests[nest].and_then(|id| self.eggs.get_mut(&id)) else {
                continue;
            };
            if egg.warm >= self.config.warm_days {
                egg.nest = None;
                let id = self.nests[nest].take();
                self.note(id, Happening::Warmed);
            }
        }
    }

    fn order_wood(&mut self) {
        let vendor = self.config.vendor;
        // Empty nests stay cold.
        let a_day = self.nests.iter().flatten().count() as f64 * WOOD_A_DAY;
        let wanted = a_day * (WOOD_DAYS + vendor.days());
        let missing = wanted - self.wood - self.wood_coming;
        // Orders come in loads of at least two days.
        if missing >= 2.0 * a_day && a_day > 0.0 {
            let coins = missing * vendor.price();
            self.money -= coins;
            let wood = missing;
            self.note(None, Happening::Ordered { wood, coins });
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
            let egg = self.eggs.get_mut(&id).expect("chosen from the eggs");
            egg.nest = Some(nest);
            let frail = self.judged_by(&self.eggs[&id])[FRAIL];
            self.note(Some(id), Happening::Nested { nest, frail });
        }
    }

    fn choose(&mut self) -> Option<u32> {
        let free: Vec<&Egg> = self
            .eggs
            .values()
            .filter(|egg| egg.nest.is_none() && self.days_left(egg) >= 1.0)
            .filter(|egg| egg.warm < self.config.warm_days)
            .collect();
        let effect = |egg: &Egg| self.warmth_effect(egg.warm + self.days_left(egg));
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
            Policy::Worth => best(&|egg| {
                let care = self.config.care_effect;
                self.worth(egg, egg.shares()[FRAIL], care)
            }),
            Policy::Explorer => best(&|egg| {
                let care = self.tries[egg.bond()];
                self.worth(egg, egg.shares()[FRAIL], care)
            }),
            Policy::Perfect => best(&|egg| {
                let frail = if egg.fate == FRAIL { 1.0 } else { 0.0 };
                self.worth(egg, frail, self.care_for(egg.bond()))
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

        let [nobody, random, _, chosen, _, learner, _, _, perfect] =
            sims.map(|sim| sim.totals.saved);
        assert_eq!(nobody, 0);
        assert!(random < chosen && chosen <= perfect);
        assert!(random < learner && learner <= perfect);
    }

    #[test]
    fn nests_stay_empty_when_care_costs_more_than_it_saves() {
        let (generator, model, rows) = parts();
        let run = |policy| {
            let config = Config {
                policy,
                care_effect: 0.0,
                ..Config::default()
            };
            let mut sim = Simulation::new(config, generator.clone(), model.clone(), &rows);
            sim.advance_to(200.0);
            sim
        };
        assert_eq!(run(Policy::Worth).totals.warmed, 0);
        // It has to try a few before it knows.
        let explorer = run(Policy::Explorer).totals.warmed;
        assert!(explorer > 0 && explorer < run(Policy::Model).totals.warmed / 3);
    }

    #[test]
    fn the_explorer_finds_out_which_eggs_care_helps() {
        let (generator, model, rows) = parts();
        let run = |policy, seed| {
            let config = Config {
                seed,
                policy,
                care_effect: 0.3,
                care_spread: 0.6,
                ..Config::default()
            };
            let mut sim = Simulation::new(config, generator.clone(), model.clone(), &rows);
            sim.advance_to(300.0);
            sim
        };
        let sim = run(Policy::Explorer, 1);
        assert!(sim.care_for(0) < sim.care_for(3));
        assert!(sim.care[0].average() + 0.2 < sim.care[3].average());

        let coins = |policy| -> f64 { (1..=5).map(|seed| run(policy, seed).money).sum() };
        assert!(coins(Policy::Explorer) > coins(Policy::Worth));
        assert!(coins(Policy::Perfect) > coins(Policy::Explorer));
    }

    #[test]
    fn warmed_eggs_teach_what_they_are_told_to() {
        let (generator, model, rows) = parts();
        let run = |warm_lessons| {
            let config = Config {
                warm_lessons,
                ..Config::default()
            };
            let mut sim = Simulation::new(config, generator.clone(), model.clone(), &rows);
            sim.advance_to(150.0);
            sim
        };
        let skip = run(WarmLessons::Skip);
        assert_eq!(
            skip.learner.seen + skip.totals.warmed,
            skip.hatchlings.len()
        );

        // Over all warmed eggs, the corrected labels hold about as many frail eggs as there were.
        let mut sim = run(WarmLessons::Correct);
        assert_eq!(sim.learner.seen, sim.hatchlings.len());
        let hatchlings = std::mem::take(&mut sim.hatchlings);
        let warmed = hatchlings.iter().filter(|h| h.egg.warm > 0.0);
        let labels = warmed.map(|h| sim.lesson(&h.egg, h.outcome));
        let frail = labels.filter(|label| *label == Some(FRAIL)).count();
        assert!(frail.abs_diff(sim.totals.warmed_frail) < sim.totals.warmed / 8);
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
    fn the_log_tells_the_whole_story_in_order() {
        let (generator, model, rows) = parts();
        let mut sim = Simulation::new(Config::default(), generator, model, &rows);
        sim.advance_to(90.0);
        assert!(sim.log.is_sorted_by(|a, b| a.time <= b.time));
        let count = |wanted: fn(&Happening) -> bool| {
            sim.log.iter().filter(|entry| wanted(&entry.what)).count()
        };
        assert_eq!(
            count(|w| *w == Happening::Arrived),
            sim.next_id as usize - 1
        );
        let hatched = count(|w| matches!(w, Happening::Hatched { .. }));
        assert_eq!(hatched, sim.hatchlings.len());
        let saved = count(|w| matches!(w, Happening::Hatched { saved: true, .. }));
        assert_eq!(saved, sim.totals.saved);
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
