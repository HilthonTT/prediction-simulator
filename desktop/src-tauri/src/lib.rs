//! The desktop app: runs the models and the hatchery, and answers the window's questions.

pub mod compare;
pub mod forest;
pub mod hatchery;
pub mod models;
pub mod world;

use compare::{Comparison, Progress, Rule};
use decision_simulator::data::Shares;
use forest::{ForestView, TreeView};
use hatchery::{EggView, Hatchery, Line, Settings, Snapshot, Why};
use models::{DecisionMap, ModelsView};
use std::sync::{Mutex, OnceLock};
use tauri::State;
use world::World;

/// Everything the window can ask about.
#[derive(Default)]
pub struct App {
    world: OnceLock<World>,
    hatchery: Mutex<Option<Hatchery>>,
    comparison: Comparison,
}

impl App {
    /// Trains the models the first time, which takes a moment.
    pub fn world(&self) -> &World {
        self.world.get_or_init(World::load)
    }

    /// Starts over and goes on until the given day. The same seed brings the same eggs.
    pub fn start(&self, settings: &Settings, day: f64) -> Snapshot {
        let mut hatchery = Hatchery::new(self.world(), settings);
        hatchery.advance(day);
        let snapshot = hatchery.snapshot();
        *self.hatchery.lock().unwrap() = Some(hatchery);
        snapshot
    }

    fn with_hatchery<T>(&self, work: impl FnOnce(&mut Hatchery) -> T) -> T {
        let mut hatchery = self.hatchery.lock().unwrap();
        work(hatchery.get_or_insert_with(|| Hatchery::new(self.world(), &Settings::default())))
    }

    pub fn tick(&self, days: f64) -> Snapshot {
        self.with_hatchery(|hatchery| {
            hatchery.advance(days);
            hatchery.snapshot()
        })
    }

    pub fn configure(&self, settings: &Settings) -> Snapshot {
        self.with_hatchery(|hatchery| {
            hatchery.configure(settings);
            hatchery.snapshot()
        })
    }

    pub fn egg(&self, id: u32) -> Option<EggView> {
        self.with_hatchery(|hatchery| hatchery.egg(id))
    }

    pub fn log(&self, topic: Option<&str>) -> Vec<Line> {
        self.with_hatchery(|hatchery| hatchery.log(topic))
    }

    pub fn why(&self, id: u32) -> Option<Why> {
        self.with_hatchery(|hatchery| hatchery.why(self.world(), id))
    }

    pub fn what_if(&self, id: u32, scores: &[Option<f64>]) -> Option<Shares> {
        self.with_hatchery(|hatchery| hatchery.what_if(id, scores))
    }

    pub fn forest(&self) -> ForestView {
        forest::view(self.world())
    }

    pub fn tree(&self, tree: usize, path: &[bool], egg: usize) -> Option<TreeView> {
        forest::tree(self.world(), tree, path, egg)
    }

    pub fn models(&self) -> ModelsView {
        models::view(self.world())
    }

    pub fn decision_map(&self, across: usize, up: usize) -> Option<DecisionMap> {
        models::decision_map(self.world(), across, up)
    }

    pub fn compare(&self, settings: &Settings, repeats: usize, days: usize) -> Option<Vec<Rule>> {
        self.comparison
            .run(|| self.world(), settings, repeats, days)
    }

    pub fn compare_progress(&self) -> Progress {
        self.comparison.progress()
    }

    pub fn compare_stop(&self) {
        self.comparison.stop();
    }
}

// The window calls these by name. They run beside it, so it never freezes.

#[tauri::command(async)]
fn start(app: State<App>, settings: Settings, day: f64) -> Snapshot {
    app.start(&settings, day)
}

#[tauri::command(async)]
fn tick(app: State<App>, days: f64) -> Snapshot {
    app.tick(days)
}

#[tauri::command(async)]
fn configure(app: State<App>, settings: Settings) -> Snapshot {
    app.configure(&settings)
}

#[tauri::command(async)]
fn egg(app: State<App>, id: u32) -> Option<EggView> {
    app.egg(id)
}

#[tauri::command(async)]
fn log(app: State<App>, topic: Option<String>) -> Vec<Line> {
    app.log(topic.as_deref())
}

#[tauri::command(async)]
fn why(app: State<App>, id: u32) -> Option<Why> {
    app.why(id)
}

#[tauri::command(async)]
fn what_if(app: State<App>, id: u32, scores: Vec<Option<f64>>) -> Option<Shares> {
    app.what_if(id, &scores)
}

#[tauri::command(async)]
fn forest(app: State<App>) -> ForestView {
    app.forest()
}

#[tauri::command(async)]
fn tree(app: State<App>, tree: usize, path: Vec<bool>, egg: usize) -> Option<TreeView> {
    app.tree(tree, &path, egg)
}

#[tauri::command(async)]
fn models(app: State<App>) -> ModelsView {
    app.models()
}

#[tauri::command(async)]
fn decision_map(app: State<App>, across: usize, up: usize) -> Option<DecisionMap> {
    app.decision_map(across, up)
}

#[tauri::command(async)]
fn compare(app: State<App>, settings: Settings, repeats: usize, days: usize) -> Option<Vec<Rule>> {
    app.compare(&settings, repeats, days)
}

#[tauri::command]
fn compare_progress(app: State<App>) -> Progress {
    app.compare_progress()
}

#[tauri::command]
fn compare_stop(app: State<App>) {
    app.compare_stop();
}

pub fn run() {
    tauri::Builder::default()
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            start,
            tick,
            configure,
            egg,
            log,
            why,
            what_if,
            forest,
            tree,
            models,
            decision_map,
            compare,
            compare_progress,
            compare_stop
        ])
        .run(tauri::generate_context!())
        .expect("the window could not open");
}
