use crate::{
    data::{CHECKS, CLASSES, NEST_BOND, Row, Shares},
    rng::Rng,
};

/// Columns with numbers: the checkup scores, ember rate and lunar affinity.
const NUMBERS: [usize; CHECKS + 2] = {
    let mut columns = [0; CHECKS + 2];
    let mut i = 0;
    while i < CHECKS {
        columns[i] = i;
        i += 1;
    }
    columns[CHECKS] = CHECKS + 2;
    columns[CHECKS + 1] = LUNAR;
    columns
};
/// Columns with one of four options: shell pattern, nest bond and yolk glow.
const OPTIONS: [usize; 3] = [CHECKS, CHECKS + 1, CHECKS + 4];
/// The only number that is not whole.
const LUNAR: usize = CHECKS + 3;
const FEATURES: usize = CHECKS + 5;

type Matrix = Vec<Vec<f64>>;

/// What eggs of one class look like.
struct Kind {
    averages: Vec<f64>,
    /// How the numbers vary, and vary together.
    covariance: Matrix,
    /// Turns independent random numbers into ones that vary together like the real ones.
    root: Matrix,
    /// How often each option occurs, per column in OPTIONS.
    options: [[f64; 4]; OPTIONS.len()],
}

/// Makes up new eggs that look like the hatched ones.
pub struct Generator {
    kinds: Vec<Kind>,
    /// How common each class is.
    pub weights: Shares,
    /// Lowest and highest value of each number.
    limits: Vec<(f64, f64)>,
}

impl Generator {
    pub fn fit(rows: &[Row]) -> Self {
        let mut weights = Shares::default();
        let kinds = (0..CLASSES.len())
            .map(|class| {
                let eggs: Vec<&[f64]> = rows
                    .iter()
                    .filter(|(_, label)| *label == class)
                    .map(|(features, _)| features.as_slice())
                    .collect();
                weights[class] = eggs.len() as f64 / rows.len() as f64;
                Kind::fit(&eggs)
            })
            .collect();
        let limits = NUMBERS
            .iter()
            .map(|&c| {
                rows.iter()
                    .fold((f64::MAX, f64::MIN), |(low, high), (egg, _)| {
                        (low.min(egg[c]), high.max(egg[c]))
                    })
            })
            .collect();
        Generator {
            kinds,
            weights,
            limits,
        }
    }

    /// Picks a class, then an egg that fits it. `shift` moves every checkup score.
    pub fn egg(&self, shift: f64, rng: &mut Rng) -> Row {
        let class = pick(&self.weights, rng);
        let kind = &self.kinds[class];
        let mut features = vec![0.0; FEATURES];

        let noise: Vec<f64> = NUMBERS.iter().map(|_| rng.normal()).collect();
        for (i, &column) in NUMBERS.iter().enumerate() {
            let varied: f64 = kind.root[i].iter().zip(&noise).map(|(a, b)| a * b).sum();
            let shift = if column < CHECKS { shift } else { 0.0 };
            let (low, high) = self.limits[i];
            let value = (kind.averages[i] + varied + shift).clamp(low, high);
            features[column] = if column == LUNAR {
                value
            } else {
                value.round()
            };
        }
        for (&column, shares) in OPTIONS.iter().zip(&kind.options) {
            features[column] = pick(shares, rng) as f64;
        }
        (features, class)
    }

    /// The average nest bond of a class, from 0 for none to 3 for imprinted.
    pub fn average_bond(&self, class: usize) -> f64 {
        let place = OPTIONS.iter().position(|&column| column == NEST_BOND);
        let shares = &self.kinds[class].options[place.expect("the bond is an option")];
        (shares.iter().enumerate())
            .map(|(bond, share)| bond as f64 * share)
            .sum()
    }

    /// How likely each class is for someone who knows the rules behind the eggs.
    /// No model can do much better than this. Missing scores may be NaN.
    pub fn shares(&self, features: &[f64]) -> Shares {
        let known: Vec<usize> = (0..NUMBERS.len())
            .filter(|&i| !features[NUMBERS[i]].is_nan())
            .collect();
        let logs: Vec<f64> = self
            .kinds
            .iter()
            .zip(self.weights)
            .map(|(kind, weight)| weight.ln() + kind.log_density(features, &known))
            .collect();
        let highest = logs.iter().copied().fold(f64::MIN, f64::max);
        let powers: [f64; CLASSES.len()] = std::array::from_fn(|c| (logs[c] - highest).exp());
        let sum: f64 = powers.iter().sum();
        powers.map(|power| power / sum)
    }
}

impl Kind {
    fn fit(eggs: &[&[f64]]) -> Self {
        let count = eggs.len() as f64;
        let averages: Vec<f64> = NUMBERS
            .iter()
            .map(|&c| eggs.iter().map(|egg| egg[c]).sum::<f64>() / count)
            .collect();
        let together = |a: usize, b: usize| {
            let products = eggs
                .iter()
                .map(|egg| (egg[NUMBERS[a]] - averages[a]) * (egg[NUMBERS[b]] - averages[b]));
            products.sum::<f64>() / count
        };
        let covariance: Matrix = (0..NUMBERS.len())
            .map(|a| (0..NUMBERS.len()).map(|b| together(a, b)).collect())
            .collect();
        let options = OPTIONS.map(|column| {
            // Start at one, so no option is impossible.
            let mut counts = [1.0; 4];
            for egg in eggs {
                counts[egg[column] as usize] += 1.0;
            }
            counts.map(|n| n / (count + 4.0))
        });
        Kind {
            root: cholesky(&covariance),
            averages,
            covariance,
            options,
        }
    }

    fn log_density(&self, features: &[f64], known: &[usize]) -> f64 {
        let part: Matrix = known
            .iter()
            .map(|&a| known.iter().map(|&b| self.covariance[a][b]).collect())
            .collect();
        let root = cholesky(&part);

        let mut log = 0.0;
        let mut solved: Vec<f64> = Vec::new();
        for (row, &i) in root.iter().zip(known) {
            let done: f64 = row.iter().zip(&solved).map(|(a, b)| a * b).sum();
            let own = row[solved.len()];
            let value = (features[NUMBERS[i]] - self.averages[i] - done) / own;
            log -= value * value / 2.0 + own.ln();
            solved.push(value);
        }
        for (&column, shares) in OPTIONS.iter().zip(&self.options) {
            log += shares[features[column] as usize].ln();
        }
        log
    }
}

/// The lower triangle that gives the matrix when multiplied by its own mirror image.
fn cholesky(matrix: &Matrix) -> Matrix {
    let size = matrix.len();
    let mut root = vec![vec![0.0; size]; size];
    for row in 0..size {
        for column in 0..=row {
            let done: f64 = (0..column).map(|k| root[row][k] * root[column][k]).sum();
            let left = matrix[row][column] - done;
            root[row][column] = if row == column {
                left.max(1e-9).sqrt()
            } else {
                left / root[column][column]
            };
        }
    }
    root
}

/// A random index, where a higher share makes it more likely.
fn pick(shares: &[f64], rng: &mut Rng) -> usize {
    let mut left = rng.unit();
    for (i, share) in shares.iter().enumerate() {
        left -= share;
        if left < 0.0 {
            return i;
        }
    }
    shares.len() - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data, ensemble::Ensemble, metrics, tree::Params};

    #[test]
    fn cholesky_times_its_mirror_is_the_matrix() {
        let matrix = vec![vec![4.0, 2.0], vec![2.0, 5.0]];
        assert_eq!(cholesky(&matrix), [[2.0, 0.0], [1.0, 2.0]]);
    }

    #[test]
    fn made_up_eggs_are_about_as_hard_as_real_ones() {
        let hatched = data::load("data/dragons").unwrap().hatched;
        let (train, test) = data::split(hatched, &mut Rng::new(42));
        let model = Ensemble::fit(&train, 30, &Params::STANDARD, &mut Rng::new(7));
        let generator = Generator::fit(&train);
        let mut rng = Rng::new(5);
        let made_up: Vec<Row> = (0..2000).map(|_| generator.egg(0.0, &mut rng)).collect();

        let real = metrics::accuracy(&test, |egg| model.predict(egg));
        let simulated = metrics::accuracy(&made_up, |egg| model.predict(egg));
        let best = metrics::accuracy(&made_up, |egg| data::most_likely(&generator.shares(egg)));
        println!("real {real:.3}, simulated {simulated:.3}, best possible {best:.3}");
        assert!((real - simulated).abs() < 0.06);
        assert!(best > simulated - 0.01);
    }
}
