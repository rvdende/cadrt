# cadrt

cadrt is a boundary representation (B-rep) CAD kernel written in [Rattle](https://github.com/anthropics/rattle), whose compiler
checks proofs about a program down to the machine code it makes. The program that answers for the kernel is proved free of
undefined behaviour whatever its input, and a solid whose boundary is not closed cannot be made. What the kernel cannot do it
refuses, with the reason.

It makes primitives, extrusions, revolutions, screws, sweeps along paths and lofts; joins, cuts and intersects them; rounds and
bevels edges, with radii that may change along the way; grows, shrinks, shells and thickens; moves, tilts, replaces and deletes
faces; finds what a body passes through as it moves; measures volumes, areas and moments; and reads and writes STEP files.

[DESIGN.md](docs/DESIGN.md) says how it works and [PROGRESS.md](docs/PROGRESS.md) how far it has come.

## Example

A plate with a bored post, rounded at the foot of the post ([the whole program](examples/bracket/src/main.rt)):

```rust
fn bracket() -> Made<Body> {
    let at = |z: Real| Frame::WORLD.at(v3(30.0, 20.0, z));
    let plate = block(&Frame::WORLD, [60.0, 40.0, 8.0])?;
    let post = cylinder(&at(Real::new(8.0)), 12.0, 22.0)?;
    let bore = cylinder(&at(Real::new(0.0)), 7.0, 30.0)?;
    let part = cut(&join(&[&plate, &post])?, &[&bore])?;
    let foot = part.edge_at(v3(42.0, 20.0, 8.0)).unwrap();
    fillet(&part, &[foot], 4.0, Crossing::RunOn)
}
```

`bazel run //examples/bracket > bracket.step` writes it as a STEP file and prints its volume, 24812.5897578173. The exact volume is
19200 + 6566/3·π − 128·π² = 24812.5897578174.

## How it works

Every operation is a test of a point, "is it in the result?", and a set of faces that cover the result's boundary. One engine does
the rest. It cuts the faces along every line in which they meet, asks the test about both sides of each piece, keeps the pieces
where the answers differ, and sews them together. A round is what a rolling ball leaves, a shell is what lies within the thickness
of a wall, and neither has a rule for any special shape.

Lines, circles, ellipses and arcs of conics are made exactly. Every other curve is traced by Newton's method on both surfaces and
fitted within one tolerance, a billionth of the model's size.

| Crate | Contents |
|---|---|
| `numeric`, `geom`, `nurbs`, `shape` | Numbers and tolerances, vectors and frames, B-splines, and the curves and surfaces of a boundary |
| `brep` | Solids: vertices, edges and faces, closed by the type's invariant |
| `meet`, `engine` | Where curves and surfaces meet, and the engine: arrange, ask, sew |
| `make`, `sheet`, `swept` | Primitives, sweeps and lofts; open sheets; what a body passes through as it moves |
| `blend`, `skin`, `edit` | Rounds and bevels; offsets and shells; edits of faces |
| `measure`, `draw`, `step` | Volumes, areas and moments; meshes and drawings; STEP files |
| `call`, `cadrt` | The protocol of [brep-conformance](https://github.com/springcraft-ai/brep-conformance), and the program that answers it |
| `trial` | Tests that need several crates, against volumes in closed form |

## What is proved

- The adapter `kernel/cadrt/serve` and every crate it links have no undefined behaviour, whatever the input. It reads only standard
  input, writes only standard output, and answers each request with one line. The proof goes down to Rattle's model of the x86 and
  uses no axioms.
- The boundary of every solid and the mesh drawn of it are closed.
- The protocol: which solid a reply hands out, what a handle may name, and which requests must be refused.

Where the faces of a solid lie is tested, not proved, and a program may still panic or run out of time.
[PROGRESS.md](docs/PROGRESS.md) has the details.

## Building

Check out [Rattle](https://github.com/anthropics/rattle) beside this repository, build its compiler as its own documentation says, and
install [Bazelisk](https://github.com/bazelbuild/bazelisk).

    bazel build //kernel/cadrt/serve      # the adapter, with its proofs
    bazel test //kernel/... //examples/...
    bazel run //examples/bracket > bracket.step

## License

MIT or Apache-2.0, at your option.
