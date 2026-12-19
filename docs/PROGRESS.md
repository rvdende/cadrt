# Progress

State on 2026-12-19. [DESIGN.md](DESIGN.md) says what the parts are for.

## Suites

| Suite | Passed | Note |
|---|---|---|
| brep-bench (624 cases) | 443 | By the bench's own harness: 443 pass, none is wrong, 1 is built without a settled number to hold it against, 178 are refused, 2 are missing. Three of those refused are not followed where faces meet (below); the rest are not built yet: swept volumes, sweeps along paths, smooth lofts, fillets of varying radius or other sections |
| brep-conformance | not run | no adapter yet |

## Parts

| Crate | State |
|---|---|
| `numeric`, `geom`, `nurbs`, `shape` | Written, with tests |
| `brep` | Written: closed bodies, charts, regions |
| `meet` | Written: curve with surface, surface with surface |
| `engine` | Written: booleans of any number of bodies, coincident and touching faces included |
| `make` | Primitives, extrusion, revolution, screws, ruled lofts, pyramids, and sheets of curves extruded or turned. Sweeps along paths and smooth lofts are missing |
| `measure` | Volume, area, moments. Distance, sections, meshes and the rest are missing |
| `edit` | Faces moved, replaced, drafted, pushed and deleted. Free-form faces cannot be pushed yet |
| `step` | Files written, AP214. Reading is missing |
| `trial` | Tests that need several crates, each against a volume in closed form, on frames that are aslant |
| `skin` | Solids grown and shrunk, shells, sheets thickened; corners rounded or sharp. An offset that folds over itself is refused |
| `blend` | Fillets by a rolling ball and chamfers, mitred or closed flat, along any edges. A fillet's radius is the same all along; a chamfer's widths may change. At an inside corner where edges that stand out meet one that does not the ball rolls about what is there, as the spec of a rolling ball has it |

## Speed

Measured when 202 cases passed, and not since: against cadrs on one quiet core of gray, over those cases, each timed alternately and the least of two kept: geometric mean
0.81 of cadrs's time, 34 cases more than twice as slow, totals 7.1 s against 4.9 s (13.5 s before searches had a tree of
boxes and polynomials stopped allocating). Against [concrete](https://github.com/Paulllux/concrete) (C++, MIT) 2.8 times as
slow; the gap is widest where it has closed forms for quadrics and patches and we trace.

## The language

All of the kernel is plain Rattle, in `.rt` files. It began as Rust, in files that can hold no contracts, while the
Rattle compiler was still building itself. The two versions were compared on all 202 cases: 182 of the STEP files are the
same but for their headers, and the other 20 have as many faces, with volumes and areas alike to 1e-9.

A number is a `Real` (`numeric/src/real.rt`), the library's `MaybeNan<f64>`. Its arithmetic is that of doubles, is
specified in full, and needs no proof at each operation that the result is a number.

    bazel test //kernel/...         # every crate's tests
    bazel build //kernel/numeric    # with proofs
    bazel run //kernel/shape:shape.dev    # what is open, once a crate's rule no longer says `proved = False`

Rattle has to be checked out beside this repository, with its compiler built (`../rattle/rattle/build/rattle`).

## Proved

No undefined behaviour, which in plain Rattle includes every index in bounds and no overflow of an integer:

- `geom`, all of it. Its one contract so far: `V3::at` requires an index below 3.
- `numeric`, but for `cheb`, `roots` and `solve`, whose bounds of indices are open.

The other twelve crates say `proved = False`. **An unproved crate is less safe than the Rust was:** plain Rattle leaves
bounds and overflows to the proof and checks nothing at run time, where Rust would have stopped with an error.

**Nothing is proved yet of what a function returns.** That an interval encloses the real result, the boundary's
invariant and the engine's rule are still to be stated and proved.

## Trusted

What an unproved crate does, and what every function returns.

## Reviews

Three reviews of the kernel for what is fitted to cases, or breaks on input that was not foreseen, are in [AUDIT.md](AUDIT.md), with what
has been fixed and what is open.

## Next

1. Contracts: interval arithmetic encloses the real result, then the boundary's invariant and the engine's rule. Open goals of
   safety, crate by crate, from `numeric` up.
2. Fillets of varying radius, swept volumes, sweeps along paths, smooth lofts, on the engine.
3. The conformance adapter.

## Known faults

- Offsets past a surface's radius of curvature need the moved face cut where it crosses itself: refused
  (`offset/elliptic-cylinder-shrunk-past-its-curvature`, `offset/l-block-rounded-inside-grown-past-its-round`).
- `edit/rounded-box-top-rim-chain-deleted` is refused: curves where extended faces meet are not followed.
- `measure` and the methods that halve until they fit give up without a word at their least step.
