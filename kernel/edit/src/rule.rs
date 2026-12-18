// SPDX-License-Identifier: MIT OR Apache-2.0

/// What a solid's faces say of the points beside them.
///
/// Each half is one side of a surface that faces of the solid lie on, its inner side being where the solid is beside
/// those faces. A point is placed by which halves it is in, and by which side of each fence it is on.
#[derive(Clone, Debug)]
pub struct Place {
    pub inner: Vec<bool>,
    pub left: Vec<bool>,
}

/// A place beside a face of one of the halves.
#[derive(Clone, Debug)]
pub struct Seen {
    pub half: usize,
    pub place: Place,
    pub solid: bool,
}

/// The halves and the fences that count.
pub struct Counts {
    pub halves: Vec<bool>,
    pub fences: Vec<bool>,
}

/// Whether there is solid at a place, as places seen tell it.
///
/// To go further in is never to leave the solid: where a place seen is solid, so is each that is in all the halves which
/// that is in, and where it is not, neither is any that is in no others. Between fences only the halves whose faces are
/// there have a say. Of a place that this leaves open the most like it tells.
pub fn solid(seen: &[Seen], c: &Counts, at: &Place) -> bool {
    let valid = || seen.iter().filter(|s| c.halves[s.half]);
    let apart = |s: &Seen| (0..c.fences.len()).filter(|&i| c.fences[i] && s.place.left[i] != at.left[i]).count();
    let Some(near) = valid().map(apart).min() else { return false };
    let here: Vec<&Seen> = valid().filter(|s| apart(s) == near).collect();
    let mut counts = vec![false; c.halves.len()];
    for s in &here {
        counts[s.half] = true;
    }
    let of = |p: &Place| -> Vec<bool> { (0..counts.len()).filter(|&i| counts[i]).map(|i| p.inner[i]).collect() };
    let x = of(at);
    let below = |p: &[bool], q: &[bool]| p.iter().zip(q).all(|(p, q)| !p || *q);
    let mut says = [false, false];
    let mut best = (usize::MAX, false);
    for s in here {
        let y = of(&s.place);
        if if s.solid { below(&y, &x) } else { below(&x, &y) } {
            says[s.solid as usize] = true;
        }
        let far = x.iter().zip(&y).filter(|(p, q)| p != q).count();
        if far < best.0 {
            best = (far, s.solid);
        }
    }
    if says[0] != says[1] { says[1] } else { best.1 }
}
