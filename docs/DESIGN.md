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
A torus is closed both ways. It is cut along one of the face's own loops that goes round it, and unrolled across that
loop, so that a face may wind about it on any slant. How often the loops of a region go round must add up to nothing.
Which side of its loops a region lies on is told by the sign of the area they enclose, which stays right where a fitted
edge crosses its neighbour by less than the fitting tolerance.

## Where surfaces meet

**Lines and conics are made, not traced.** The difference of two quadrics is linear where they share their second-degree
part, and a product of two planes where they meet in plane curves. Either way the section is that of one of them with a
plane: a line, a circle, an ellipse, or an arc of a conic as a rational quadratic over the part in question. Each formula
is chosen so that the numbers it works with are no larger than the drawing needs, so it holds for planes a hair from an axis
and for centres a million diameters off. A shortcut is taken only if its curve lies on both surfaces to within what
rounding explains.

So are two more families. A plane that cuts a sheet made by a slide or a turn aslant, or through its axis, meets it in the sheet's own
profile, slid or turned as it stands there (`conic.rt`, `moved`). And where one motion carries two surfaces along
themselves, they meet in trails of that motion: lines or circles, through the places where their profiles in one plane cross
(`section.rt`, `carried`). If the profiles touch or run together there, the pair goes the general way.

**Everything else is traced**, from known places to known places. Known are the places where an edge of one face meets the
other face, where edges meet, where surfaces touch, and the saddles at which lines cross. A line that closes inside both
faces meets no edge. It turns back in each parameter of a surface, and is found there.

- A place is left along every direction in which the surfaces part neither way. At a contact these come from the two second
  forms: none where one surface stays on one side of the other, and four at a saddle.
- Along a line the angle between the surfaces keeps its sign. Where it changes, two lines cross, and all ways that leave the
  crossing are followed.
- A step is the quintic that has both ends' directions and curvatures. It is taken if it stays within the fitting tolerance of
  both surfaces, turns by less than a quarter, and passes no known place that is not also on it.
- Where the surfaces lean by a small angle `θ`, a place on the line is known sideways only to rounding over `θ`. A line that
  comes abreast of a known place within that ends there.
- Before any of this the distance from one surface over each cell of the other is written in Chebyshev polynomials, with a bound on what
  they miss. Cells over which it keeps its sign hold no line, and a pair without other cells needs no search.
- Lines drawn for one pair of faces are crossed with each other, and a point that cuts a line lies on every face that has the line
  there.

## What rounding leaves

Three questions come up everywhere, and each has one answer in the kernel.

1. **How well is a value known?** To the rounding of the largest number it was computed from (`noise(reach)`). For a surface that
   includes the coordinates of its own centre, however far away. Nothing is searched for, fitted or told apart more finely.
2. **Is a sign certain?** Only above what is unsure and what a fit may miss together. A search for changes of sign ends as soon as the
   sign is certain over the stretch, or where the stretch is as short as places are known.
3. **How closely can a curve be fitted?** No closer than its points are known. A fit measures this itself: it asks for the same
   points a hair further along, and what then changes is noise. Where noise alone misses by more than `δ` the operation is
   refused.

What isn't known is never reported as nought: a search that cannot tell says so, and the operation is refused.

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

Curved faces that lie almost on each other follow the same rules, and five more:

5. **What an edge lies on is claimed for the stretches where it does**, never for the whole edge. Between two places where it
   crosses a face it may still lie in it to within the tolerance.
6. **A contact is one place only as far as it is known**: along the direction in which the surfaces bend apart by `b`, to the
   root of the rounding over `b`, and along the direction in which they do not, anywhere.
7. **An outline that runs out along a line and straight back loses that stub.** Such stubs come from places known to the fitting
   tolerance on lines that cross at a slight angle. Dropping them changes no edge's count.
8. **A crossing is known no better than its faces are.** How far the given edges of a face lie off its surface tells how well the
   surface is known. Where a place known before lies on the curve, and both are nearer the surface than that, it is the
   crossing. Without this a ball's way that runs smoothly from a wall onto a fitted round is cut twice, up to some 10⁻⁴ apart, and
   the sliver between the cuts spoils what is made from the body later. Exact faces keep every crossing they have.
9. **Faces thinner than the tolerance may vanish.** The volume is then off by no more than twice the tolerance times their area.

Checked on 6000 random pairs of boxes from 10⁻¹² to 10⁻⁴ apart: the volumes of all three booleans agree with rational
arithmetic to within the tolerance times the area. Checked too on some 3600 pairs of curved bodies, each a copy of the other moved or
turned by 10⁻¹⁰ to 10⁻⁴: every volume that is answered agrees with the integral over the skin of what the motion gains.
About one pair in two hundred, all of them less than 4·10⁻⁶ apart, is refused.

## What is not worked out

Most of a large solid is far from what an operation does to it. These are left out, each for a reason that holds for any shape:

- **Faces that nothing comes near are not asked about.** Across an edge that only two regions use, both are kept or both dropped:
  the oracle's answer changes across the boundary and nowhere else. So one region's answer goes on from edge to edge. Faces that
  something comes near are all asked, and that the kept ones close up is a check on the curves that were found.
- **An edit arranges only the faces it changes** with the surfaces it brings, and learns from them on which sides of the old
  surfaces the solid lay.
- **Boxes come first.** Surfaces, curves and their parts are held in trees of boxes, which are filled where a search comes by.
- **A known line is divided out.** Where two faces share a curve, their distance over one of them is nought along it. As a
  polynomial it is divided by that line, once where they cross and twice where they touch, and what is left tells whether they
  meet anywhere else.
- **A face that a motion carries along itself sweeps nothing.** It is no wall of what the body passes through, and only its edges
  count, for the faces beside it.
- **A curve is fitted over knots foretold from what it is made of.** Where the curves and surfaces it follows are smooth to rounding,
  a joint of theirs gets one knot, and elsewhere as many as their break there asks for (`nurbs/src/joints.rt`).
- **What is found out about a shape is kept only if it depends on nothing but the shape.** The same question has the same answer
  to the last bit, whatever was asked before it.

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
- A blend is refused if it finds no end where its edge has one: if its run turns back from the wall at its end before its section has
  passed it.
- An end wall is a face whose plane crosses the run at the end of the edge. Faces with the normal of a face beside the edge run it on
  and are none.
- A place where the arrangement lost a curve matters only if the ball can be there.
- Where texts differ on the result, both are offered. `Crossing` says whether two rounds that cross at a corner each run on
  into the face across, or end with their edges.

## Offsets

A solid grown, shrunk, hollowed or a sheet thickened is bounded by its faces moved along their normals. `skin` draws these, and at
edges that open either a pipe about the edge or, if corners are to be `sharp`, the moved faces run on until they meet.

- **A sharp corner is judged by all faces of its joined ends** (`near.rt`, `mitres`). Edges that vanish at this thickness are taken as
  one corner. Of the faces at a far end only planes speak, as the plane that touches a curved face there says nothing of the corner.
- **A free-form face is run on as far as the mitre needs**, and only while it stays regular: where its narrowest width across the new
  strip gets lost, the step is halved. A curve is run on by no more than its last span at a time.
- **At a rim where faces join smoothly** a shell with `sharp` corners ends flush with the plane of the opened face, and one without
  rounds over.

## Edits

An edit moves, replaces, tilts or deletes faces, and the faces round them are run on or cut back to meet what is new. The
candidates are the new surfaces and those of the faces round them, run on through a room about the body. The oracle is learnt
from the body as it was. Nothing is worked out from how its faces hang together.

- **Each face is a half-space**, and says of a place whether it lies behind it. Near the faces of the edit the old body is some
  combination of these half-spaces by "and" and "or". On either side of every region of its boundary it is known what each face
  says and whether there is solid, and that is all that is noted. The new body is the same combination of the new half-spaces.
- **What was not seen is told by what was** (`rule.rt`). A place behind every face that a solid place is behind is solid, and one in
  front of every face that an empty place is in front of is empty. If both hold, or neither, the edit is refused.
- **A face speaks only as far as its joints** (`fence.rt`). Where faces join smoothly, one that bends would come back into the body,
  or into the space beside it, if it were run on. Beyond the plane square to it along such an edge a face that stands out
  says "solid" and a hollow one "empty", so that its neighbour decides. Where a hollow face joins one that stands out, or one bends
  both ways, neither word is right, and the two are one sheet of which the nearer face speaks.
- **Where that cannot tell, faces that join smoothly count as one** and the nearest speaks for all, provided that what was seen of the
  old body then does not contradict itself.
- **A face is drawn only as far as it speaks.** Beyond a joint it says the same on both of its sides, so it bounds nothing there. A
  face with such joints all round is taken as it is.
- **The room grows only where that can help.** If the result does not close, the refusal holds each gap with the extent of all that
  meets there (`Refusal::Open`). A gap whose surroundings lie inside the room is final. Any other may close in a wider
  room, up to the size at which rounding reaches the fitting tolerance.

A piece that is missing leaves a gap, and the edit is refused. Only a closed skin that is missing as a whole would go unnoticed.

## Numbers in the code

The tolerances are in `numeric/src/tol.rt`, and every other number is derived. These are the ones whose reason is not plain where
they stand:

| Where | Number | Why |
|---|---|---|
| `measure/src/mass.rt` | 16 points a stretch | With `n` points a quarter turn of a cosine is off by `(π/2)^(2n+1) (n!)⁴ / ((2n+1) (2n)!³)`, less than rounding from 8 on. Moments hold products that turn up to twice as fast, and the same rule serves with half its points to tell what is missed. Rounding leaves a sum unsure by half a unit for each point |
| `numeric/src/quad.rt` | the last four terms | What a rule misses is judged by the last terms of the integrand's Legendre series. The first term missed is twice as far along, and they go on falling as the last two pairs did |
| `blend/src/tight.rt` | an eighth | A cubic rises over the straight line between its ends by no more than an eighth of the rise of the line |
| `meet/src/section.rt` | 5 places | Two different conics share four points at most |
| `shape/src/surface.rt`, `sheet.rt` | a quarter of a period | Newton's steps at least halve, so a first step of a quarter keeps the whole way under half a period, where the nearest turn is the right one |
| `brep/src/region.rt` | the golden section | Other faces do nothing special at the ratio farthest from the simple ones, so a sample point there seldom lies on one |
| `engine/src/split.rt` | 1/32 of a turn | Lines that leave a corner more nearly alike than this are compared again as far out as both still keep to how they set out |
| `meet/src/trace.rt`, `aside` | ∛ε of the size | A slope taken by differences over a step `h` is off by `ε/h` through rounding and by `h²` through the bend of the curve, and these are alike there |
| `meet/src/trace.rt`, `cusp` | (merge/size)^¼ of a sheet's range | At a fold the place goes with the square of the parameters. A place within `√(merge·size)` of a fold is within the root of that part of the range from it |
| `meet/src/trace.rt`, `told` | a half, within twice the blur | Where surfaces touch along a line rounding leaves the place of a contact unknown by `blur/bend`. If the bends change by half within that they say nothing of the ways that leave it |
| `meet/src/trace.rt`, `around` | √(merge·size), doubled | The least circle on which the surfaces come apart by more than `merge` shows the ways that leave its middle. Bends of one over the size part them by `merge` at the first |
| `meet/src/net.rt`, `fresh` | half the size | A place whose line is known no better than that is no start of one |
| `meet/src/walk.rt`, a step | fit/64 | A quintic misses by the sixth power of its length, so a step that misses by a 64th of what it may can be twice as long next time |
| `meet/src/walk.rt`, `ahead` | an eighth of a turn | A known place is ahead if it lies more along the line than beside it |
| `shape/src/sheet.rt`, `drains` | a half | Newton's steps go on to a foot from every place from which the first of them at least halves the way (Kantorovich) |
| `shape/src/sheet.rt`, `settled` | a half | A step that brings less than half of what its own model foretells is halved. So the distance goes on falling until it can fall no more, also from a corner of the range |
| `shape/src/sheet.rt`, `beyond` | √ε | Newton's steps square what is left. Once a step is under the root of rounding the next one is rounding |
| `shape/src/surface.rt`, `follow` | √PART of a stretch | Where a curve runs along a pole or a fold no step is short enough, so the least step bounds the work: 2¹³ steps a stretch |
| `shape/src/orbit.rt`, `is_round` | 2p + 1 places a span | The square of the distance from the axis of a rational curve of degree `p`, less the radius, is a fraction whose top has degree `2p`, so it is nought everywhere if it is at `2p + 1` places |
| `brep/src/outline.rt`, `times` | a third of a turn | An arc of less than half a turn lies on one side of its chord, and the cosine of half a third is a half, so nothing is divided by a small number |
| `make/src/profile.rt`, `crossing_at` | where a way has left its tangent by `merge` | Found by doubling, for the way that does so first. Nearer the directions of two curves that part are alike to rounding, and farther other parts of the profile come in |
| `nurbs/src/fit.rt`, `QUINTIC` | 5 | The least degree that takes a place, a direction and a bend at both ends of a span |
| `edit/src/change.rt`, `change` | the body's size, then `(n + 1)²` times it | Most edits end within the body's size. The number of rooms grows as the logarithm of the logarithm of how far the faces run |
| `skin/src/draw.rt`, `stays_off` | none | The distance to a plane, cylinder, cone, sphere or torus changes no faster than the place moves. So a pipe of radius `r` about an edge touches such a face moved by `r` and never crosses it, and only free-form faces are asked |
| `blend/src/way.rt`, `joined` | θ²·r ≤ fit | Two pipes that meet at the angle θ can share their last section if it lies on both, and it is off by the square of the angle times the radius |
| `swept/src/pass.rt`, `turned` | √(merge/size) | A trail that only grazes a face tells its own direction no better than this |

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
