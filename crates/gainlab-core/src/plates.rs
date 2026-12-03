//! Plate math: which plates go on each side of a bar.

use serde::{Deserialize, Serialize};

/// A bar and the plates on one side of it, heaviest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Load {
    pub bar: f64,
    pub per_side: Vec<f64>,
}

/// The fewest plates per side that make `total` on a `bar`, heaviest first, using any number
/// of each plate size. `None` when the total is lighter than the bar or can't be made.
pub fn per_side(total: f64, bar: f64, plates: &[f64]) -> Option<Vec<f64>> {
    let side = (total - bar) / 2.0;
    if side < -1e-9 {
        return None;
    }
    // Work in tenths of a pound so 2.5 lb plates are exact.
    let target = (side * 10.0).round() as i64;
    if ((target as f64) / 10.0 - side).abs() > 1e-6 {
        return None;
    }
    let mut sizes: Vec<i64> = plates
        .iter()
        .map(|p| (p * 10.0).round() as i64)
        .filter(|p| *p > 0)
        .collect();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    sizes.dedup();

    // Fewest plates for every amount up to the target (coin change), then walk back.
    let n = usize::try_from(target).ok()?;
    let mut best: Vec<Option<(u32, i64)>> = vec![None; n + 1];
    best[0] = Some((0, 0));
    for amount in 1..=n {
        for &size in &sizes {
            let size_u = usize::try_from(size).ok()?;
            if size_u > amount {
                continue;
            }
            if let Some((count, _)) = best[amount - size_u] {
                let candidate = (count + 1, size);
                if best[amount].is_none_or(|(c, _)| candidate.0 < c) {
                    best[amount] = Some(candidate);
                }
            }
        }
    }
    best[n]?;
    let mut out = Vec::new();
    let mut amount = n;
    while amount > 0 {
        let (_, size) = best[amount]?;
        out.push(size as f64 / 10.0);
        amount -= usize::try_from(size).ok()?;
    }
    out.sort_by(|a, b| b.total_cmp(a));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STANDARD: [f64; 6] = [45.0, 35.0, 25.0, 10.0, 5.0, 2.5];

    #[test]
    fn common_loads() {
        assert_eq!(per_side(135.0, 45.0, &STANDARD), Some(vec![45.0]));
        assert_eq!(per_side(155.0, 45.0, &STANDARD), Some(vec![45.0, 10.0]));
        assert_eq!(per_side(140.0, 45.0, &STANDARD), Some(vec![45.0, 2.5]));
        assert_eq!(per_side(45.0, 45.0, &STANDARD), Some(vec![]));
        assert_eq!(per_side(60.0, 25.0, &STANDARD), Some(vec![10.0, 5.0, 2.5]));
    }

    #[test]
    fn fewest_plates_not_greedy() {
        // 50 per side from 30/25/5 plates: greedy takes 30 + 5 + 5 + 5 + 5, the best is 25 + 25.
        assert_eq!(
            per_side(145.0, 45.0, &[30.0, 25.0, 5.0]),
            Some(vec![25.0, 25.0])
        );
    }

    #[test]
    fn impossible_loads() {
        assert_eq!(per_side(40.0, 45.0, &STANDARD), None);
        assert_eq!(per_side(136.0, 45.0, &STANDARD), None);
        assert_eq!(per_side(140.0, 45.0, &[45.0, 25.0, 10.0]), None);
    }
}
