use crate::{
    data::{CLASSES, Row},
    rng::Rng,
};

/// How many eggs there are of each class.
pub type Counts = [usize; CLASSES.len()];

pub struct Params {
    pub max_depth: usize,
    /// Fewest eggs allowed on either side of a split.
    pub min_leaf: usize,
    /// How many randomly picked features each split may look at.
    pub max_features: usize,
}

impl Params {
    /// What every forest uses, unless a test wants something smaller.
    pub const STANDARD: Params = Params {
        max_depth: 8,
        min_leaf: 3,
        max_features: 5,
    };
}

#[derive(Debug, Clone)]
pub enum Node {
    Internal {
        /// The training eggs that reached this node.
        counts: Counts,
        feature: usize,
        value: f64,
        left: Box<Node>,
        right: Box<Node>,
    },
    Leaf {
        counts: Counts,
    },
}

#[derive(Debug, Clone)]
pub struct DecisionTree {
    pub root: Node,
}

impl DecisionTree {
    /// Grows a tree on the rows whose indices are in `sample`.
    pub fn fit(rows: &[Row], sample: &[usize], params: &Params, rng: &mut Rng) -> Self {
        DecisionTree {
            root: build_tree(rows, sample, params, 0, rng),
        }
    }

    pub fn predict(&self, features: &[f64]) -> usize {
        majority(self.leaf(features))
    }

    /// The training eggs in the leaf where this egg ends up.
    pub fn leaf(&self, features: &[f64]) -> &Counts {
        let mut node = &self.root;
        loop {
            match node {
                Node::Leaf { counts } => return counts,
                Node::Internal {
                    feature,
                    value,
                    left,
                    right,
                    ..
                } => {
                    node = if features[*feature] <= *value {
                        left
                    } else {
                        right
                    };
                }
            }
        }
    }
}

fn count_classes(rows: &[Row], sample: &[usize]) -> Counts {
    let mut counts = Counts::default();
    for &i in sample {
        counts[rows[i].1] += 1;
    }
    counts
}

/// The class with the highest count. The first one wins a tie.
pub fn majority(counts: &Counts) -> usize {
    (1..counts.len()).fold(0, |best, c| if counts[c] > counts[best] { c } else { best })
}

/// 0.0 when all eggs share one class, higher when they are mixed.
pub fn gini_impurity(counts: &Counts) -> f64 {
    let total: usize = counts.iter().sum();
    let share = |count: usize| count as f64 / total as f64;

    1.0 - counts
        .iter()
        .map(|&count| share(count).powi(2))
        .sum::<f64>()
}

/// The question that separates the classes best, or None if nothing helps.
fn best_split(
    rows: &[Row],
    sample: &[usize],
    params: &Params,
    rng: &mut Rng,
) -> Option<(usize, f64)> {
    let total = sample.len();
    let all = count_classes(rows, sample);
    let mut best = None;
    let mut best_gini = gini_impurity(&all) - 1e-9; // a split must beat this

    let mut candidates: Vec<usize> = (0..rows[0].0.len()).collect();
    rng.shuffle(&mut candidates);
    candidates.truncate(params.max_features);

    for feature in candidates {
        let value_of = |i: usize| rows[i].0[feature];
        let mut sorted = sample.to_vec();
        sorted.sort_by(|&a, &b| value_of(a).total_cmp(&value_of(b)));

        // Start with every egg on the right, then move them left one by one.
        let mut left = Counts::default();
        let mut right = all;
        for n in 1..total {
            let label = rows[sorted[n - 1]].1;
            left[label] += 1;
            right[label] -= 1;

            let (low, high) = (value_of(sorted[n - 1]), value_of(sorted[n]));
            if low == high || n < params.min_leaf || total - n < params.min_leaf {
                continue;
            }
            let gini = (n as f64 * gini_impurity(&left)
                + (total - n) as f64 * gini_impurity(&right))
                / total as f64;
            if gini < best_gini {
                best_gini = gini;
                best = Some((feature, (low + high) / 2.0));
            }
        }
    }
    best
}

fn build_tree(
    rows: &[Row],
    sample: &[usize],
    params: &Params,
    depth: usize,
    rng: &mut Rng,
) -> Node {
    let counts = count_classes(rows, sample);
    if depth >= params.max_depth {
        return Node::Leaf { counts };
    }
    let Some((feature, value)) = best_split(rows, sample, params, rng) else {
        return Node::Leaf { counts };
    };

    let (left, right): (Vec<usize>, Vec<usize>) =
        sample.iter().partition(|&&i| rows[i].0[feature] <= value);

    Node::Internal {
        counts,
        feature,
        value,
        left: Box::new(build_tree(rows, &left, params, depth + 1, rng)),
        right: Box::new(build_tree(rows, &right, params, depth + 1, rng)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first column says nothing, the second one decides the class.
    fn rows() -> Vec<Row> {
        (0..20)
            .map(|i| (vec![1.0, i as f64], usize::from(i >= 12)))
            .collect()
    }

    fn fit(max_depth: usize, min_leaf: usize) -> DecisionTree {
        let params = Params {
            max_depth,
            min_leaf,
            max_features: 2,
        };
        let sample: Vec<usize> = (0..20).collect();
        DecisionTree::fit(&rows(), &sample, &params, &mut Rng::new(1))
    }

    #[test]
    fn splits_where_the_class_changes() {
        let tree = fit(3, 1);
        let Node::Internal { feature, value, .. } = tree.root else {
            panic!("the root should be split");
        };
        assert_eq!((feature, value), (1, 11.5));
        for (features, label) in rows() {
            assert_eq!(tree.predict(&features), label);
        }
    }

    #[test]
    fn stops_at_the_limits() {
        assert!(matches!(fit(0, 1).root, Node::Leaf { counts: [12, 8, 0] }));
        assert!(matches!(fit(3, 11).root, Node::Leaf { .. }));
    }

    #[test]
    fn gini_measures_how_mixed_a_group_is() {
        assert_eq!(gini_impurity(&[7, 0, 0]), 0.0);
        assert_eq!(gini_impurity(&[5, 5, 0]), 0.5);
    }
}
