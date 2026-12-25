# Audit 2026-12-19 (reviewer 1: numeric geom nurbs shape measure). [ ] open, [x] fixed with a test
[x] 1 mass.rt columns start at plane frame's origin / cone apex: far frame -> hang, precision. start at face's extent; `fine` from the terms summed
[x] 2 cheb turns: NaN or jump along an isoline -> u split forever. never split a way at its limit; Field::foot should always have a value
[x] 3 BSurface::bounds/BCurve::bounds don't shrink inside a knot span -> no pruning
[x] 4 Curve::tangent reversed at upper end if C'=0 (even order); threshold absolute ONE; split.rs reach loops for zero speed
[x] 5 Surface::normal spline: zero where side's derivative vanishes without pole (doubled control points)
[x] 6 ellipse_foot: point on major axis gives vertex (a=10,b=1,p=(5,0) true t=0.865); Curve::clip wrong for ellipse arcs
[x] 7 cheb pieces/turns: local feature between nodes; break at other surface's knot cells
[x] 8 Surface::cone negative h -> apex wrong side (pyramid tip below plane)
[x] 9 closed profile with a corner at its closing point (teardrop) extruded: region has() Out everywhere. halve closed paths with a corner
[x] 10 heading at spline pole: raw u used as radians when way doesn't wrap
[x] 11 nurbs kinks: misses corner where a side's derivative vanishes
[x] 12 sheet turning(): chord zero -> turn 0 (closed single bezier span)
[x] 13 alike/knots_in: inner knots multiplicity degree+1 -> singular solve -> NaN
[x] 14 Tol::of fit below noise(reach) far from origin
[ ] 15 fit places/fit_values/fit_surface give up silently (fit_values and fit_rows now say when rounding leaves a function unknown; fit_surface does not)
[x] 16 spline::sample flatness from 3 points -> hull
[x] 17 NaN loops: Sheet::beyond, spline::foot, roots::bernstein, spline::integral
[x] 18 BCurve::bezier no degree check
[x] 19 bernstein flat with very uneven weights (slow)
[x] 20 cone gap below apex
Fillet cases left after first run: cylinder-rim-to-dome eye-across-a-bar l-block-end-mixed l-prism bezier-dome nurbs-cylinder-rim(timeouts) drafted-cross tee vane rounded-box-sides rounded-pocket-walls rounded-block-top-moved-up rounded-box-top-rim-chain star-handle(volume; sketch?) l-block-rounded-inside-grown

# Reviewer 3: make edit skin step (M = item number)
A wrong solid returned as Ok:
[x] M1 spin: x from box middle -> skew frame gives wrong radii (cone(frame z=(1,0,1), x toward (1,1,0),2,1,3) 1.6% low); middle on axis -> empty body. x = ±axis.z × w.frame.z by signed extent
[x] M2 tube.rt outward: heading at mid but rail tangent at start -> flipped sides (loft circle r1->r3 over height 1; twisted screw)
[x] M3 loft never orients wires by direction first->last (section z=3 -> z=0 inside out; facing frames)
[x] M4 between ignores Path.along for splines
[x] M5 between coaxial circles ignores arcs' angles (90° sector to one turned 30°)
[x] M6 pyramid circle, tip below plane (Surface::cone h<0) (= audit1 #8)
[x] M7 axis crossing from samples (done with rule.within)
[x] M8 torus c.x ~ r within tol -> one decision: major = minor
[x] M9 Wire::on: loops crossing/self-crossing not refused
[ ] M10 screw: overlapping turns and an axis inside are refused; an edge on the axis is refused too, and has an answer
B refused / broken candidates:
[ ] M11 change.rt room & skin cover: fixed room one diagonal past the OLD body (push cube top by 3; taper apex far up; sharp wedge)
[x] M12 join smooth -> touch promise false (teardrop hollow)   [x] M13 pipe/ball touch promises  [x] M22 covers one group in change.rt:90 [x] M26 thicken crossing sheets group 0. cure: promise excludes only the shared curve
[ ] M14 shell with open face tangent to kept (box top filleted, open top, inward): end wall square to face
[x] M15 near.rt hit: only nearest open edge gates; judge against every end edge
[x] M16 sharp growth of cone with apex: judge apex by gap  [x] M17 side of apex from arbitrary normal  [ ] M18 corner side: angle-weighted pseudonormal (Baerentzen & Aanaes)
[ ] M19 creases meeting a sheet's rim (several at one vertex): ball + gate planes
[x] M20 closed one-curve loop with a corner at closing: tube draw, pyramid, (=audit1 #9) halve
[x] M21 halved compares ends exactly -> within tol
[x] M23 rule::solid guesses -> refuses if unknown. [x] M23b a rule that tells: l-block-inside-round-deleted, rounded-block-top-moved-up, rounded-box-sides, rounded-pocket-walls, star-handle are refused for want of it
[ ] M24 pipe `clear` tested at one end  [ ] M25 nearest foot of trimmed free-form face
C: [ ] M27 extrude_sheet in-plane line refused [ ] M28 draft round r<0 [ ] M29 thicken negative back [ ] M30 fence smooth at midpoint only; moved only line/circle [ ] M31 lumps unwrap_or(0) [ ] M32 VERTEX_LOOP not at pole [ ] M33 pipe along edge convex->concave

# Reviewer 2: brep meet engine (B = item number; snapshot e796a91, before d00c13b)
[x] B1 region enclosed: slit loop [p, back] blows up (runs_left replaced it in d00c13b: TEST a slit, straight in tilted frame + curved)
[x] B2 Region::limit: pole angle as limit only for splines; lemon/apple torus tips too. use every surface's poles()
[x] B3 Region::window/bounds sampled: exact extremes of u,v along edges; join edges' boxes for cyl/cone
[?] B4 stray from one midpoint (fixed d00c13b by step(); test beside_a_wave)
[?] B5a clear() 26 directions (fixed d00c13b)  [x] B5b closed non-sphere charts: curve through the rim's pole (ellipsoid halved by plane through axis)
[x] B6 spline poles with differing normals = tips (oblique/elliptic cone cut by plane through tip) -> arcs dropped
[x] B7 sew couples: order by tangent angle first, bend only on ties (parabola at half edge length)
[x] B8 split reach/at: endless for zero end speed; 4 samples -> sign of (p-o).p'
[x] B9 Chart cut_up/whole: torus cover without loops -> cover as two rings, drop cut_up
[x] B10 sections/follow: End::Out means two things; count lost; stops put onto both surfaces
[x] B11 hits: overlap with part of a spline surface -> break where foot crosses knot lines (with #7)
[?] B12 settle thin hole (fixed d00c13b)
[x] B13 conic flat: huge ellipses (EPS*a > fit) -> rational Bezier arc in the box like open
[x] B14 inners rows 4..4096 then edge point -> intersect curves themselves / refuse
[?] B15 1/64 (fixed d00c13b)
[x] B16 dissolve: same surface tested only over shared edge's length -> both faces' boxes
[x] B17 solid look/holds: no hit toward own face -> None, holds -> refuse
