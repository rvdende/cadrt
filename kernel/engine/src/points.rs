// SPDX-License-Identifier: MIT OR Apache-2.0
use geom::V3;
use std::collections::HashMap;

/// Points of which no two are closer than a tolerance.
pub struct Points {
    pub all: Vec<V3>,
    merge: f64,
    /// The points by the cube of a grid they are in. Its cubes are as wide as the tolerance, so a point's near ones are
    /// in its own cube or one next to it.
    grid: HashMap<[i64; 3], Vec<usize>>,
}

impl Points {
    pub fn new(merge: f64) -> Points {
        Points { all: Vec::new(), merge, grid: HashMap::new() }
    }

    fn cube(&self, p: V3) -> [i64; 3] {
        p.array().map(|x| (x / self.merge).floor() as i64)
    }

    pub fn find(&self, p: V3) -> Option<usize> {
        let [a, b, c] = self.cube(p);
        let mut best: Option<(f64, usize)> = None;
        for x in a - 1..a + 2 {
            for y in b - 1..b + 2 {
                for z in c - 1..c + 2 {
                    let Some(near) = self.grid.get(&[x, y, z]) else { continue };
                    for &i in near {
                        let d = self.all[i].dist(p);
                        if d <= self.merge && best.map_or(true, |b| d < b.0) {
                            best = Some((d, i));
                        }
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The point's number, that of one already there if one is near.
    pub fn add(&mut self, p: V3) -> usize {
        if let Some(i) = self.find(p) {
            return i;
        }
        let cube = self.cube(p);
        self.all.push(p);
        let i = self.all.len() - 1;
        self.grid.entry(cube).or_default().push(i);
        i
    }
}
