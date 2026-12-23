# Progress

State on 2026-12-23. [DESIGN.md](DESIGN.md) says what the parts are for.

## Suites

| Suite | Passed | Note |
|---|---|---|
| brep-bench (624 cases) | 579 | By the bench's own harness: 579 pass, none is wrong, 1 is built without a settled number to hold it against, 30 are refused, 12 run out of time, 2 are missing. The twelve are bodies that tumble round a torus, bodies carried along a spline, and the five-axis dome, which is now built right but in 180 s |
| brep-conformance 3.0.2 (5136 cases, without NIST's files) | 4582 | cadrt offers what 4770 of the cases call, and passes 96.1% of those. 30 fail, none crash, 21 run out of time, 137 are refused. [The run](results/conformance.txt) |

## Parts

| Crate | State |
|---|---|
| `numeric`, `geom`, `nurbs`, `shape` | Written, with tests |
| `brep` | Written: closed bodies, charts, regions |
| `meet` | Written: curve with surface, surface with surface |
| `engine` | Written: booleans of any number of bodies, coincident and touching faces included |
| `make` | Primitives, extrusion, revolution, screws, ruled lofts, pyramids, and sheets of curves extruded or turned. Sweeps along paths and smooth lofts are missing |
| `measure` | Volume, area, moments, and section areas, each integrated about the region's own middle. Distance, meshes and the rest are missing |
| `swept` | What a body passes through as it slides, turns or screws, one motion after another |
| `edit` | Faces moved, replaced, drafted, pushed and deleted. Free-form faces cannot be pushed yet |
| `step` | Files written, AP214. Read: AP203, AP214 and AP242, faceted and tessellated faces, every kind of spline and conic, voids, and assemblies with their placements; loose faces are sewn by `engine::stitch` and mended within the file's own uncertainty |
| `trial` | Tests that need several crates, each against a volume in closed form, on frames that are aslant |
| `skin` | Solids grown and shrunk, shells, sheets thickened; corners rounded or sharp. An offset that folds over itself is refused |
| `call` | The protocol of brep-conformance (1.1.0): every request, its refusals and its replies, read from and written to JSON lines, and `call`, the one function through which every request reaches a kernel. Proved |
| `cadrt` | `call`'s kernel trait, carried out by cadrt's crates; `cadrt/serve` is the adapter, a program that answers standard input with `call::serve` |
| `blend` | Fillets by a rolling ball and chamfers, mitred or closed flat, along any edges. A fillet's radius is the same all along; a chamfer's widths may change. At an inside corner where edges that stand out meet one that does not the ball rolls about what is there, as the spec of a rolling ball has it. Runs that meet at a corner where every other edge bends as they do are rounded apart and cross there; about a turn tighter than itself the ball pivots, and covers what lies between its runs up to the plane through its centre. A chain runs on through turns within `chain_angle` (5°); the ball rides the rim of a ledge narrower than itself; a round run on past its edge stops where its ball has passed the face it runs into; a ball too big for the bend it rolls round is refused |

## Speed

Against [concrete](https://github.com/Paulllux/concrete) (C++, MIT), over the 469 cases that both passed on 2026-12-19, each on one
core and the least of three: 3.7 times as slow by the geometric mean, totals 51 s against 1.5 s. The worst are offsets of spheroids and
rims of splines, where the time goes to the point of a spline surface that is nearest. cadrt uses one thread.

Measured when 202 cases passed, and not since: against cadrs on one quiet core of gray, over those cases, each timed alternately and the least of two kept: geometric mean
0.81 of cadrs's time, 34 cases more than twice as slow, totals 7.1 s against 4.9 s (13.5 s before searches had a tree of
boxes and polynomials stopped allocating).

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
- `call`, all of it, with what it returns. Every request of brep-conformance goes through `call::call`, which is generic over
  the kernel, so its proof holds of any kernel whose methods return. It proves that:
  - a solid that a reply hands out is new, its handle names it, and the session grows by just it; no reply that hands out
    nothing changes the session; `reset` empties it;
  - a handle that names no solid, a request that the protocol says every kernel must refuse (doc/api.md, Refusals), and a
    command the protocol does not have are refused, with the kind the protocol gives them;
  - handles stay at or below 2^53.

  `call::serve`, the adapter's loop, is proved against the system calls it makes, in the manner of Rattle's `cat`: it only
  reads standard input and writes standard output; it exits 0 only after the input has ended, with one line of reply,
  ended by a newline, for each line of the input that is not blank, the last included if no newline ends it; and it exits 1
  just after a call that failed. That every reply is one line rests on a proof that the JSON it writes holds no newline:
  text is escaped, and the digits of a double are those of the library's proved `Display`.

The other thirteen crates say `proved = False`. **An unproved crate is less safe than the Rust was:** plain Rattle leaves
bounds and overflows to the proof and checks nothing at run time, where Rust would have stopped with an error.

**Nothing is proved yet of what a function returns.** That an interval encloses the real result, the boundary's
invariant and the engine's rule are still to be stated and proved.

## Trusted

What an unproved crate does, and what every function returns.

## Reviews

Three reviews of the kernel for what is fitted to cases, or breaks on input that was not foreseen, are in [AUDIT.md](AUDIT.md), with what
has been fixed and what is open.

## Next

1. The 137 refusals of what cadrt should build, most of them fillets along chains of earlier rounds and rims; then the
   functions of the protocol not offered yet (`distance`, `interference`, the fillets of
   several or varying radii).
2. The kernel's own obligations in `call::Kernel`'s contracts, and the crates under `cadrt` proved safe from `numeric` up,
   so that the adapter's binary carries a verdict down to the x86 model.
3. Contracts: interval arithmetic encloses the real result, then the boundary's invariant and the engine's rule. Open goals of
   safety, crate by crate, from `numeric` up.
4. Fillets of varying radius, sweeps along paths, smooth lofts, on the engine.

## Known faults

- Two rounds that cross: `fillets/crowned-bar-on-a-hub` takes the union of what each takes run on into the face across,
  `fillets/slight-chain-kinks` measures each to its own end and overlaps them in the wedge between. They agree where the
  faces across are square to the edges, and not between arcs at a slight inward kink, where the second arc's round run on
  stays inside the first arc's wall. cadrt runs on; those kinks are refused. To be raised with the suite.

- Offsets past a surface's radius of curvature need the moved face cut where it crosses itself: refused
  (`offset/elliptic-cylinder-shrunk-past-its-curvature`, `offset/l-block-rounded-inside-grown-past-its-round`).
- `edit/rounded-box-top-rim-chain-deleted` is refused: curves where extended faces meet are not followed.
- Swept bodies: turns of a screw that overlap those before them are refused, as a wall that crosses itself is not cut there. So
  are some rings that fold over themselves as they go (`swept/ring-pushed-in-*`); tori that tumble and rings carried along a
  spline run out of time.
- `measure` and the methods that halve until they fit give up without a word at their least step. A fit of something that
  jumps is the worst of it: it crowds its knots at the jump, and every later search on the surface works through them.
- Unproved plain Rattle checks no index and no overflow at run time (`checked_operations` is off outside the Rust dialect), so
  an index past the end reads whatever lies there. A crash of the adapter is most likely that.
- `distance` and `interference` are not offered: the gap between two solids needs closest points between any two faces,
  edges and corners.
