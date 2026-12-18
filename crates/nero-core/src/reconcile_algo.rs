use crate::jalali::normalize_digits;
use std::collections::HashMap;

const BIG_COST: f64 = 1e12;

/// Normalizes Persian/Arabic text for fuzzy matching (strips ZWNJ, unifies ی/ک, removes punctuation).
pub fn normalize_fuzzy_text(s: &str) -> String {
    normalize_digits(s)
        .trim()
        .to_lowercase()
        .replace('ي', "ی")
        .replace('ك', "ک")
        .replace('ة', "ه")
        .replace(['\u{200c}', '\u{200f}', '-', '_', ':', '،', '.', '/', '\\', '(', ')'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Computes Sørensen–Dice character-bigram similarity in `[0.0, 1.0]`.
pub fn persian_dice_similarity(a: &str, b: &str) -> f64 {
    let na = normalize_fuzzy_text(a);
    let nb = normalize_fuzzy_text(b);
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    let ca: Vec<char> = na.chars().collect();
    let cb: Vec<char> = nb.chars().collect();
    if ca.len() < 2 || cb.len() < 2 {
        return if na.contains(&nb) || nb.contains(&na) { 0.85 } else { 0.0 };
    }

    let mut grams_a: HashMap<(char, char), usize> = HashMap::new();
    for w in ca.windows(2) {
        *grams_a.entry((w[0], w[1])).or_insert(0) += 1;
    }
    let mut intersection = 0usize;
    for w in cb.windows(2) {
        if let Some(cnt) = grams_a.get_mut(&(w[0], w[1])) {
            if *cnt > 0 {
                *cnt -= 1;
                intersection += 1;
            }
        }
    }
    let total = (ca.len() - 1) + (cb.len() - 1);
    if total == 0 {
        0.0
    } else {
        (2.0 * intersection as f64) / (total as f64)
    }
}

/// Exact Unicode Damerau-Levenshtein edit distance (insert, delete, substitute, adjacent transposition).
pub fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let sa: Vec<char> = normalize_fuzzy_text(a).chars().collect();
    let sb: Vec<char> = normalize_fuzzy_text(b).chars().collect();
    let n = sa.len();
    let m = sb.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }

    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate().take(n + 1) {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate().take(m + 1) {
        *cell = j;
    }

    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(sa[i - 1] != sb[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && sa[i - 1] == sb[j - 2] && sa[i - 2] == sb[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[n][m]
}

/// Solves rectangular minimum-cost assignment using the O(n³) Jonker-Volgenant / Kuhn-Munkres (Hungarian) algorithm.
/// Edges with cost >= `1e11` are treated as forbidden and omitted from the returned `(row, col)` pairs.
pub fn hungarian_min_cost_assignment(cost: &[Vec<f64>]) -> Vec<(usize, usize)> {
    let rows = cost.len();
    if rows == 0 {
        return vec![];
    }
    let cols = cost.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 {
        return vec![];
    }
    let n = rows.max(cols);

    // 1-indexed potentials & arrays for O(n³) Hungarian algorithm
    let mut a = vec![vec![BIG_COST; n + 1]; n + 1];
    for (i, row) in cost.iter().enumerate() {
        for (j, &c) in row.iter().enumerate() {
            if c.is_finite() && c < 1e11 {
                a[i + 1][j + 1] = c;
            }
        }
    }

    let mut u = vec![0.0_f64; n + 1];
    let mut v = vec![0.0_f64; n + 1];
    let mut p = vec![0usize; n + 1];
    let mut way = vec![0usize; n + 1];

    for i in 1..=n {
        p[0] = i;
        let mut j0 = 0usize;
        let mut minv = vec![f64::INFINITY; n + 1];
        let mut used = vec![false; n + 1];

        loop {
            used[j0] = true;
            let i0 = p[j0];
            let mut delta = f64::INFINITY;
            let mut j1 = 0usize;
            for j in 1..=n {
                if !used[j] {
                    let cur = a[i0][j] - u[i0] - v[j];
                    if cur < minv[j] {
                        minv[j] = cur;
                        way[j] = j0;
                    }
                    if minv[j] < delta {
                        delta = minv[j];
                        j1 = j;
                    }
                }
            }
            for j in 0..=n {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }

        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }

    let mut res = Vec::new();
    for j in 1..=n {
        let i = p[j];
        if i >= 1 && i <= rows && j <= cols && a[i][j] < 1e11 {
            res.push((i - 1, j - 1));
        }
    }
    res.sort_by_key(|&(r, _)| r);
    res
}

/// Branch-and-Bound Subset-Sum solver with suffix-sum pruning.
/// Each candidate tuple is `(original_index, positive_amount, day_number)`.
/// Picks a subset of length `2..=max_len` matching `target ± tol`, minimizing `(amt_error, day_spread, len)`.
pub fn solve_subset_sum_bnb(
    candidates: &[(usize, f64, i32)],
    target: f64,
    tol: f64,
    max_len: usize,
) -> Option<Vec<usize>> {
    if candidates.len() < 2 || max_len < 2 || target <= 0.0 {
        return None;
    }

    let mut sorted = candidates.to_vec();
    sorted.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    if sorted.len() > 36 {
        sorted.truncate(36);
    }

    let n = sorted.len();
    let mut suffix_sum = vec![0.0_f64; n + 1];
    for i in (0..n).rev() {
        suffix_sum[i] = suffix_sum[i + 1] + sorted[i].1.max(0.0);
    }

    struct SearchState {
        best_score: (i64, i32, usize),
        best_picks: Option<Vec<usize>>,
        nodes: usize,
    }

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        idx: usize,
        sorted: &[(usize, f64, i32)],
        suffix_sum: &[f64],
        target: f64,
        tol: f64,
        max_len: usize,
        cur_sum: f64,
        min_day: i32,
        max_day: i32,
        picked: &mut Vec<usize>,
        st: &mut SearchState,
    ) {
        st.nodes += 1;
        if st.nodes > 50_000 {
            return;
        }
        if picked.len() >= 2 {
            let err = (cur_sum - target).abs();
            if err <= tol {
                let err_key = (err * 100.0).round() as i64;
                let spread = (max_day - min_day).max(0);
                let score = (err_key, spread, picked.len());
                if score < st.best_score {
                    st.best_score = score;
                    st.best_picks = Some(picked.clone());
                }
                if err_key == 0 && spread == 0 && picked.len() == 2 {
                    return;
                }
            }
        }
        if picked.len() >= max_len || idx >= sorted.len() {
            return;
        }
        if cur_sum > target + tol {
            return;
        }
        if cur_sum + suffix_sum[idx] < target - tol {
            return;
        }

        for i in idx..sorted.len() {
            let (orig_idx, amt, day) = sorted[i];
            if cur_sum + amt > target + tol {
                continue;
            }
            if cur_sum + suffix_sum[i] < target - tol {
                break;
            }
            picked.push(orig_idx);
            let n_min = if picked.len() == 1 { day } else { min_day.min(day) };
            let n_max = if picked.len() == 1 { day } else { max_day.max(day) };
            dfs(
                i + 1,
                sorted,
                suffix_sum,
                target,
                tol,
                max_len,
                cur_sum + amt,
                n_min,
                n_max,
                picked,
                st,
            );
            picked.pop();
            if st.nodes > 50_000 {
                return;
            }
        }
    }

    let mut picked = Vec::with_capacity(max_len);
    let mut state = SearchState {
        best_score: (i64::MAX, i32::MAX, usize::MAX),
        best_picks: None,
        nodes: 0,
    };
    dfs(
        0,
        &sorted,
        &suffix_sum,
        target,
        tol,
        max_len,
        0.0,
        0,
        0,
        &mut picked,
        &mut state,
    );
    state.best_picks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hungarian_beats_greedy_on_adversarial_matrix() {
        // Matrix where greedy row-0 picks col-0 (cost 10) leaving row-1 forced to col-1 (cost 100) => total 110.
        // Optimal global assignment is (0->1, 1->0) => 11 + 12 = 23!
        let cost = vec![
            vec![10.0, 11.0],
            vec![12.0, 100.0],
        ];
        let assign = hungarian_min_cost_assignment(&cost);
        assert_eq!(assign, vec![(0, 1), (1, 0)]);
    }

    #[test]
    fn test_branch_and_bound_subset_sum_25_candidates() {
        let mut cands: Vec<(usize, f64, i32)> = (0..20)
            .map(|i| (i, 1_000_000.0 + (i as f64) * 37_000.0, 2461000))
            .collect();
        // Inject 5-item exact Shaparak batch totaling 15,000,000 IRT
        cands.push((20, 2_100_000.0, 2461005));
        cands.push((21, 3_400_000.0, 2461005));
        cands.push((22, 4_200_000.0, 2461005));
        cands.push((23, 2_800_000.0, 2461005));
        cands.push((24, 2_500_000.0, 2461005));

        let picked = solve_subset_sum_bnb(&cands, 15_000_000.0, 100.0, 8).unwrap();
        let total: f64 = picked
            .iter()
            .map(|&idx| cands.iter().find(|c| c.0 == idx).unwrap().1)
            .sum();
        assert!((total - 15_000_000.0).abs() <= 100.0);
    }

    #[test]
    fn test_persian_dice_and_damerau_similarity() {
        assert!(persian_dice_similarity("كافه لمیز", "کافه لميز") > 0.99);
        assert_eq!(damerau_levenshtein("دیجیکالا", "دیجیکلا"), 1);
        assert_eq!(damerau_levenshtein("اسنپ", "انسپ"), 1);
    }
}
