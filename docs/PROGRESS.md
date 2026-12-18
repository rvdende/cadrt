# Progress

State on 2026-12-18. [DESIGN.md](DESIGN.md) says what the parts are for.

## Suites

| Suite | Passed | Note |
|---|---|---|
| brep-bench (639 cases) | not run | no adapter yet |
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
| `modify`, `step` | Not started |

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
2. STEP output and the bench adapter.
3. The conformance adapter.
4. Offsets, shells, fillets and chamfers on the engine.
