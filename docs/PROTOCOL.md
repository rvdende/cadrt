# The serve protocol

`serve` is the kernel as a program. Another program (cadrs's `cadrs_kernel::CadrtKernel`) starts it, writes requests to
its standard input and reads the replies from its standard output. The two share no code, only this protocol.

## Lines and words

One request is one line. Every request gets exactly one reply, in order. Words are separated by single spaces.

| Word | Written as |
|---|---|
| Real | The 64 bits of the IEEE-754 double, in lowercase hexadecimal, with no prefix or padding: `1.0` is `3ff0000000000000`, `0.0` is `0`. Every number goes across exactly. |
| Int | Decimal. |
| Body | The Int that a reply gave for it. A body lives until `free`. |
| Vec | Three Reals. |
| Frame | Nine Reals: the origin, the z axis and the x axis. The axes are made unit and square as `Frame::toward` makes them. |
| Affine | Twelve Reals: where the x, y and z axes go, then the shift. |
| Wire | A Frame, the number of loops, and each loop: the number of its pieces, then each piece, in the frame's x and y: `L x0 y0 x1 y1` (a segment), `A cx cy r start sweep` (an arc, angles in radians), `E cx cy a b start sweep` (an arc of an ellipse). |
| Ints | A count, then that many Ints. |

A reply is `ok` and its words, or `no KIND WHY`, where `KIND` is `unsupported`, `invalid` or `failed` (the kernel's
refusals) or `bad` (a request that does not parse), and `WHY` is the rest of the line. A reply of many lines is `ok N`
followed by `N` lines.

## Requests

| Request | Reply |
|---|---|
| `hello` | `ok cadrt 1`: the name and the protocol's version |
| `block Frame sx sy sz` | `ok Body` |
| `cylinder Frame r h` | `ok Body` |
| `cone Frame r0 r1 h` | `ok Body` |
| `ball Frame r` | `ok Body` |
| `torus Frame major minor` | `ok Body` |
| `extrude Wire Vec` | `ok Body` |
| `revolve Wire Frame angle` | `ok Body`, turned about the frame's z axis through its origin |
| `screw Wire Frame rise angle` | `ok Body` |
| `loft Wire Wire` | `ok Body` |
| `pyramid Wire Vec` | `ok Body` |
| `join Ints` | `ok Body` |
| `common Ints` | `ok Body` |
| `cut Body Ints` | `ok Body`, the first less the others |
| `moved Body Affine` | `ok Body` |
| `fillet Body r Ints` | `ok Body`, the edges given rounded |
| `chamfer Body flat N` then N times `edge face w0 w1 v0 v1` | `ok Body`. `face` is the face that the first width of each pair is on; `w0 w1` are the widths where the edge starts, `v0 v1` where it ends. `flat` is 1 to close corners flat, 0 to mitre them |
| `shell Body t outward sharp Ints` | `ok Body`, with the faces given left open. `outward` and `sharp` are 0 or 1 |
| `grow Body t sharp` | `ok Body` |
| `shrink Body t sharp` | `ok Body` |
| `delete Body Ints` | `ok Body`, the faces given taken away and the gap closed |
| `move Body Affine Ints` | `ok Body`, the faces given moved |
| `draft Body angle pull neutral Ints` | `ok Body`; `pull` and `neutral` are Vecs |
| `mass Body` | `ok area volume cx cy cz` and the nine Reals of the inertia, row by row |
| `bounds Body` | `ok` and six Reals: the least corner, then the greatest |
| `faces Body` | `ok N`, then a line for each face: `KIND area`, the face's box (six Reals, as `bounds`), and its surface's Frame and size (ten Reals). `KIND` is `plane`, `cylinder`, `cone`, `sphere`, `torus` or `spline`. A plane's frame has its z axis out of the body. The size is the radius of a cylinder or sphere, the major radius of a torus, and nought otherwise; a cone's frame has its apex at the origin. A spline's frame and size are nought |
| `edges Body` | `ok N`, then a line for each edge: `KIND`, the points where it starts, where it is halfway along its parameter, and where it ends (nine Reals), and the faces on its two sides (two Ints, the same twice for a seam). `KIND` is `line`, `circle`, `ellipse` or `spline` |
| `step Body name` | `ok N`, then the N lines of an AP214 file |
| `free Body` | `ok` |

A request that the kernel cannot do yet is answered `no unsupported`. A body's faces and edges are numbered as `faces`
and `edges` list them, and `fillet`, `chamfer`, `shell`, `delete`, `move` and `draft` take those numbers.
