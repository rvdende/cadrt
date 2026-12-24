# The design of cadrt

cadrt is a boundary-representation (B-rep) kernel in [Rattle](https://github.com/anthropics/rattle). This page says what
the kernel is made of, why, and what is proved about it. [PROGRESS.md](PROGRESS.md) says how far each part has come.

## One idea

A solid is a set of points. Every operation of a CAD kernel defines a new set from old ones: a union, everything within
`d` of a solid, everything a solid passes through as it moves, what a rolling ball cannot reach. The definition is a test
of a point: is it in the set? We call that test the operation's **oracle**. It is the same text as the operation's
specification over the real numbers.

The boundary of the result lies on surfaces that are known beforehand: a union's on the operands' faces, an offset's on
the faces moved, the pipes about the edges and the balls about the corners, a swept solid's on its envelope. We call
those surfaces, cut down to faces, the operation's **candidates**. They may overshoot, cross, or lie inside the result.

So one engine builds every solid:

1. **Arrange.** Cut the candidate faces along every curve in which they meet, into regions that no other face crosses.
2. **Ask.** A region is part of the result's boundary exactly where the oracle answers differently on its two sides, and
   its outside is the side that is out.
3. **Sew.** The regions kept share their edges, since the arrangement made each edge once. Join regions that lie on one
   surface.

A feature therefore needs no topology code of its own: it gives candidates and an oracle. If the candidates cover the
result's boundary, the result is right, whatever the shapes. That last sentence is a theorem (below), and it is why the
kernel needs no case analysis by shape.

Blends are booleans in this scheme: the solid less the material between the ball's sweep and the edge, or the solid with
the space there filled ([below](#blends)). Their tools' faces lie on the solid's own surfaces, so they meet it exactly.

## Layers

Each is a Rattle crate under `kernel/`, and uses only those above it.

| Crate | Contents |
|---|---|
| `numeric` | Tolerances, functions as Chebyshev series, polynomials' roots, quadrature, linear systems |
| `geom` | Points, vectors, frames, affine maps, boxes |
| `nurbs` | Rational B-spline curves and surfaces: evaluation, splitting, fitting to a tolerance |
| `shape` | The curves and surfaces of a boundary: their derivatives, inversion, implicit forms |
| `brep` | Solids: vertices, edges and faces. A value of the type is closed and consistently oriented |
| `meet` | Where curves and surfaces meet |
| `engine` | Arranging, asking and sewing |
| `make` | Primitives, extrusion, revolution, sweeps, lofts |
| `measure` | Volume, area, moments |
| `draw` | A solid as triangles and polylines: closed meshes, and drawings for a viewer |
| `skin` | Offsets, shells, sheets thickened |
| `blend` | Fillets and chamfers |
| `swept` | What a body passes through as it moves. Its walls are what the curves sweep along which it neither goes ahead nor trails; two walls of one motion meet along whole ways of it, found by crossing plane curves |
| `edit` | Faces moved, replaced, drafted, deleted |
| `step` | ISO 10303-21 files, written and read |

## Geometry

**Surfaces** are planes, cylinders, cones, spheres, tori and rational B-splines. Extrusions and revolutions of B-splines
are exactly rational B-splines. A surface with no rational form (a screw's side, a rolling ball's envelope along a curve)
is fitted once, when it is made, to a tenth of the model's tolerance, and from then on the B-spline is the surface. So
every later step, a STEP reader's included, sees the same geometry.

**Curves** are lines, circles, ellipses and rational B-splines. Where an intersection is a conic we make the conic. Any
other is traced: its points by Newton's method on both surfaces, its tangent and curvature from the surfaces' derivatives,
joined by quintic Hermite pieces that are halved until they are within the fitting tolerance.

**Tolerance.** A model has one length `δ`, below which two points are one. It is the larger of `2⁻³⁰` of the model's size
and the rounding of its largest coordinate (`numeric/src/tol.rt` derives both). Nothing else in the kernel decides that two
things coincide, and no operation has a tolerance of its own.

**Charts.** A face has no seam. Each surface maps a face one-to-one into the plane: a cylinder's or a cone's side and a
ball less a point go to a plane ring, with the angle round the axis as the angle and a length along it as the radius.
Loops are then plane curves, regions are told apart by winding numbers, and neither a period nor a pole is a special case.
The one closed surface with no such chart is a whole torus, which is made as two rings.

## Things a hair apart

Faces may lie nearer to each other than the tolerance without being one, or lean so little that rounding moves the line in
which they cross sideways by more than the tolerance. Four rules keep the result right and closed there:

1. **Each region is told by the exact side of its sample point.** The arrangement drawn is the exact one with points nearer
   than the tolerance made one. If every region is asked about by where its sample point truly is, the regions kept close
   up whatever was made one. A face counts as lying on a region only where the arrangement made the two one. That a face
   passes within the tolerance of a sample point says nothing.
2. **The line of two planes that lean by a hair is drawn first**, by a formula that is as good at any slant, and edges are
   cut where they cross that line. Each edge struck on the other plane by itself would give points off the line.
3. **Points joined along stretches shorter than the tolerance are one place**, and what never leaves such a place goes.
4. **About an edge, faces too near each other for their order to be read off their directions** are put in the order in which
   solid and none take turns. Where two orders fit, the solid is asked.

Checked on 6000 random pairs of boxes from 10⁻¹² to 10⁻⁴ apart: the volumes of all three booleans agree with rational
arithmetic to within the tolerance times the area.

## Blends

A fillet is what a ball leaves out that rolls along an edge touching both of its faces: inside the solid at an edge that
stands out, whose round takes away what the ball does not reach, and outside it at an inside corner, whose round fills
what the ball cannot enter. `blend` has no case for any shape of face. It finds where the ball goes.

- **Creases** (`crease.rt`). An edge stands out, is an inside corner, or is one at which its faces run on into each other,
  and those are one face to the ball. A chain goes on through a vertex to the edge bent the same way that leaves nearest to
  the way it came in, if the two differ by no more than 5°.
- **Ways** (`way.rt`). The centre of the ball is a radius from whatever it touches, so it goes where offsets of faces and pipes
  about edges cross. These are the candidates that `skin` draws for an offset solid, and the engine arranges them. A *way*
  is a stretch on which the ball cuts into nothing it heeds, with what it touches there. The ball starts beside the
  chosen edges and is followed from way to way: onto faces that theirs run on into, along the rims of ledges narrower than
  itself, about the ends of sharp edges.
- **Patches** (`patch.rt`, `round.rt`). Along a way the ball leaves a pipe, where it swings about a corner part of a ring, where
  it comes to rest part of itself. A patch stands for the points in front of it, up to the faces at the edge and no
  farther from the ball than the edges it rounds. The solid less the points of all patches, or with them, is then built
  like any other: arrange, ask, sew.
- **Turns tighter than the ball** (`tight.rt`). The widest ball that fits goes round them, and to either side its radius grows
  back to the full one as a cubic does. So the round has no crease.
- **Radii that change** (`vary.rt`, `course.rt`). The radius is a law along the chain. The ball that a place of the chain sets has
  its centre in the plane square to the chain there.
- **Chamfers** (`bevel.rt`). A strip between the lines on which it meets the faces, each its width from the edge, measured
  straight in the plane square to the edge. The section is a line, an arc, a conic or a quartic. A strip is cut into parts
  along each of which it meets one face on either side. Where several meet, each runs on to the others, or a plane closes
  the corner.

These rules hold for all of them:

- A result is refused if a ball does not fit the faces at the edges named, if the solid touches itself along such an edge, or if
  an edge of the result still goes through the middle of an edge that was to be blended.
- Where a pipe is tangent to a face, the direction of their line comes from the way of the ball. The cross product of the
  two normals is nothing but rounding there.
- Where a contact slides along an edge and turns back, the pipe would lie folded on itself. It is cut there.
- Across a turn of θ, pipes of radius `r` differ by about `rθ²`. Where that is within the fitting tolerance they share one
  section and nothing is put between them.
- Where texts differ on the result, both are offered. `Crossing` says whether two rounds that cross at a corner each run on
  into the face across, or end with their edges.

## The boundary

A solid is arrays of vertices, edges and faces. A face is a surface, a side and loops, and a loop is a list of edges with
directions, so that the face lies to the left of each, seen from outside. `brep` checks at construction, and its type
invariant then states:

- every index is in range;
- each loop runs end to end: a use's last vertex is the next one's first;
- every edge is used exactly twice, once each way.

So no operation can return an open or inconsistently oriented shell. A result that touches itself has separate edges on
each side of the contact.

## What is to be proved

The specification is over the reals, and the proofs are in AnTT. [PROGRESS.md](PROGRESS.md) says which of these are done.

- **The engine's rule** (`engine/specs`). Take any oracle and any line in general position. If the candidates cover the
  places where the oracle changes along the line, the regions kept are crossed exactly where it changes. So counting their
  crossings from infinity gives the oracle back: the kept boundary encloses the specified set and nothing else. Booleans,
  offsets and swept volumes are instances.
- **The boundary's invariant** (`brep`), as a type invariant that every constructor has to prove.
- **The mesh** (`draw`), as a type invariant too: each side of a triangle is one other's, run the other way.
- **Safety.** Every function: no undefined behaviour, whatever its input.

What is trusted is listed in PROGRESS.md: chiefly that candidates cover the boundary to within the tolerance, which rests
on Newton's method and on fitted surfaces, and is tested and not proved.
