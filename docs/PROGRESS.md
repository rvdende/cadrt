# Progress

State on 2026-12-25. [DESIGN.md](DESIGN.md) says what the parts are for.

## Suites

| Suite | Passed | Note |
|---|---|---|
| brep-bench (624 cases) | 592 | By the bench's own harness on this state: none is wrong, 19 are refused, 8 run out of time, 2 are missing, and 3 are built without a settled number to hold them against. 8 of those refused ask for what cadrt does not offer yet, gears cut by hobs and mills carried along splines. The eight are tori that tumble, and bodies carried along a spline |
| brep-conformance 3.0.2 (5136 cases, without NIST's files) | 4957 | cadrt offers what 4969 of the cases call, and passes 99.8% of those. 1 fails, 2 run out of time, 9 are refused, none crash. [The run](results/conformance.txt) |
| NIST's files, by brep-conformance (33) | 32 | With that suite's own check. `ap242/nist_ftc_07_asme1_ap242-e2.stp` runs out of time |
| Reports on cadrs (142 numbers) | 95 tested | [What was reported](REPORTS.md) says which are tested, which are not offered and why |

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
| `edit` | Faces moved, replaced, drafted, pushed and deleted, as far as the faces round them reach (a push of 30,000 times the body's size is right, one of 100,000 times is refused). Rounds beside a pushed face stay where they are and are cut back or run on. Free-form faces cannot be pushed yet |
| `step` | Files written, AP214. Read: AP203, AP214 and AP242, faceted and tessellated faces, every kind of spline and conic, voids, and assemblies with their placements; loose faces are sewn by `engine::stitch` and mended within the file's own uncertainty; a face on a surface that closes with a corner, or has creases, is cut into smooth ones, and one whose outline does not close is refused |
| `trial` | Tests that need several crates, each against a volume in closed form, on frames that are aslant |
| `skin` | Solids grown and shrunk, shells, sheets thickened; corners rounded or sharp. An offset that folds over itself is refused |
| `call` | The protocol of brep-conformance (1.1.0): every request, its refusals and its replies, read from and written to JSON lines, and `call`, the one function through which every request reaches a kernel. Proved |
| `cadrt` | `call`'s kernel trait, carried out by cadrt's crates; `cadrt/serve` is the adapter, a program that answers standard input with `call::serve`. What the program reads, writes and exits with is proved |
| `blend` | Fillets by a rolling ball and chamfers, mitred or closed flat, along any edges. A fillet's radius may change evenly along its chain (`vary`), and so may a chamfer's widths. At an inside corner where edges that stand out meet one that does not the ball rolls about what is there, as the spec of a rolling ball has it. Runs that meet at a corner where every other edge bends as they do are rounded apart and cross there; in a turn tighter than itself the ball goes on, and what it sweeps is cut where it crosses itself. A chain runs on through turns within `chain_angle` (5°); the ball rides the rim of a ledge narrower than itself; a round run on past its edge stops where its ball has passed the face it runs into; a ball too big for the bend it rolls round is refused |

## Speed

Against [concrete](https://github.com/Paulllux/concrete) (C++, MIT), over the 594 cases that both build, each alone on one core,
the least of three first runs, with the STEP file written: 2.26 times as slow by the geometric mean (1.75 ms against 0.77 ms), and
1.86 times in the middle case. cadrt is the faster in 151 of the cases and within twice concrete's time in 313. The first race, on
2026-12-24 over 589 cases, had it 7.1 times as slow. What is left is mostly swept bodies (19 times), where concrete has a route of
its own for each kind of tool and motion and cadrt has one for all, and free-form solids (10 times). For this race the adapter was
built with `whole_program = True`, which is worth 3% and which the build files do not set yet. cadrt uses one thread. The race was
run on commit 0c1ed40. Timed the same way shortly before commit 10c6cc8, cadrt took 1.61 times concrete's time by the geometric mean:
7.5 times for swept bodies, 5.6 for free-form solids and 4.4 for milled ones. The race itself has not been run again.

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

1. Speed: sweeps and free-form solids.
2. Every operation tried at the edges of what its definition allows, on frames that are aslant, against closed forms.
3. The blends not offered yet: several radii at a corner, curvature matched, between named faces, corners set back, full rounds.
4. Contracts: the engine's rule, then the kernel's own obligations in `call::Kernel`'s contracts.
5. No panics: the bounds of indices proved instead of checked, module by module, from `numeric` up.

## Checked

Beside the two suites and each crate's own tests. The last is of this state, the others are of commit 6c7a100 and were not run again,
though `engine`, `blend`, `skin` and `edit` have changed since:

- 7500 random pairs of boxes a hair apart, every boolean against its exact volume in rational arithmetic: none wrong, 7 refused.
- 2400 random pairs of round, turned and free-form bodies a hair apart, against what the volumes of their booleans must add up to
  and against the most that their difference can hold: none wrong, 23 refused.
- 1580 pushes, moves and deletions of faces, 424 of them beside rounded edges, against the same parts built another way: all right.
- Every bench case after each change, against the answers of the state before: volumes, areas and faces.

## Known faults

- Shrinking a body with rounded grooves back by what it was grown by does not end (stopped after 100 s and more).
- Hollowing and wrapping a pan of 36 grooves with all 216 edges rounded takes 30 s for each, rounding included.
- The volume of NIST's FTC 07 (AP242) takes more than 60 s, nearly all of it spent on evaluating splines.
- The least distance between two bodies that nearly coincide over a whole face is slow: 10 to 55 s for a shaft a hair off the axis of its
  bore. Every pair of triangles is settled by itself before the bodies are asked whether they cross.
- **Commit 2e94de1 gives wrong solids without a word** for many edits of faces beside rounded edges, and earlier commits, which were
  not tried again, probably do too. Neither suite has such a case. Eight families of parts (posts, slots, bent pipes, bosses, holes,
  capsules, blocks rounded all over) were pushed, moved and deleted in 424 ways whose results can be built another way: 46 came
  out with a wrong volume, 245 were refused, 133 were right. Raising the floor round a boss with rounded foot and rim by 0.7 gave
  1049.21, not 1140.37. All 424 are right now, and `trial/src/pushes.rt` tests a part of each family.
- Five of the suite's fillets build in one frame and are refused when the body is moved and turned, or the other way round.
- `fillets/analytic-pairs-off-axis` `17cb8f6279510014` fails by a truth that takes a cone without end where the pocket's wall ends at
  its floor. The two other kernels in the suite's reports that build it, kentron and opencascade, agree with cadrt to 1e-5. To be
  raised with the suite.
- Curved bodies whose walls lie one to three tolerances apart may be refused: about one in 100 of the random pairs above. So are
  rounds whose radius is within a few tolerances of that of the round they cross.
- Free-form faces: two that share only part of a patch are refused, and one beside a face that is moved or deleted is not run on past
  its own edge (`modify/delete-faces-closing-past-their-edges`).
- A round that ends at an unnamed edge of a few degrees is refused, and so are chamfers that would have to die out at a tip.
- A mesh of a face whose outline crosses itself is never finished.
- Offsets past a surface's radius of curvature need the moved face cut where it crosses itself: refused
  (`offset/elliptic-cylinder-shrunk-past-its-curvature`).
- Swept bodies: turns of a screw that overlap those before them are refused, as a wall that crosses itself is not cut there. A
  ring slid so nearly in its own plane that it folds over itself is built in some cases and refused in others, and at the very limit
  of that the kernel never ends; tori that tumble and rings carried along a spline run out of time.
- `measure` and the methods that halve until they fit give up without a word at their least step. A fit of something that
  jumps is the worst of it: it crowds its knots at the jump, and every later search on the surface works through them.
