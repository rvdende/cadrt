# What was reported on cadrs

cadrt's sibling [cadrs](https://github.com/netrondev/cadrs) is an older kernel, and its issues and pull requests tell what went wrong
in it. This says what cadrt does in each case.

Parts of cadrs's kernel follow code under the LGPL, so nobody who works on cadrt opens it, nor the changes in its pull
requests. Others wrote down from the words of each report only what the shape was, what was asked of it, and what is right.
The tests here and every fix that they led to were made from those descriptions alone.

The reports name 142 issues and pull requests. 95 have a test of their own, and 47 have none, for the reasons below.

## Tested

A test bears the number of its report, `issue_N_…` or `pull_N_…`, in `kernel/trial/src`: `reported.rt`, `rebuilt.rt`, `sized.rt`,
`further.rt` and `files.rt`. Where a report gives no sizes, the test takes sizes of its own, so it shows the kind of shape, not the very part.
Volumes are held against closed forms or a second way to build the same body.

33, 43, 61, 63, 85, 104, 105, 107, 111, 114, 115, 155, 156, 165, 211, 212, 220, 221, 224, 237, 246, 247, 250, 277, 279, 280, 281, 288, 289, 291, 293, 297, 300, 301, 354, 358, 379, 382, 409, 410, 413, 419, 421, 436, 457, 482, 488, 503, 507, 515, 517, 519, 520, 525, 526, 527, 531, 534, 573, 574, 578, 583, 584, 585, 586, 588, 589, 590, 591, 592, 595, 599, 600, 601, 604, 605, 614, 622, 629, 640, 651, 924, 934, 937, 945, 946, 948, 952, 953, 958, 962, 963, 986, 987, 988.

## Told by the test of another report

These describe a shape that another number's test already builds, or one of its kind.

| Report | Test of |
|---|---|
| 62 | 85 (rounds of the rims of an outward shell's opening; see also below) |
| 108 | 115 |
| 119 | 114 |
| 149 | 165 (the grazing cut; the rounds of that report have no sizes) |
| 159, 160 | 156 |
| 164 | 155 |
| 240 | 237 |
| 242 | 277 (the kind only: the report has no sizes) |
| 261 | 220 |
| 380 | 382 (the body's round; the sheet's is not offered) |
| 394 | 288, 291 |
| 416 | 409 |
| 516 | 503, 507 |
| 552 | 534 |
| 575 | 574 |
| 594 | 573, 586, 589, 592 |
| 596 | 601 |
| 615, 661, 668 | 614 |
| 638 | 629, 640, 946, 953 |
| 658 | 651 |
| 928, 933 | 924 |
| 943 | 934 |
| 983 | 962, 986, 988 |

289 and 365 are about two of NIST's files, CTC 05 (AP203) and FTC 08 (AP242). Both pass brep-conformance's own check on them, which runs
outside cadrt's tests. Trying all 33 of NIST's files showed that a saved view was taken for a placed part, for which five were
refused. They are read now, and `issue_289_a_saved_view_of_a_part_places_nothing` tests it.

## Not offered by cadrt

| Report | What it needs |
|---|---|
| 628, 964 | A round over a whole face, between the two beside it. Part of 62 needs it too |
| 337, 338, part of 212 | Regions picked from a sketch, and circles drawn twice in it |
| 197, 223, 284, 504 | Sheets as bodies: guided lofts, projected curves, split faces, fills, curve networks, blends between faces, mirrored sheets |
| 219 | Meshes read in as solids |
| 239 | The radius of a round, read from a body |

222 and parts of 223 are solids carried along a path. cadrt has them, and brep-bench tests them, but no test here bears those numbers.

## Not told well enough to build

355, 641, 671, 676, 677, 685, 859 and 869 name a part that is not described, most of them the #3DBenchy boat.

## Where cadrt still does less than a report asks

These have a test for what works.

- 62, 520: rounds wider than the face between two walls are refused, as brep-conformance's API says.
- 85: a chamfer is measured in the plane square to the edge, not along the face.
- 108: a round that gets narrower by itself to fit its face. A radius that changes evenly is offered.
- 457: a chamfer's cone is not carried on past the flat it starts from.
- 574: a sweep whose profile keeps its orientation is not offered.
- 578: corners whose bend is steady with the lines beside them are not offered in sketches.
- 584: all four top edges of the web rounded in one call are refused.
- 594, 601, 629: a ball that meets a rim rides on it. Cutting the round off there (`rim_other: cut`) is not offered.
- 622: meshes take a distance, not an angle.
- 934: two rounds that meet over a sharp edge do not mitre.
- 987: a round of 2.7 or more folds over itself and is refused.
- 614: faces of a file that close no solid are given back as open, and not made into bodies.

## Where cadrt answers otherwise

- 958 wants a round of 2 mm on a groove 1.4 mm deep refused. cadrt builds it: by brep-conformance's API the ball rides on the rim of
  the shallow end. A test checks that the ball never enters the body.

The pan of 958 has 36 grooves. With its 72 long edges rounded it is hollowed and wrapped in a test. With all 216 edges rounded that takes
30 s for each, too long for the runner, so there the test takes a pan of 12 grooves, and the whole one was built by hand on 2026-12-25.
