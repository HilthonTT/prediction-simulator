//! A terminal app to watch the forest grow and look inside its trees.

mod canvas;
mod chart;
mod egg;
mod hatchery;
mod keys;
mod map;
mod nodes;
mod replay;
mod screen;
mod state;

use crate::{
    data::{CLASSES, Row},
    forest::RandomForest,
    tree::majority,
};
use canvas::{ACCENT, BOLD, Canvas, Color, GREY, PLAIN, Rect, SELECTED, Style, colored};
use hatchery::Live;
use replay::Replay;
use screen::Screen;
use state::{SPEEDS, State, VIEWS, View};
use std::{
    error::Error,
    io::{self, IsTerminal, Read, Write},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

/// One color per class, chosen to stay distinct for colorblind readers.
const COLORS: [Color; CLASSES.len()] = [(0, 168, 136), (231, 102, 36), (51, 140, 237)];
const MIXED: Color = (120, 120, 120);
const NEWEST: Color = (239, 239, 239);

const MIN_WIDTH: usize = 80;
/// Lines the map view needs besides the tree itself.
const OTHER_LINES: usize = 15;
/// The list beside the main view only shows on screens at least this wide.
const LIST_FROM_WIDTH: usize = 100;
const LIST_WIDTH: usize = 20;

const HELP: [(&str, &str); 15] = [
    ("1 to 4", "go to the map, the nodes, an egg or the hatchery"),
    ("tab", "next tab"),
    ("space", "pause or go on, and start over at the end"),
    ("+ -", "faster or slower"),
    ("n p", "next or previous tree"),
    ("? q", "this help, quit"),
    ("", ""),
    ("Map", "← → also change the tree"),
    ("Nodes", "← follows yes, → follows no, ↑ goes back up"),
    ("Egg", "↑ ↓ change the egg, ← → the tree"),
    (
        "Hatchery",
        "← → change the rule, ↑ ↓ the nests, f filters the log",
    ),
    (
        "",
        "c lets care depend on the nest bond, r brings other eggs",
    ),
    ("", ""),
    (
        "",
        "Each question sends eggs left for yes and right for no.",
    ),
    ("", "A leaf answers with its most common outcome."),
];

fn draw(replay: &Replay, live: &Live, state: &State, (width, height): (usize, usize)) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    let screen = canvas.area;
    let min_height = replay.levels + OTHER_LINES;
    if width < MIN_WIDTH || height < min_height {
        canvas.text(
            screen,
            0,
            &format!("Needs {MIN_WIDTH}x{min_height},"),
            PLAIN,
        );
        canvas.text(screen, 1, &format!("this is {width}x{height}."), PLAIN);
        return canvas;
    }

    let (top, rest) = screen.split_top(1);
    let (mut body, bottom) = rest.split_top(height - 2);
    draw_tabs(&mut canvas, top, replay, live, state);
    draw_keys(&mut canvas, bottom, state);

    if width >= LIST_FROM_WIDTH {
        let (list, main) = body.split_left(LIST_WIDTH);
        match state.view {
            View::Hatchery => hatchery::draw_rules(&mut canvas, list, live),
            _ => draw_list(&mut canvas, list, replay, state),
        }
        body = main;
    }
    match state.view {
        View::Map => {
            // Two lines per level if they fit, and the chart gets what is left.
            let roomy = 2 * replay.levels + 3;
            let compact = replay.levels + 3;
            let fits = body.height >= roomy + 8;
            let (map_area, chart_area) = body.split_top(if fits { roomy } else { compact });
            map::draw(&mut canvas, map_area, replay, state);
            chart::draw(&mut canvas, chart_area, replay, state);
        }
        View::Nodes => nodes::draw(&mut canvas, body, replay, state),
        View::Egg => egg::draw(&mut canvas, body, replay, state),
        View::Hatchery => hatchery::draw(&mut canvas, body, live),
    }
    if state.help {
        draw_help(&mut canvas);
    }
    canvas
}

/// The name, the tabs, and on the right what is going on.
fn draw_tabs(canvas: &mut Canvas, area: Rect, replay: &Replay, live: &Live, state: &State) {
    let mut x = canvas.text(area, 0, " Dragon eggs  ", BOLD);
    for (i, (view, name)) in VIEWS.iter().enumerate() {
        let style = if *view == state.view {
            SELECTED
        } else {
            colored(GREY)
        };
        let after = area.split_left(x - area.x).1;
        x = canvas.text(after, 0, &format!(" {} {name} ", i + 1), style);
    }

    let status = if state.view == View::Hatchery {
        if live.paused {
            "‖ paused"
        } else {
            "▶ running"
        }
    } else if state.all_done(replay) {
        "✓ done"
    } else if state.paused {
        "‖ paused"
    } else {
        "▶ growing"
    };
    let status = format!("{status}   speed {}/{} ", state.speed + 1, SPEEDS.len());
    let right = area.split_left(area.width - status.chars().count()).1;
    canvas.text(right, 0, &status, PLAIN);
}

/// The keys that matter in this view.
fn draw_keys(canvas: &mut Canvas, area: Rect, state: &State) {
    let keys: &[(&str, &str)] = match state.view {
        View::Map => &[("space", "pause"), ("←→", "tree"), ("+-", "speed")],
        View::Nodes => &[
            ("←", "yes"),
            ("→", "no"),
            ("↑", "up"),
            ("n p", "tree"),
            ("space", "pause"),
        ],
        View::Egg => &[("↑↓", "egg"), ("←→", "tree")],
        View::Hatchery => &[
            ("←→", "rule"),
            ("↑↓", "nests"),
            ("f", "filter"),
            ("space", "pause"),
            ("r", "again"),
        ],
    };
    let always = [("tab", "view"), ("?", "help"), ("q", "quit")];

    let mut pieces: Vec<(&str, Style)> = Vec::new();
    for (key, meaning) in keys.iter().chain(&always) {
        let key_style = Style {
            bold: true,
            ..colored(ACCENT)
        };
        pieces.extend([(" ", PLAIN), (*key, key_style), (" ", PLAIN)]);
        pieces.extend([(*meaning, colored(GREY)), (" ", PLAIN)]);
    }
    canvas.spans(area, 0, &pieces);
}

/// All trees with their accuracy, or all test eggs with the forest's answer.
fn draw_list(canvas: &mut Canvas, area: Rect, replay: &Replay, state: &State) {
    let (title, count, selected) = match state.view {
        View::Egg => ("Test eggs", replay.eggs.len(), state.egg),
        _ => ("Trees", replay.trees.len(), state.tree),
    };
    let inside = canvas.panel(area, title, "");
    // Keep the selected line in the middle, except near the ends.
    let first = selected
        .saturating_sub(inside.height / 2)
        .min(count.saturating_sub(inside.height));

    for (row, item) in (first..count).take(inside.height).enumerate() {
        let (text, color) = if state.view == View::Egg {
            let answer = majority(&replay.votes[item]);
            let mark = if answer == replay.eggs[item].1 {
                '✓'
            } else {
                '✗'
            };
            (format!("{:<9}{mark}", CLASSES[answer]), None)
        } else if item < state.finished {
            (format!("{:>6.1}%", 100.0 * replay.alone[item]), None)
        } else if item == state.tree {
            ("growing".to_string(), None)
        } else {
            ("·".to_string(), Some(GREY))
        };
        let style = if item == selected {
            SELECTED
        } else {
            Style {
                text: color,
                ..PLAIN
            }
        };
        let width = inside.width.saturating_sub(6);
        canvas.text(
            inside,
            row,
            &format!(" {:>3}  {text:<width$}", item + 1),
            style,
        );
    }
}

/// Writes what the colors mean on the bottom border of a panel.
fn draw_legend(canvas: &mut Canvas, area: Rect, extra: Option<(&str, Color)>, note: &str) {
    let line = Rect {
        x: area.x + 2,
        y: area.y + area.height - 1,
        width: area.width - 4,
        height: 1,
    };
    let mut pieces = vec![(" ", PLAIN)];
    for (name, color) in CLASSES.into_iter().zip(COLORS).chain(extra) {
        pieces.extend([("■ ", colored(color)), (name, PLAIN), ("  ", PLAIN)]);
    }
    pieces.extend([(note, colored(GREY)), (" ", PLAIN)]);
    canvas.spans(line, 0, &pieces);
}

fn draw_help(canvas: &mut Canvas) {
    let area = canvas.area.centered(74, HELP.len() + 4);
    canvas.clear(area);
    let inside = canvas.panel(area, "Help", "any key closes this");
    for (row, (key, meaning)) in HELP.iter().enumerate() {
        let key = format!("  {key:<10}");
        canvas.spans(
            inside,
            row + 1,
            &[(&key, colored(ACCENT)), (meaning, PLAIN)],
        );
    }
}

/// Reads the keyboard in the background, as waiting for a key blocks.
fn listen() -> Receiver<keys::Key> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut buffer = [0; 64];
        while let Ok(length @ 1..) = io::stdin().read(&mut buffer) {
            for key in keys::parse_keys(&buffer[..length]) {
                if sender.send(key).is_err() {
                    return;
                }
            }
        }
    });
    receiver
}

pub use hatchery::Live as LiveHatchery;

pub fn watch(
    forest: &RandomForest,
    columns: &[String],
    test: &[Row],
    mut live: Live,
) -> Result<(), Box<dyn Error>> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("watch needs a terminal".into());
    }
    let replay = Replay::new(forest, columns, test);
    let mut state = State::new();

    let _screen = Screen::open()?;
    let keys = listen();
    let mut size = screen::size().unwrap_or((80, 24));
    let mut size_checked = Instant::now();
    let mut drawn: Option<Canvas> = None;
    let mut next_step = Instant::now() + Duration::from_millis(SPEEDS[state.speed]);

    loop {
        if size_checked.elapsed() > Duration::from_millis(300) {
            size = screen::size().unwrap_or(size);
            size_checked = Instant::now();
        }

        let canvas = draw(&replay, &live, &state, size);
        let changes = canvas.changes(drawn.as_ref());
        if !changes.is_empty() {
            // The ?2026 codes ask the terminal to show all changes at once.
            let mut out = io::stdout().lock();
            out.write_all(format!("\x1b[?2026h{changes}\x1b[?2026l").as_bytes())?;
            out.flush()?;
        }
        drawn = Some(canvas);

        match keys.recv_timeout(next_step.saturating_duration_since(Instant::now())) {
            Ok(key) => {
                let here = state.view == View::Hatchery && !state.help;
                if !(here && live.press(&key)) && !state.press(key, &replay) {
                    return Ok(());
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                // Only what is on the screen moves on.
                match state.view {
                    View::Hatchery => live.advance(),
                    _ => state.advance(&replay),
                }
                next_step = Instant::now() + Duration::from_millis(SPEEDS[state.speed]);
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}
