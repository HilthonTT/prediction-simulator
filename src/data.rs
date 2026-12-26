use crate::rng::Rng;
use std::{collections::HashMap, error::Error, fs};

/// One egg: its numbers, and the index of its outcome in CLASSES.
pub type Row = (Vec<f64>, usize);

pub const CLASSES: [&str; 3] = ["Thriving", "Frail", "Dormant"];
pub const THRIVING: usize = 0;
pub const FRAIL: usize = 1;

/// How likely each class is. The shares add up to 1.
pub type Shares = [f64; CLASSES.len()];

/// The class with the highest share. The first one wins a tie.
pub fn most_likely(shares: &Shares) -> usize {
    (1..shares.len()).fold(0, |best, c| if shares[c] > shares[best] { c } else { best })
}

/// The first 16 features are checkup scores, the rest are traits.
pub const CHECKS: usize = 16;

/// The column with the nest bond, from none to imprinted.
pub const NEST_BOND: usize = CHECKS + 1;

/// Checkups come in rounds of four. Most incubating eggs still miss the later rounds.
pub const STAGES: [usize; 4] = [4, 8, 12, CHECKS];

// Text values become their position in these lists.
pub const SHELL_PATTERNS: [&str; 4] = ["Smooth", "Ridged", "Speckled", "Cracked"];
pub const NEST_BONDS: [&str; 4] = ["None", "Loose", "Close", "Imprinted"];
const YOLK_GLOWS: [&str; 4] = ["Golden", "Teal", "Rose", "Pale"];

pub struct Hatchery {
    pub columns: Vec<String>,
    pub hatched: Vec<Row>,
    /// Each egg's ID and its features. A missing score is NaN.
    pub incubating: Vec<(String, Vec<f64>)>,
}

/// The average of each column.
pub fn averages(rows: &[Row]) -> Vec<f64> {
    (0..rows[0].0.len())
        .map(|column| {
            let sum: f64 = rows.iter().map(|(features, _)| features[column]).sum();
            sum / rows.len() as f64
        })
        .collect()
}

/// Hides scores in these eggs the way they are missing in the incubating eggs.
pub fn with_gaps(rows: &[Row], incubating: &[(String, Vec<f64>)]) -> Vec<Row> {
    let mut rows = rows.to_vec();
    for ((features, _), (_, example)) in rows.iter_mut().zip(incubating.iter().cycle()) {
        for (value, example) in features.iter_mut().zip(example) {
            if example.is_nan() {
                *value = f64::NAN;
            }
        }
    }
    rows
}

/// Works out an egg's stage, then fills its missing scores with averages.
pub fn prepare(features: &mut [f64], averages: &[f64]) -> usize {
    let last_check = features[..CHECKS].iter().rposition(|v| !v.is_nan());
    let checked = last_check.map_or(0, |last| last + 1);

    for (value, average) in features.iter_mut().zip(averages) {
        if value.is_nan() {
            *value = *average;
        }
    }

    STAGES.into_iter().find(|&s| checked <= s).unwrap_or(CHECKS)
}

/// Keeps only the scores an egg has at this stage, plus its traits.
pub fn at_stage(features: &[f64], stage: usize) -> Vec<f64> {
    [&features[..stage], &features[CHECKS..]].concat()
}

/// Turns CSV text into rows of cells. The first row is the header.
/// Skips blank lines. Every other line needs as many cells as the header.
fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut rows: Vec<Vec<String>> = Vec::new();

    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let row: Vec<String> = line
            .split(',')
            .map(|cell| cell.trim().to_string())
            .collect();
        let expected = rows.first().map_or(row.len(), Vec::len);
        if row.len() != expected {
            let found = row.len();
            return Err(format!(
                "line {}: {found} cells instead of {expected}",
                i + 1
            ));
        }
        rows.push(row);
    }

    if rows.len() < 2 {
        return Err("no eggs in this file".to_string());
    }
    Ok(rows)
}

fn position(options: &[&str], cell: &str) -> Result<usize, String> {
    options
        .iter()
        .position(|option| *option == cell)
        .ok_or_else(|| format!("'{cell}' is not one of the {options:?}"))
}

/// The names behind the numbers of a column, if it has any.
pub fn options(column: usize) -> Option<[&'static str; 4]> {
    match column.checked_sub(CHECKS)? {
        0 => Some(SHELL_PATTERNS),
        1 => Some(NEST_BONDS),
        4 => Some(YOLK_GLOWS),
        _ => None,
    }
}

/// Turns the checkup scores and traits of one egg into numbers.
fn encode(checks: &[String], traits: &[String]) -> Result<Vec<f64>, Box<dyn Error>> {
    let mut features = Vec::new();

    for cell in checks {
        features.push(if cell == "NC" {
            f64::NAN
        } else {
            cell.parse()?
        });
    }

    features.push(position(&SHELL_PATTERNS, &traits[0])? as f64);
    features.push(position(&NEST_BONDS, &traits[1])? as f64);
    features.push(traits[2].trim_end_matches(" emb/h").parse()?);
    features.push(traits[3].parse()?);
    features.push(position(&YOLK_GLOWS, &traits[4])? as f64);

    Ok(features)
}

/// Reads the three files in this folder.
pub fn load(dir: &str) -> Result<Hatchery, Box<dyn Error>> {
    let read = |name: &str| {
        let path = format!("{dir}/{name}.csv");
        fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
    };
    parse(
        &read("HatchedEggs")?,
        &read("IncubatingEggs")?,
        &read("EggInfo")?,
    )
}

/// Builds the hatchery from the text of its three files.
pub fn parse(hatched: &str, incubating: &str, info: &str) -> Result<Hatchery, Box<dyn Error>> {
    let table = |name: &str, text: &str| parse_csv(text).map_err(|e| format!("{name}, {e}"));
    let hatched_csv = table("HatchedEggs", hatched)?;
    let incubating_csv = table("IncubatingEggs", incubating)?;
    let info_csv = table("EggInfo", info)?;

    // look up an egg's trait by its ID.
    let traits: HashMap<&str, &[String]> = info_csv
        .iter()
        .map(|row| (row[0].as_str(), &row[1..]))
        .collect();

    let find = |id: &str| {
        traits
            .get(id)
            .copied()
            .ok_or(format!("no traits for egg {id}"))
    };

    let last = hatched_csv[0].len() - 1; // the outcome column
    let columns = [&hatched_csv[0][1..last], &info_csv[0][1..]].concat();

    let mut hatched = Vec::new();
    for row in &hatched_csv[1..] {
        let features = encode(&row[1..last], find(&row[0])?)?;
        if features.iter().any(|value| value.is_nan()) {
            return Err(format!("hatched egg {} is missing a score", row[0]).into());
        }
        hatched.push((features, position(&CLASSES, &row[last])?));
    }

    let mut incubating = Vec::new();
    for row in &incubating_csv[1..] {
        incubating.push((row[0].clone(), encode(&row[1..], find(&row[0])?)?));
    }

    Ok(Hatchery {
        columns,
        hatched,
        incubating,
    })
}

/// Shuffles the rows, then keeps a quarter of them aside for testing.
pub fn split(mut rows: Vec<Row>, rng: &mut Rng) -> (Vec<Row>, Vec<Row>) {
    rng.shuffle(&mut rows);
    let test = rows.split_off(rows.len() * 3 / 4);
    (rows, test)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_skips_blank_lines_and_reports_short_ones() {
        assert_eq!(parse_csv("a,b\n1,2\n\n").unwrap().len(), 2);
        assert_eq!(
            parse_csv("a,b\n1,2\n3").unwrap_err(),
            "line 3: 1 cells instead of 2"
        );
    }

    #[test]
    fn stage_follows_the_last_score() {
        let stage_with = |scores: usize| {
            let mut features = vec![f64::NAN; CHECKS];
            features[..scores].fill(5.0);
            prepare(&mut features, &[1.0; CHECKS])
        };
        assert_eq!([0, 4, 5, 12, 16].map(stage_with), [4, 4, 8, 12, 16]);
    }
}
