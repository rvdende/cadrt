// SPDX-License-Identifier: MIT OR Apache-2.0
use geom::Bounds;

/// The pairs of a box of the first list and one of the second that meet, by sweeping a plane along x.
pub fn pairs(a: &[Bounds], b: &[Bounds]) -> Vec<(usize, usize)> {
    let mut starts: Vec<(f64, bool, usize)> = Vec::with_capacity(a.len() + b.len());
    for (first, list) in [(true, a), (false, b)] {
        for (i, x) in list.iter().enumerate() {
            if !x.is_empty() {
                starts.push((x.lo.x, first, i));
            }
        }
    }
    starts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = Vec::new();
    let mut open: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for (x, first, i) in starts {
        let (own, other, list) = if first { (0, 1, b) } else { (1, 0, a) };
        open[other].retain(|&j| list[j].hi.x >= x);
        let here = if first { &a[i] } else { &b[i] };
        for &j in &open[other] {
            if here.meets(&list[j]) {
                out.push(if first { (i, j) } else { (j, i) });
            }
        }
        open[own].push(i);
    }
    out
}
