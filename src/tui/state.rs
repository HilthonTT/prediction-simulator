//! Where the app is now, and what each key does.

use super::{keys::Key, replay::Replay};

/// Milliseconds between two steps, from slow to fast.
pub const SPEEDS: [u64; 6] = [400, 200, 100, 50, 25, 12];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Map,
    Nodes,
    Egg,
    Hatchery,
}

pub const VIEWS: [(View, &str); 4] = [
    (View::Map, "Map"),
    (View::Nodes, "Nodes"),
    (View::Egg, "Egg"),
    (View::Hatchery, "Hatchery"),
];

pub struct State {
    pub view: View,
    pub help: bool,
    pub tree: usize,
    /// How many nodes of the current tree are visible.
    pub shown: usize,
    /// How many trees have finished so far. Looking back at an earlier one keeps this.
    pub finished: usize,
    pub paused: bool,
    pub speed: usize,
    /// The way from the root to the node at the top of the node view.
    pub path: Vec<usize>,
    /// The test egg to follow.
    pub egg: usize,
}

impl State {
    pub fn new() -> Self {
        State {
            view: View::Map,
            help: false,
            tree: 0,
            shown: 1,
            finished: 0,
            paused: false,
            speed: 2,
            path: vec![0],
            egg: 0,
        }
    }

    pub fn tree_done(&self, replay: &Replay) -> bool {
        self.shown == replay.trees[self.tree].len()
    }

    pub fn all_done(&self, replay: &Replay) -> bool {
        self.tree + 1 == replay.trees.len() && self.tree_done(replay)
    }

    /// Grows the first tree node by node, and later trees faster and faster.
    pub fn advance(&mut self, replay: &Replay) {
        if self.paused {
            return;
        }
        if !self.tree_done(replay) {
            let step = (self.tree + 1).pow(2);
            self.shown = (self.shown + step).min(replay.trees[self.tree].len());
        } else if !self.all_done(replay) {
            self.tree += 1;
            self.shown = 1;
            self.path = vec![0];
        }
        if self.tree_done(replay) {
            self.finished = self.finished.max(self.tree + 1);
        }
    }

    /// Jumps to a fully grown tree and stays there.
    fn browse(&mut self, tree: usize, replay: &Replay) {
        self.tree = tree.min(replay.trees.len() - 1);
        self.shown = replay.trees[self.tree].len();
        self.finished = self.finished.max(self.tree + 1);
        self.paused = true;
        self.path = vec![0];
    }

    fn show(&mut self, view: View, replay: &Replay) {
        self.view = view;
        if view == View::Egg {
            self.browse(self.tree, replay); // an egg needs a whole tree to go through
        }
    }

    /// Goes some tabs to the right, and around at the end.
    fn turn(&mut self, tabs: usize, replay: &Replay) {
        let now = VIEWS.iter().position(|(view, _)| *view == self.view);
        let next = (now.unwrap_or(0) + tabs) % VIEWS.len();
        self.show(VIEWS[next].0, replay);
    }

    /// Moves the node view down to the yes or no side, if that node has grown.
    fn descend(&mut self, yes: bool, replay: &Replay) {
        self.paused = true;
        let node = self.path[self.path.len() - 1];
        if let Some(question) = &replay.trees[self.tree][node].question {
            let child = if yes { node + 1 } else { question.right };
            if child < self.shown {
                self.path.push(child);
            }
        }
    }

    fn play_or_pause(&mut self, replay: &Replay) {
        if self.all_done(replay) {
            *self = State {
                view: self.view,
                speed: self.speed,
                egg: self.egg,
                ..State::new()
            };
        } else {
            self.paused = !self.paused;
        }
    }

    /// Reacts to a key. Returns false to quit.
    pub fn press(&mut self, key: Key, replay: &Replay) -> bool {
        if key == Key::Char(3) {
            return false; // Ctrl+C
        }
        if self.help {
            self.help = false; // any key closes the help
            return true;
        }

        match (key, self.view) {
            (Key::Char(b'q'), _) => return false,
            (Key::Char(b'?' | b'h'), _) => self.help = true,
            (Key::Char(b'\t'), _) => self.turn(1, replay),
            (Key::BackTab, _) => self.turn(VIEWS.len() - 1, replay),
            (Key::Char(digit @ b'1'..=b'4'), _) => {
                self.show(VIEWS[usize::from(digit - b'1')].0, replay)
            }
            (Key::Char(b'+' | b'='), _) => self.speed = (self.speed + 1).min(SPEEDS.len() - 1),
            (Key::Char(b'-'), _) => self.speed = self.speed.saturating_sub(1),
            (Key::Char(b' '), View::Map | View::Nodes) => self.play_or_pause(replay),

            (Key::Left, View::Nodes) => self.descend(true, replay),
            (Key::Right, View::Nodes) => self.descend(false, replay),
            (Key::Up, View::Nodes) => {
                self.path.truncate((self.path.len() - 1).max(1));
                self.paused = true;
            }

            (Key::Up, View::Egg) => self.egg = self.egg.saturating_sub(1),
            (Key::Down, View::Egg) => self.egg = (self.egg + 1).min(replay.eggs.len() - 1),
            (_, View::Hatchery) => {}
            (Key::Right, _) => self.browse(self.tree + 1, replay),
            (Key::Left, _) => self.browse(self.tree.saturating_sub(1), replay),
            (Key::Char(b'n'), _) => self.browse(self.tree + 1, replay),
            (Key::Char(b'p'), _) => self.browse(self.tree.saturating_sub(1), replay),
            _ => {}
        }
        true
    }
}
