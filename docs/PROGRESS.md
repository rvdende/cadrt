# Progress

State on 2026-12-18. [DESIGN.md](DESIGN.md) says what the parts are for.

## Suites

| Suite | Passed | Note |
|---|---|---|
| brep-bench (639 cases) | 202 | All 202 that the adapter has so far. The others need fillets, chamfers, offsets, shells and sweeps. Built with `rustc`; each file measured by the bench's own reader, not yet run through its harness |
| brep-conformance | not run | no adapter yet |

## Parts

| Crate | State |
|---|---|
| `numeric`, `geom`, `nurbs`, `shape` | Written, with tests |
| `brep` | Written: closed bodies, charts, regions |
| `meet` | Written: curve with surface, surface with surface |
| `engine` | Written: booleans of any number of bodies, coincident and touching faces included |
| `make` | Primitives, extrusion, revolution, screws, ruled lofts. Sweeps along paths and smooth lofts are missing |
| `measure` | Volume, area, moments. Distance, sections, meshes and the rest are missing |
| `edit` | Faces moved, replaced, drafted, pushed and deleted. Free-form faces cannot be pushed yet |
| `step` | Files written, AP214. Reading is missing |
| offsets, shells, fillets, chamfers | Not started |

## Compiled by what

The code is in Rattle's Rust dialect. The Rattle compiler is still building itself, so **so far only `rustc` has compiled
and tested the kernel**, in a workspace outside this repository. Whether Rattle accepts it is not known yet.

## Proved

Nothing yet. There are no contracts or specifications in the repository so far. What is to be proved is in the design.

## Trusted

Everything, until the first proofs land.

## Reviews

None yet.

## Next

1. Build the crates with Rattle, then contracts: the boundary's invariant, the engine's rule, interval arithmetic.
2. Fillets and chamfers, offsets and shells, sweeps along paths, on the engine.
3. The conformance adapter.
