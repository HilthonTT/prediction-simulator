//! Reads what was typed, and prints in color when someone is looking.

use std::{
    env,
    fmt::Display,
    io::{self, IsTerminal, Write},
    ops::RangeInclusive,
    panic, process,
    str::FromStr,
};

pub const COMMANDS: [&str; 8] = [
    "predict", "why", "simulate", "sweep", "log", "evaluate", "watch", "help",
];

pub const HELP: &str = "\
Predicts how dragon eggs hatch, and simulates decisions based on that.

Use: cargo run --release -- COMMAND

  predict             test the model, then predict every incubating egg (default)
  why EGG             show what led to the prediction of an egg
  why EGG NAME=VALUE  the same, if the egg had another score or trait
  simulate            compare the rules for handing out warm nests
  sweep               find out when each rule is the best one (takes minutes)
  log                 run one hatchery and tell what happened
  evaluate            compare the models with cross-validation (takes a moment)
  watch               watch the forest and a hatchery in the terminal
                      (Linux and macOS)
  help                show this

Options for simulate
  --nests 5,10,20     numbers of warm nests to try
  --days 120          days per hatchery
  --runs 20           hatcheries per rule, more is more precise
  --eggs 6            new eggs a day
  --care 70           percent of frail eggs a warm nest saves
  --spread 0          points that care works better for imprinted eggs than for
                      eggs without a nest bond
  --drift 0           how much every score moves in 100 days
  --retrain 30        days between two trainings of the retrained model
  --window 400        newest eggs each of those trainings looks at
  --warm-lessons skip what to learn from eggs that had a nest: skip, naive (how
                      they hatched) or correct (what they likely were without it)

Options for sweep, on top of those for simulate
  --care 10,30,50     care effects to try, in percent
  --drift 0,0.5,1     drifts to try
  --nests 10          one number of warm nests

Options for log and watch, on top of those for simulate
  --rule model        nobody, random, oldest, model, retrained, learner, worth,
                      explorer or perfect
  --seed 1            another number brings other eggs

Options for log only
  --show all          arrivals, checks, nests, hatched or supplies
  --last 40           lines to print, the file gets all of them
  --days 60           how long to run

Options for every command
  --data FOLDER       where the eggs are (data/dragons)

Examples
  why 7003
  why 7003 heartbeat-rhythm=4 shell-pattern=cracked
  simulate --nests 10 --drift 1 --days 300
  sweep --care 20,40,60 --drift 0,1 --runs 10
  log --rule explorer --spread 60 --days 200 --show nests";

/// The words and options after the name of the program.
#[derive(Debug, Default)]
pub struct Args {
    pub command: String,
    pub words: Vec<String>,
    options: Vec<(String, String)>,
}

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut parsed = Args::default();
        let mut words = Vec::new();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if arg == "-h" || arg == "--help" {
                words = vec!["help".to_owned()];
                parsed.options.clear();
                break;
            }
            let Some(option) = arg.strip_prefix("--") else {
                words.push(arg);
                continue;
            };
            let (name, value) = match option.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (option, args.next()),
            };
            let value = value.ok_or(format!("--{name} needs a value"))?;
            parsed.options.push((name.to_owned(), value));
        }

        let mut words = words.into_iter();
        parsed.command = words.next().unwrap_or(COMMANDS[0].to_owned());
        parsed.words = words.collect();
        if !COMMANDS.contains(&parsed.command.as_str()) {
            return Err(format!(
                "there is no command '{}', only {}",
                parsed.command,
                COMMANDS.join(", ")
            ));
        }
        Ok(parsed)
    }

    /// Takes the value of an option. The last one counts if it is there twice.
    pub fn take(&mut self, name: &str) -> Option<String> {
        let value = self.options.iter().rfind(|(option, _)| option == name);
        let value = value.map(|(_, value)| value.clone());
        self.options.retain(|(option, _)| option != name);
        value
    }

    pub fn number<T>(&mut self, name: &str, usual: T, range: RangeInclusive<T>) -> Result<T, String>
    where
        T: FromStr + PartialOrd + Display,
    {
        match self.take(name) {
            Some(text) => number(&format!("--{name}"), &text, range),
            None => Ok(usual),
        }
    }

    /// Reads an option with a few possible words.
    pub fn choice<T: Copy>(
        &mut self,
        name: &str,
        usual: T,
        options: &[(&str, T)],
    ) -> Result<T, String> {
        let Some(text) = self.take(name) else {
            return Ok(usual);
        };
        let found = options.iter().find(|(word, _)| *word == text);
        found.map(|(_, value)| *value).ok_or_else(|| {
            let words: Vec<&str> = options.iter().map(|(word, _)| *word).collect();
            format!("--{name} is one of {}, not '{text}'", words.join(", "))
        })
    }

    /// Call this when a command has taken all it knows. Anything left is a mistake.
    pub fn done(&self, words: usize) -> Result<(), String> {
        if let Some((name, _)) = self.options.first() {
            return Err(format!("{} has no option --{name}", self.command));
        }
        match self.words.get(words) {
            Some(word) => Err(format!("{} does not know what '{word}' is", self.command)),
            None => Ok(()),
        }
    }
}

pub fn number<T>(name: &str, text: &str, range: RangeInclusive<T>) -> Result<T, String>
where
    T: FromStr + PartialOrd + Display,
{
    let value = text.trim().parse().ok();
    value.filter(|v| range.contains(v)).ok_or(format!(
        "{name} must be a number from {} to {}, not '{text}'",
        range.start(),
        range.end()
    ))
}

/// Terminal colors of the outcomes: green, red and blue.
pub const COLORS: [u8; 3] = [32, 31, 34];
pub const BOLD: u8 = 1;
pub const DIM: u8 = 2;

/// Colors a text, unless it goes to a file or colors are not wanted.
/// Pad it first, as the color codes count as letters.
pub fn paint(text: &str, code: u8) -> String {
    if io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none() {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

/// Printing panics when nobody reads on, as in `why 7003 | head`. That is no mistake.
pub fn stop_quietly() {
    let usual = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let message = info.payload().downcast_ref::<String>();
        if message.is_some_and(|m| m.starts_with("failed printing to stdout")) {
            process::exit(0);
        }
        usual(info);
    }));
}

/// Shows how far it is on one line, which is gone at the end. Not when nobody looks.
pub fn progress(done: usize, total: usize) {
    if !io::stderr().is_terminal() {
        return;
    }
    if done < total {
        eprint!("\r{done} of {total}");
    } else {
        eprint!("\r\x1b[K");
    }
    let _ = io::stderr().flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Args, String> {
        Args::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn reads_words_and_options_in_any_order() {
        let mut args = parse("--days 30 simulate --runs=5 --runs 6").unwrap();
        assert_eq!(args.command, "simulate");
        assert_eq!(args.number("days", 120, 1..=100), Ok(30));
        assert_eq!(args.number("runs", 20, 1..=100), Ok(6));
        assert_eq!(args.number("nests", 10, 1..=100), Ok(10));
        assert_eq!(args.done(0), Ok(()));

        assert_eq!(parse("").unwrap().command, "predict");
        assert_eq!(parse("simulate --days 3 -h").unwrap().command, "help");
    }

    #[test]
    fn says_what_is_wrong() {
        assert!(parse("simulat").unwrap_err().contains("'simulat'"));
        assert!(parse("simulate --days").unwrap_err().contains("--days"));
        assert!(parse("watch --day 3").unwrap().done(0).is_err());
        assert!(parse("watch this").unwrap().done(0).is_err());
        let mut args = parse("simulate --days many").unwrap();
        assert!(args.number("days", 1, 1..=9).unwrap_err().contains("many"));
        let mut args = parse("simulate --drift nan").unwrap();
        assert!(args.number("drift", 0.0, -5.0..=5.0).is_err());
    }
}
