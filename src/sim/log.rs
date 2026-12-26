//! A diary of the hatchery: what happened, when, and to which egg.

use crate::data::CLASSES;

/// One line of the diary.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub time: f64,
    /// The egg it is about, if it is about one.
    pub egg: Option<u32>,
    pub what: Happening,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Happening {
    Arrived,
    /// A keeper finished a round of checkups, and this is the guess since then.
    Checked {
        round: usize,
        guess: usize,
        share: f64,
    },
    /// Got a warm nest, with this chance of being frail.
    Nested {
        nest: usize,
        frail: f64,
    },
    /// Was warm for long enough, and made room.
    Warmed,
    Hatched {
        outcome: usize,
        saved: bool,
    },
    Ordered {
        wood: f64,
        coins: f64,
    },
    Delivered {
        wood: f64,
    },
    /// The wood ran out before every nest was heated.
    Cold {
        nests: usize,
    },
    Trained {
        eggs: usize,
    },
}

/// What an entry is about, to show only some of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Arrivals,
    Checks,
    Nests,
    Hatched,
    /// Emberwood, and training the model again.
    Supplies,
}

impl Topic {
    pub const ALL: [Topic; 5] = [
        Topic::Arrivals,
        Topic::Checks,
        Topic::Nests,
        Topic::Hatched,
        Topic::Supplies,
    ];

    /// How to type it.
    pub fn id(self) -> &'static str {
        match self {
            Topic::Arrivals => "arrivals",
            Topic::Checks => "checks",
            Topic::Nests => "nests",
            Topic::Hatched => "hatched",
            Topic::Supplies => "supplies",
        }
    }
}

impl Entry {
    pub fn topic(&self) -> Topic {
        match self.what {
            Happening::Arrived => Topic::Arrivals,
            Happening::Checked { .. } => Topic::Checks,
            Happening::Nested { .. } | Happening::Warmed | Happening::Cold { .. } => Topic::Nests,
            Happening::Hatched { .. } => Topic::Hatched,
            Happening::Ordered { .. } | Happening::Delivered { .. } | Happening::Trained { .. } => {
                Topic::Supplies
            }
        }
    }

    /// The outcome it mentions, to give it that color.
    pub fn class(&self) -> Option<usize> {
        match self.what {
            Happening::Checked { guess, .. } => Some(guess),
            Happening::Hatched { outcome, .. } => Some(outcome),
            _ => None,
        }
    }

    /// What happened in words, without the time.
    pub fn text(&self) -> String {
        let what = match &self.what {
            Happening::Arrived => "arrived".to_owned(),
            Happening::Checked {
                round,
                guess,
                share,
            } => {
                let sure = 100.0 * share;
                format!("had check {round}: {} {sure:.0}%", CLASSES[*guess])
            }
            Happening::Nested { nest, frail } => {
                format!("got nest {}, Frail {:.0}%", nest + 1, 100.0 * frail)
            }
            Happening::Warmed => "is warm enough, left its nest".to_owned(),
            Happening::Hatched { outcome, saved } => {
                let how = if *saved { ", saved by its nest" } else { "" };
                format!("hatched: {}{how}", CLASSES[*outcome])
            }
            Happening::Ordered { wood, coins } => {
                format!("Ordered {wood:.0} emberwood for {coins:.0} coins")
            }
            Happening::Delivered { wood } => format!("{wood:.0} emberwood arrived"),
            Happening::Cold { nests } => {
                let s = if *nests == 1 { "" } else { "s" };
                format!("Out of emberwood, {nests} nest{s} stayed cold")
            }
            Happening::Trained { eggs } => format!("The model trained again on {eggs} eggs"),
        };
        match self.egg {
            Some(id) => format!("Egg {id} {what}"),
            None => what,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_happened_in_words() {
        let entry = |egg, what| Entry {
            time: 1.0,
            egg,
            what,
        };
        let saved = entry(
            Some(7),
            Happening::Hatched {
                outcome: 0,
                saved: true,
            },
        );
        assert_eq!(saved.text(), "Egg 7 hatched: Thriving, saved by its nest");
        assert_eq!((saved.topic(), saved.class()), (Topic::Hatched, Some(0)));
        let cold = entry(None, Happening::Cold { nests: 1 });
        assert_eq!(cold.text(), "Out of emberwood, 1 nest stayed cold");
    }
}
