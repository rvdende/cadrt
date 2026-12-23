# Progress

State on 2026-12-23. [DESIGN.md](DESIGN.md) says what the parts are for.

## Suites

| Suite | Passed | Note |
|---|---|---|
| brep-bench (624 cases) | 579 | By the bench's own harness: 29 are refused, 12 run out of time, 2 are missing, 1 is built without a settled number to hold it against, and 1 is called wrong (`swept/tumbling-torus-half-turn`, of whose STEP file the harness gets no triangles). The twelve are bodies that tumble or turn round a torus, bodies carried along a spline, and the five-axis dome |
| brep-conformance 3.0.2 (5136 cases, without NIST's files) | 4649 | cadrt offers what 4858 of the cases call, and passes 95.7% of those. 57 fail, none crash, 13 run out of time, 139 are refused. 37 of those that fail are creases where a chain turns more tightly than its ball, which were not judged before cadrt answered `raycast`. [The run](results/conformance.txt) |

## Parts

| Crate | State |
|---|---|
| `numeric`, `geom`, `nurbs`, `shape` | Written, with tests |
| `brep` | Written: bodies, charts, regions. That a body is closed is a type invariant, and proved |
| `meet` | Written: curve with surface, surface with surface |
| `engine` | Written: booleans of any number of bodies, coincident and touching faces included |
| `make` | Primitives, extrusion, revolution, screws, ruled and smooth lofts, pyramids, sweeps along paths, and sheets of curves extruded or turned |
| `measure` | Volume, area, moments, and section areas, each integrated about the region's own middle |
| `draw` | Meshes of solids, edges and their hidden parts as polylines, and the least distance between two solids. That a mesh is closed is a type invariant, and proved |
| `swept` | What a body passes through as it slides, turns or screws, one motion after another |
| `edit` | Faces moved, replaced, drafted, pushed and deleted. Free-form faces cannot be pushed yet |
| `step` | Files written, AP214. Read: AP203, AP214 and AP242, faceted and tessellated faces, every kind of spline and conic, voids, and assemblies with their placements; loose faces are sewn by `engine::stitch` and mended within the file's own uncertainty |
| `trial` | Tests that need several crates, each against a volume in closed form, on frames that are aslant |
| `skin` | Solids grown and shrunk, shells, sheets thickened; corners rounded or sharp. An offset that folds over itself is refused |
| `call` | The protocol of brep-conformance (1.1.0): every request, its refusals and its replies, read from and written to JSON lines, and `call`, the one function through which every request reaches a kernel. Proved |
| `cadrt` | `call`'s kernel trait, carried out by cadrt's crates; `cadrt/serve` is the adapter, a program that answers standard input with `call::serve`. What the program reads, writes and exits with is proved |
| `blend` | Fillets by a rolling ball and chamfers, mitred or closed flat, along any edges. A fillet's radius is the same all along; a chamfer's widths may change. At an inside corner where edges that stand out meet one that does not the ball rolls about what is there, as the spec of a rolling ball has it. Runs that meet at a corner where every other edge bends as they do are rounded apart and cross there; about a turn tighter than itself the ball pivots, and covers what lies between its runs up to the plane through its centre. A chain runs on through turns within `chain_angle` (5°); the ball rides the rim of a ledge narrower than itself; a round run on past its edge stops where its ball has passed the face it runs into; a ball too big for the bend it rolls round is refused |

## Speed

Against [concrete](https://github.com/Paulllux/concrete) (C++, MIT), over the 469 cases that both passed on 2026-12-19, each on one
core and the least of three: 3.7 times as slow by the geometric mean, totals 51 s against 1.5 s. The worst are offsets of spheroids and
rims of splines, where the time goes to the point of a spline surface that is nearest. cadrt uses one thread.

Measured when 202 cases passed, and not since: against cadrs on one quiet core of gray, over those cases, each timed alternately and the least of two kept: geometric mean
0.81 of cadrs's time, 34 cases more than twice as slow, totals 7.1 s against 4.9 s (13.5 s before searches had a tree of
boxes and polynomials stopped allocating).

## The language

All of the kernel is Rattle, in `.rt` files. A module with `#![dialect(Rust)]` has its indices and overflows checked at run
time; one without has them proved. The kernel began as Rust, while the Rattle compiler was still building itself. The two versions were compared on all 202 cases: 182 of the STEP files are the
same but for their headers, and the other 20 have as many faces, with volumes and areas alike to 1e-9.

A number is a `Real` (`numeric/src/real.rt`), the library's `MaybeNan<f64>`. Its arithmetic is that of doubles, is
specified in full, and needs no proof at each operation that the result is a number.

    bazel test //kernel/...               # every crate's tests
    bazel build //kernel/cadrt/serve      # the adapter, with its proofs: a minute once the library is built
    tools/prove.sh shape                  # what is open in one crate

Rattle has to be checked out beside this repository, with its compiler built (`../rattle/rattle/build/rattle`).

## Proved

`bazel build //kernel/cadrt/serve` builds the adapter with a verdict, down to Rattle's model of the x86, with no axioms and no
module left out. It says of the program that answers brep-conformance:

- **It has no undefined behaviour, whatever its input.** This covers every crate it links. Indices and overflows of integers
  are proved in bounds in `geom`, `call` and most of `numeric`; everywhere else (`#![dialect(Rust)]`) they are checked at run
  time and stop the program with a panic. The checks cost nothing that can be measured: over twelve sessions the geometric mean
  is 0.98 of the unchecked adapter's time (`tools/timeit.py`). None of the 5136 conformance cases panics.
- **It only reads standard input and writes standard output.** It exits 0 only after the input has ended, with one line of
  reply, ended by a newline, for each line of the input that is not blank, the last included if no newline ends it; and it
  exits 1 just after a call that failed. That every reply is one line rests on a proof that the JSON it writes holds no
  newline: text is escaped, and the digits of a double are those of the library's proved `Display`.

It may still panic, run out of memory or stack, or never end.

`call`, the protocol, is proved in what it returns, for any kernel whose methods return:

- a solid that a reply hands out is new, its handle names it, and the session grows by just it; no reply that hands out
  nothing changes the session; `reset` empties it;
- a handle that names no solid, a request that the protocol says every kernel must refuse (doc/api.md, Refusals), and a
  command the protocol does not have are refused, with the kind the protocol gives them;
- handles stay at or below 2^53.

Of the geometry two things are proved, each as a type invariant, so that no function anywhere can make a value without it:

- **The boundary of a solid is closed** (`brep::Body`): every index is in range, each loop runs end to end, and every edge is
  used exactly twice, once each way. The check at the only constructor is proved to imply it, and so is every way to turn a
  body over, move it or join it to another.
- **The mesh of a solid is closed** (`draw::Mesh`): each side of a triangle is one other's, run the other way.

Faults planted in the code that each of these rests on (13 and 9 of them) were all refused by the prover.

## Trusted

Where a solid's vertices, edges and faces lie: that the closed boundary is that of the set the operation defines. It rests on
the candidates covering that boundary, on Newton's method and on fitted surfaces, and is tested, not proved. Nor is it proved
that no function panics or runs for ever. Rattle's own trusted base is in its `docs/THREAT_MODEL.md`.

## Reviews

Three reviews of the kernel for what is fitted to cases, or breaks on input that was not foreseen, are in [AUDIT.md](AUDIT.md), with what
has been fixed and what is open.

## Next

1. Corners tighter than the ball: past the turn the ball should go on, shrinking to keep touching both walls and the top, where
   now it pivots and leaves a crease. This needs the envelope of a ball that changes as it moves (a canal surface), and so do
   fillets of varying radius and full rounds. Then the other blends not offered yet: several radii at a corner, curvature
   matched, between named faces, corners set back.
2. The refusals of what cadrt should build, most of them blends along chains of earlier rounds and rims.
3. Contracts: the engine's rule, then the kernel's own obligations in `call::Kernel`'s contracts.
4. No panics: the bounds of indices proved instead of checked, module by module, from `numeric` up.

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
