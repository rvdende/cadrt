# References

What the kernel's methods rest on, and what was only looked at. A source is read in full, or as far as noted, before code
is built on it. Ideas and theorems are taken from papers and books, and text or code only where the licence allows.

## Used

| Source | Read | Where |
|---|---|---|
| Bao, Shen, Wang, *Fast and Robust Point Containment Queries on Trimmed Surface*, [arXiv 2510.25159](https://arxiv.org/abs/2510.25159) | method and proofs | `brep/region.rt`: an edge counts as its chord for a point outside a convex bound on it, and is halved for any other. Their bound is an ellipse from the largest derivative. Ours is taken from a Chebyshev series, as our edges are mapped into a chart and have no control points there. `brep/chart.rt`: the loops that go round a torus all go round it alike (their proposition 4.3). |
| Spainhour, Gunderman, Weiss, *Robust Containment Queries over Collections of Rational Parametric Curves via Generalized Winding Numbers*, [arXiv 2403.17371](https://arxiv.org/abs/2403.17371) | method | The same replacement, with control polygons as the bound. |

## For the work ahead

| Source | Read | What for |
|---|---|---|
| Burr, Hauenstein, Lee, *Certified surface approximations using the interval Krawczyk test*, [arXiv 2602.07718](https://arxiv.org/abs/2602.07718) | theorem 2.1 | The check that a traced curve is real and the only one near |
| Bartoň, Elber, Hanniel, [*Topologically guaranteed solution of surface–surface intersections via no-loop and single-component tests*](https://gershon.cs.technion.ac.il/papers/TopolGuarSSI.pdf) | yes | When a box holds a single branch |
| Dupont, Lazard, Lazard, Petitjean, [*Near-optimal parameterization of the intersection of quadrics*](https://hal.archives-ouvertes.fr/inria-00071229) | abstract | Exact curves for every pair of quadrics |
| Adsul, Machchhar, Sohoni, [arXiv 1305.7351](https://arxiv.org/abs/1305.7351) and [1405.7457](https://arxiv.org/abs/1405.7457) | first one, part of the second | Swept volumes: where the envelope folds over itself |
| Patrikalakis, Maekawa, Cho, [*Shape Interrogation for Computer Aided Design and Manufacturing*](https://web.mit.edu/hyperbook/Patrikalakis-Maekawa-Cho/) | contents | Intersections, offsets |
| Williams, Rossignac, [*Mason: Morphological Simplification*](https://faculty.cc.gatech.edu/~jarek/papers/Mason2.pdf) | abstract | Rounding and filling as what a ball can reach |

Rolling-ball rounds have no open source as complete as the survey by Vida, Martin and Várady (*Computer-Aided Design* 26,
1994), which we have not read. What a corner of mixed rounds looks like is a choice there too, so we state ours in
`DESIGN.md`.

## Other kernels

leancad (Lean 4) and cadrs (Rust), both MIT OR Apache-2.0, and concrete (C++, MIT) are read for methods. A file that
ports from one says so.
