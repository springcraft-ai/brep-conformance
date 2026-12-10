# Review of the 3.0.0 results

A running list, kept while going through the new tests' results by hand. Nothing here is filed or
fixed yet. Kernels are lettered A–F, as CLAUDE.md keeps their names to the registry and the results.

## 1. `booleans/degenerate/conic-meridian-cut-near-its-pole` cannot tell the tip from an empty result

- **Test:** a paraboloid x² + y² ≤ 8z, 8 high, intersected with a box whose top is h above the pole,
  h = 1e-2, 1e-4 or 1e-6. The intersection is the tip, volume 4πh² (1.3e-3, 1.3e-7, 1.3e-11 mm³),
  radius √(8h) (0.28, 0.028, 0.0028 mm). Too small to see in the viewer, so it looks empty.
- **Gap:** the volume bound (1.26e-3 mm³) and area bound (5.4e-4 mm²) scale with the inputs, so an
  empty intersection passes every case, even at h = 1e-2. No sample point lands in the tip, and the
  intersection's piece count is not asked.
- **Kernels:** all five do keep the tip (kernel A matches to ~1e-17), so no result is wrong today.
- **Fix:** require the intersection to be one solid; judge its volume and area against the tip's own
  size; add sample points inside the tip and the boundary point at its apex.
- **Check also:** every test whose expected result is far smaller than its inputs, e.g.
  `booleans/tolerance/hole-a-hair-from-breaking-through`.
- **Release:** 3.0.1, Tests fixed.

## 2. `booleans/degenerate/rod-crossing-a-wider-rod-touching-it-inside`: the outer-touching cases have the same blind spot

- **Test:** besides the inner cases (rods of radius 5 and 2 crossing, intersections 63.9 to 123.1
  mm³, judged fine), an outer twin: rods of radius 4 and 1.5 crossing square, axes d = 5.5 apart, so
  touching from outside, at d = 5.5, 5.5 ± 5e-8 and 5.5 ± 1e-6.
- **Gap:** where they overlap by δ (d = 5.5 − δ), the intersection is a lens of volume about
  π·δ²·√(R·r): 7.7e-12 mm³ at δ = 1e-6, 1.9e-14 at δ = 5e-8. The volume bound is 7.0e-4 mm³, so an
  empty intersection passes, as in item 1. The overlapping and the apart cases cannot be told apart
  by the boolean checks; only the distance query sees the difference, and that is a separate
  function.
- **Kernels:** all five give ~0 here; no result is wrong today that the test could see.
- **Fix:** with item 1, as one rule for every test whose expected result is much smaller than its
  inputs: judge the result's volume and area against its own size, require the right number of
  pieces (one lens where they overlap, none where apart), and put a boundary point at the lens.
- **Not a suite issue in this test:** kernel D's failure on case 10 (d = 3 + 1e-7). Its intersection
  is exact where the case puts the rods, and about the whole narrow rod (201 mm³ against 94.6) once
  both are moved (B6, and B12's moments as a result).

## 3. A failure in a moved run cannot be seen on the report

- **Seen on:** `booleans/degenerate/rod-crossing-a-wider-rod-touching-it-inside`, case 10, kernel D.
  It fails B6 and B12, but the rendering and the STEP file are of the intersection where the case
  puts the rods, which kernel D gets right (with one extra edge by the near-tangent node, which
  changes no measure). The wrong solid, about the whole narrow rod, is the moved one, and the report
  neither keeps nor shows it.
- **Fix:** where a check that moves the operands (B6, B12, B25, B43) fails, save that result as
  well, and let the case page show it beside the first one, labelled with the motion.
- **Release:** a reporting change; no verdict moves.
- **Widened:** save and show every derived result a check builds and then judges, not only the moved
  one: the solid read back from STEP (B17) and the solid built again (B20, B44). Seen on
  `booleans/lemon-and-apple`, where a failure lies only in the read-back solid, which is never
  saved.

## 4. A misclassified point is not recorded, so a classify failure cannot be seen

- **Seen on:** `booleans/degenerate/sphere-cut-beside-or-through-a-pole`, kernel C, case 1 (and 5
  more). Kernel C's intersection is exact (volume to 1e-12, area to 2e-10), so the rendering matches
  the others; it fails B9 because its `classify` puts 3 to 12 of 4096 points on the wrong side. It
  fails exactly the six cases where the plane passes through a pole, none where it passes beside
  one: a classifier fault at the sphere's pole, kernel C's, not the suite's. Two of the six also
  fail B17 (the STEP round trip's first moment off by thousands).
- **Also:** `booleans/overlap/ball-and-rod-off-axis`, kernel C, 5 of 10 cases (e.g. case 10: 2
  points), the rod running over or through the ball's poles; its solid is exact there.
- **Gap:** the classify op records the first five points it sent, not the ones placed wrongly, so
  neither the data nor the viewer shows where the error is.
- **Fix:** the viewer can already draw them: the case page has a layer for a kernel's misplaced
  points (`marks`, from each failed check's `points`), and today shows "no points drawn: the report
  does not list where it misplaced them". So only the suite changes: where a point check (B9, B15,
  B22, B25, B32, B34, B36) misplaces points, record them, up to some number, with the kernel's
  answer and the truth, and carry them in the flat report's checks for the viewer to mark (red where
  wrong).
- **Also:** B30 and B31, the normal checks, belong here too. On `fillets/groove-mouth` kernel B and
  kernel C fail only B31 (`normal` gives null at 1 or 2 of the 6 places where the round meets a face
  smoothly), and the page shows a correct-looking solid. Mark each such place, with the normal
  expected and the kernel's answer ("null: treated as a crease").
- **Release:** a reporting change; no verdict moves.

## 5. A case's one-line reason names its last failing check, not its first

- **Seen on:** `booleans/degenerate/torus-cut-parallel-to-its-axis`, kernel C, cases 1 and 9 (the
  plane 1e-6 past the one touching the ring's hole). Kernel C's five results are all open shells (B1
  fails on each: edges used twice one way and once the other), and case 9's intersection is off by
  25.6 mm³. The page's reason reads "B23: mesh open", the last of the failed checks.
- **Cause:** `judge` in `suite/src/run.rs` takes `max_by_key` over the failed checks' ranks, and
  Rust's `max_by_key` returns the last of equal maxima.
- **Fix:** take the first failed check of the worst rank, and rank validity (B1) first, since every
  other check of an invalid solid follows from it.
- **Release:** a reporting change; no verdict moves.

## 6. `booleans/tolerance/box-a-hair-past-a-cylinder-top` cannot see whether the hair-wide face is kept

- **Test:** a cylinder of radius 4, height 6; a box x 0 to 3, y 3 to 4 + s, whose side x = 0 passes
  through the circle's top point, so the box reaches past the cylinder by s (9e-6, 2e-7 or 5e-8).
  The union must keep the box's face past the circle, a strip s wide and 6 tall; at 5e-8 (half a
  tolerance) either answer is right.
- **Gap:** dropping the strip changes the union's area by at most 6s (5.4e-5 mm²) and its volume by
  far less, both well under the ~1e-3 bounds; the union is one piece either way; no sample point
  lands in a strip 9e-6 wide. A kernel that snaps the face onto the cylinder passes even at 90
  tolerances. The test's own description says the union is right only if the strip is kept.
- **Fix:** for s of 2 tolerances or more, B41 boundary points on the strip (the box's x = 0 face
  between y = 4 and 4 + s), with points a tolerance to either side, so a dropped strip fails.
- **Release:** 3.0.1, Tests fixed, with items 1 and 2.

## 7. `booleans/tolerance/key-in-its-own-pocket` cannot fail on its sliver

- **Test:** two variants under one name. A 4 × 4 × 3 key moved s = 0, 1, 1.6 or 5 tolerances
  sideways in the pocket it was cut from (in a 12 × 12 × 6 block, turned 30°), sharing 12·s; or two
  10 × 12 × 1 slabs on the same side planes overlapping by o = 1.2, 2 or 3 tolerances, sharing 12·o.
  The second has no key or pocket, and the name does not say so.
- **Gap:** every sliver is 1.2e-6 to 6e-6 mm³ against a volume bound of ~6e-4, and every s and o is
  inside the 10ε band where either answer is allowed. Kernel A returns exactly 0 in every case and
  passes, as does every kernel that answers. The test judges only that nothing crashes or comes out
  invalid.
- **Fix:** drop the slab variant: `booleans/touching/boxes-face-to-face` and
  `booleans/tolerance/box-faces-a-hair-apart` (offsets from well inside to well outside the
  tolerance, judged properly) already cover faces a hair from coincident. Keep the key, and add
  moves past the band (e.g. 20ε and 100ε), where the sliver must be kept: judge its volume against
  its own size and put boundary points on it, as items 1 and 6. The family's version rises, so the
  key cases get new ids; the changelog says so.
- **Release:** 3.0.1, Tests fixed.

## 8. The section button is off on the new tests with hidden insides

- **Seen on:** `booleans/touching/void-touching-the-skin`. From outside, the difference looks like a
  plain cube; its cavity is visible only in a cut.
- **Gap:** the site turns the section button on per test from a fixed list (`SECTIONS` in
  `site/src/pages/reports/[report]/compare/[...path]/section.ts`), and no 3.0.0 test was added.
  Missing: `booleans/touching/void-touching-the-skin`,
  `booleans/touching/ball-in-a-ring-tube-along-a-meridian`, `modify/shell-at-its-limit` and
  `modify/shell-open-at-two-faces`.
- **Second gap:** the section is a world-axis plane through the middle of the result's box. The
  boolean cases are turned at random, so the cut always meets the centred ball and cylinder
  cavities, but can miss the rod's cavity (case 3) and the ball in the ring tube.
- **Fix:** add the four tests to `SECTIONS`. Then have the suite record a section plane per case
  where a cavity is off-centre (a point and normal through it), carried in the flat report, which
  the site uses before the test's axis.
- **Also:** `fillets/pocket-floor-loop` (and other blends inside a pocket or hole): the round on the
  pocket's floor edges is hidden from the default view, so cases 1–4 look unfilleted. A section
  through the pocket, or a default camera looking into it, would show it.
- **Release:** the list is a site change and needs no suite release; the per-case plane goes with
  3.0.1.

## 9. Drop the run-off houses from `chamfers/eave-askew-over-a-rounded-rim`

- **Seen on:** case 5. Where the cut's line runs off the underside's flat onto the rim's round, the
  contract takes a refusal or a cut built as if the flat ran on, whose face sticks out past the
  round. A chamfer that runs off its face like this is rare in real parts, so these cases score a
  rule more than a shape, and the fillet twin already tests a contact running onto a round.
- **Fix:** keep only the two houses whose wall stands clear of the rim, where the cut stays on its
  faces and must be built, at a tilt and with leaning walls. The family's version rises, so its case
  ids change.
- **Check while doing it:** kernel C and kernel D both build cases 111697 and 955601 to the same
  figures (volume 684.054849139, area 614.454406792), against the suite's 684.042861573 and
  614.335415461, which kernel A, kernel E and kernel B match to about 1e-11. Find which house these
  are and what construction gives the other figure. If they are clear houses, it is most likely the
  ends (running on and cut by the next walls' planes), and nothing changes.
- **Release:** 3.0.1, Tests fixed.

## 10. A blend on the edge where the solid touches itself passes when nothing is blended

- **Seen on:** `chamfers/edge-where-the-solid-touches-itself`, cases 5–10, and its twin
  `fillets/edge-where-the-solid-touches-itself`. Two cubes share one upright edge, as one prism; the
  blend is asked for on that edge, where four faces meet. The contract lets a kernel refuse, or
  build a valid solid, and a build is judged only on validity.
- **Gap:** returning the solid unchanged is a valid solid. Kernel F does so (its case 5 STEP has
  only the cubes' planar faces and corners) and passes all six.
- **Fix:** require a refusal on the shared edge. Four faces meet there, no reading of "blend this
  edge" is what a designer means, and no kernel in the run builds one: Kernel B refuses, kernel C
  answers unsupported, and kernel F returns the solid unchanged as if it had succeeded. Change
  api.md's Types paragraph from "may refuse that blend, or build either piece's blend" to "refuses
  that blend", and add the row to the limits table. Cases 1–4, a blend elsewhere on the same solid,
  stay as they are.
- **Also seen on:** `fillets/edge-where-the-solid-touches-itself`, the fillet twin. kernel B and
  kernel D refuse the shared edge (cases 5 and 6), scored today as "refused at a limit"; under this
  fix it is a required refusal. kernel A refuses every case at its base, as in the chamfer test.
- **Release:** a contract change, so it needs a version the contract allows for one (see
  versioning.md); the test change goes with it.

## 11. A chamfer wider than its faces passes when nothing is cut

- **Seen on:** `chamfers/one-of-several-distances-running-off-its-faces`, case 2. One of the three
  edges at a box's corner is chamfered by 1.1–1.8 times the width of the faces beside it, so its
  cut's lines lie outside the box. The contract lets a kernel refuse a cut that runs off its faces,
  or cut as if the faces ran on, and a build is judged on validity only. All five kernels refuse.
- **Gap:** the box returned unchanged would pass, as in item 10. And "as if the faces ran on" here
  cuts whole faces away, which no one means by a chamfer.
- **Fix:** add "a chamfer distance wider than a face it cuts" to the limits table as refused, like a
  fillet too big for its faces, and require the refusal; a build of any kind fails. Apply the same
  to `chamfers/distance-running-off-its-faces` and `chamfers/two-distance-cut-running-off-a-face`
  where their distance passes a whole face; where the cut only runs partly off, keep "refuse or as
  if the faces ran on", checked against that shape.
- **Release:** a contract change, with item 10.

## 12. A refused blend shows the box and nothing of what was asked

- **Seen on:** `chamfers/one-of-several-distances-running-off-its-faces`, case 2. Every kernel
  refused, so the page opens on the first view with a shape, the starting box, which reads as if a
  chamfer had silently not been made.
- **Gap:** the case page never shows the request: which edges are named, and the distances or radii
  asked for. The flat report does not carry them.
- **Fix:** carry each feature's named points and sizes in the flat report, and draw them on the case
  page: the named edges picked out, and for a chamfer its two lines on the faces (here, one pair
  lying outside the box). Where the drawn kernel made no result, open on the result view with its
  "no result · refused" label and the starting solid as a ghost.
- **Same on every refusal test:** `chamfers/rejects-distance-below-zero`,
  `fillets/rejects-radius-below-zero`, `chamfers/distance-of-zero`, `fillets/radius-of-zero`,
  `fillets/rejects-radius-too-big-for-its-faces` and the other `rejects-` tests all open on the
  untouched input. Where a size cannot be drawn (zero or below), show the named edge picked out and
  the request as a label on it, e.g. "chamfer, distance −1.3".
- **Also:** the page draws the best-ranked kernel that has a drawing, even when that kernel refused
  the case's construction. On `constructions/curved-profile-touching-itself` kernel A refuses the
  six touching cases (allowed), so the page opens on an empty A and booleans of nothing. Prefer a
  kernel that built the case for the drawing, and say on the page that the ranked kernel refused.
- **Worse on required refusals:** on `constructions/rejects-self-crossing-curved-profile` case 3,
  asked for kernel A, which refused as required, the page falls back to the best kernel with a
  drawing, kernel B, and shows kernel B's wrongly built solid as the case's picture. Never put
  another kernel's result under the asked kernel's name. For a refusal, draw the input that was
  refused (here the self-crossing profile, with its crossing marked), labelled with who refused;
  show a kernel that built something only when asked for, labelled as that kernel's wrong answer.
- **A refusal late in a case drops the whole drawing:** on `constructions/sweep-heavily-twisted`
  cases 1 and 4, Kernel A built A, B and every boolean, and refused only the closing `section`
  query. The case is graded refused and no drawing is published at all, so the page shows another
  kernel's solid under kernel A's name. Publish what a kernel made, whatever step it stopped at, and
  name the step it refused on the page.
- **Also seen on:** `fillets/crowned-bar-on-a-hub`, cases 9–11 and 13–16: kernel B makes the walls'
  and the end's rounds, then refuses the side rounds (rightly), and the page shows no fillet at all.
- **Also seen on:** `fillets/elliptic-and-spline-rims` cases 29–31, chamfers past the rim's
  curvature that must be refused: the passing kernels show the plain prism, with no cut drawn.
- **What the viewport shows for a refusal** (the user's ask, in one place):
  - a banner over the viewport: "Must refuse · refused, as required" (or "Refused at the limit ·
    either answer passes", or "Must build · refused" for a failure), from the case's kind and
    at-limit flag (item 16);
  - the starting solid drawn as a ghost, never as if it were the result, with the request drawn on
    it in a warning colour (the named edges, and the chamfer's lines or the ball's contacts at its
    size);
  - no result views (union, cut, after) offered where nothing was made;
  - on the test page, the case list and the description say which cases must be refused.
- **Release:** a reporting and site change; no verdict moves.

## 13. Passes by refusal count as 1 µs in a kernel's speed, and look like built passes

- **Seen on:** `constructions/curved-profile-touching-itself`, kernel A case 2. Kernel A refuses the
  touching profile, which the contract allows at that limit (B18), so the case passes. No operation
  ran: its `ops` list is empty and its `time_ms` is 0. The page still draws B and empty boolean
  views, as if booleans with an empty A had been run.
- **Gap 1, speed:** `kernel_times` in `suite/src/report.rs` takes every case passed at 1e-7 that has
  a time, including these, held to the 1 µs floor. 100–202 such cases per kernel pull each speed
  down by about a third: Kernel B 5.06 ms (7.06 over cases that built something), kernel C 11.0
  (15.6), kernel E 45.8 (61.8), kernel F 469 (826), kernel A 5.95 (8.72).
- **Gap 2, reading:** a pass by refusing at a limit looks the same as a pass by building, in the
  grades and on the case page.
- **Gap 3, grade:** the case's `result` is "1e-7", the strictest precision tier, though nothing was
  measured. A tier says how closely a built result matched; a refusal has no precision.
- **Same for required refusals:** a `rejects-` case refused as required is also graded "1e-7".
- **Fix:** give a pass by refusal its own result, e.g. "refused-at-limit" or "refused, as required",
  which counts as passed in the pass rate (the contract does not mark it down) but is never shown as
  a precision tier. Take a kernel's speed only over passed cases in which an operation ran, and
  record the time of the refused call where there is one. Mark a pass by refusal ("refused at the
  limit") in the report, the grades and the case page, and draw no result views for it (see item
  12).
- **Release:** 3.0.1. Speeds move; no verdict does. The changelog says the 3.0.0 speeds were low.

## 14. A profile that touches itself is scored as a limit, though the contract says it is valid

- **Seen on:** `constructions/curved-profile-touching-itself`, the six cases where the hole touches
  the square's side. Kernel A refuses them and passes.
- **Why it passes:** the suite treats the touching hole as an input at a limit, the boundary between
  a hole inside the outline (built) and one crossing it (refused). api.md's "Inputs at a limit" lets
  a kernel build or refuse anything within 10·ε of a limit, and touching is on it.
- **The conflict:** api.md's profile definition names this very case as valid ("Loops may touch at
  isolated points without crossing, as a hole that touches the outline does; the solid made from
  such a profile touches itself there"), and Types says every function takes a solid that touches
  itself and must build its result. The shape is well defined, with an exact closed form.
- **Fix:** say in api.md that loops touching at isolated points are not at a limit and must be
  built; the limit and its margin apply to loops that cross or overlap. The test then requires a
  build in the touching cases, and a refusal fails. Kernel A then fails these six (a bug in that
  kernel). `chamfers/edge-where-the-solid-touches-itself`, whose base is the same kind of outline,
  already scores a refused base as a refusal, so the two tests would agree.
- **Same reasoning:** `constructions/horn-torus-by-revolve` (a circle touching the axis at one
  point, turned about it) is also scored as a limit where a refusal passes. Its solid touches itself
  at a point, which Types allows, and the limits table refuses only a profile that crosses the axis.
  Decide both together; every kernel builds the horn torus today, so requiring the build moves no
  verdict there.
- **Release:** a contract change, with items 10 and 11.

## 15. A smooth loft through sections with holes is expected to have no tunnel

- **Seen on:** `constructions/loft-through-sections-with-holes`. A loft that builds the right holed
  prism still fails Q3.
- **Bug:** `run_loft` in `suite/src/run.rs` checks the loft's Betti numbers against a fixed
  `[1, 0, 0]`. A loft whose sections each carry n holes has n tunnels.
- **Fix:** expect `[1, n, 0]`, n the holes in each section (the contract requires every section to
  have as many). Add a unit test that a loft through holed sections expects its tunnels.
- **Release:** 3.0.1, Tests fixed. No kernel passed this test in 3.0.0, so no result moves down.

## 16. `constructions/rejects-sweep-tighter-than-its-profile` holds cases that must be built

- **Seen on:** cases 1–6 sweep a disc of radius 2.5 or 4.995 round a bend of radius 5, which must be
  built; only cases 7–10 (radius 5.005) must be refused. The name says every case is a refusal.
- **Pattern elsewhere:** tests that hold both sides of a limit are named for the limit, e.g.
  `constructions/slab-height-at-its-limit`, `modify/shell-at-its-limit`,
  `modify/draft-at-its-limit`; a `rejects-` test holds only refusals. This is the one `rejects-`
  test that breaks that.
- **Fix:** rename it `constructions/sweep-round-a-bend-at-its-limit`. Case ids and verdicts do not
  change; the changelog notes the rename.
- **And on every mixed test:** label each case on the case page and in its list with what it
  expects: "must build", "must refuse", or "build or refuse (at a limit)". The flat report already
  carries the case's `kind` (exact, sound, rejection); it needs the at-limit flag too. Then a test
  holding both sides of a limit reads plainly whatever its name.
- **Release:** 3.0.1.

## 17. A solid that fails validity shows nothing of where it is broken

- **Seen on:** `booleans/degenerate/torus-cut-parallel-to-its-axis`, case 9. The result is an open
  shell, but its open edges total 0.24 mm in a 0.06 mm patch, so the drawing looks whole.
- **Fix:** when B1 or B23 fails, draw the mesh's open edges (used once) and overused edges (used
  more than twice) in red, and offer to zoom to them. The mesh the page already loads holds them; no
  report change is needed for the mesh's own edges.
- **Also:** mark folded edges (neighbouring triangles turned more than 100° apart) the same way.
  Seen on `fillets/crossing-an-earlier-round` case 1, where kernel D's drawing folds 66 edges where
  its round meets the end face, and its checker finds nothing.
- **Release:** a site change; no verdict moves.

## 18. The smooth lofts skip the checks that need no exact answer

- **Seen on:** the four `loft_through` tests (`constructions/loft-through-*`,
  `constructions/smooth-loft-*`). They check only Q1–Q3, Q7, Q11 and B0, with no second solid.
- **Gap:** a loft that measures right but breaks when cut, or comes back wrong from STEP, passes.
- **Fix:** cross each built loft with a box and run the checks that compare the kernel's results
  only with each other: the volume balances (B3, B4), the moved intersection (B12), the STEP round
  trip (B17) and the repeated intersection (B20).
- **Release:** 3.0.1.

## 19. Sweep every test for results or features too small for its bounds

- **Seen on:** items 1, 2, 6 and 7. The volume and area bounds scale with the inputs, so a result or
  feature far smaller than them can be dropped without failing.
- **Fix:** list every case whose expected result, or a feature the test is about, is smaller than
  its bounds or reached by no sample point, and give each the checks items 1 and 2 describe: bounds
  from the result's own size, the right number of pieces, and a sample or boundary point on the
  feature.
- **Release:** 3.0.1, with items 1, 2, 6 and 7.

## 20. Small tests draw their kinds at random, so a kind can be missing

- **Seen on:** `constructions/spline-prism-of-degree-one-and-two`, 9 cases over three kinds (degree
  1 on even knots, degree 1 on uneven knots, degree 2), each drawn with chance ⅓. This run drew 5, 1
  and 3, so uneven knots got one case, and another run could get none.
- **Fix:** where a test's cases choose among a few kinds, take the kinds in turn (case k gets kind k
  mod n) and draw only the sizes and placement at random, so every kind is covered in proportion.
  Check the other small tests with `pick` over kinds (e.g. the void, spheroid and loft tests).
  `constructions/sweep-heavily-twisted` is another: of 4, 16, 64 and 128 turns, its 8 cases drew
  no 64.
- **Release:** 3.0.1, Tests fixed. Case ids change for the families touched.

## 21. A sound check a kernel cannot be asked is skipped without a word

- **Seen on:** `fillets/crossing-an-earlier-round`, case 1: kernel D's corner looks wrong but grades
  1e-7.
- **Gap:** inside the ball about the turn a sound case is judged only by its bounds (Q5 volume
  between least and most, Q10 points between the pivot and the outer limit). The no-crease scan
  (Q11) is what catches a wrong corner there, and it runs only for a kernel that offers `raycast`
  and `normal`. kernel D offers neither, so Q11 never ran and nothing says so; kernels B and C were
  scanned.
- **Fix:** a sound case whose scans cannot run is graded no better than "unchecked" for that clause
  (counted as not passed, or at least shown on the case page as "Q11 not run: kernel has no
  raycast"). Also add the zone's surface to the B15-style point checks near the blend, so the corner
  is checked by `classify` too.
- **Release:** 3.0.1, Tests fixed.

## 22. "A hair under" a limit is outside the limit's margin, yet scored as at the limit

- **Seen on:** `fillets/down-the-crease-of-two-earlier-rounds`, case 1: kernel C and kernel E refuse
  the second round (one with "no convergence") and pass by refusal at a limit.
- **Gap:** the second radius is r·(1 − 1e-6) with r = 2, so 2e-6 mm under the limit. api.md's margin
  is 10·ε = 1e-6 mm, measured as how far the result would move if the input were put onto the limit,
  here about the radius change. So the case is outside the margin and must be built; only r′ = r
  exactly (case 5) is at the limit. The matching "a hair over" case, r·(1 + 1e-6), is already scored
  as a required refusal, so the two sides are treated differently.
- **Also:** the same relative hair is used in `crowned_bar.rs` (0.8·(1 − 1e-6)), `pivot.rs`,
  `rolling.rs` (three places), `rims.rs`, `conics.rs` and `cuts.rs`. Each needs checking against the
  10·ε margin in the geometry, not as a ratio.
- **Fix:** set `at_limit` only where the input is within 10·ε of the limit measured as api.md says;
  for a hair outside it, either require the build (and its exact figures) or move the hair inside
  the margin (e.g. 2e-7 mm) if the point of the case is the limit itself.
- **Release:** 3.0.1, Tests fixed.

## 23. Fillet tests that are partly chamfers, and a chamfer test that is partly fillets

- **Seen on:** `fillets/edge-of-a-slab-top`: cases 1, 2, 3 and 7 are chamfers, 4, 5, 6 and 8
  fillets, each drawn by a coin flip.
- **Gap:** 17 tests under `fillets/` draw a chamfer in some cases, in a few most of them
  (`curved-slab-top-with-boss-and-hole` 10 of 12, `analytic-pairs-off-axis` 14 of 19), and
  `chamfers/edge-ending-at-an-inner-corner` draws fillets in half. So a kernel's fillet score
  carries its chamfers, and the reverse; and a test page's name does not say what a case does. The
  others: `across-a-repeated-knot`, `elliptic-and-spline-rims`, `ends-on-a-spline-face`,
  `hole-rims-after-a-cut`, `knife-edge-at-zero-degrees`, `loft-and-sweep-caps`, `posts-on-a-ball`,
  `removes-a-hole-in-its-wedge`, `rim-blend-takes-the-whole-end`, `spline-against-spline`,
  `spline-walls-at-a-sharp-corner`, `surface-pair-matrix`,
  `turned-rim-on-a-sphere-spheroid-or-torus`, `turned-spline-rim`.
- **Fix:** split each into a fillet test and a chamfer test of the same name, each in its own
  section, from the same generator with the act fixed rather than drawn; each keeps its own case
  count. Case ids change for the split families; the changelog says so. Goes with item 20.
- **Release:** 3.0.1, Tests fixed.

## 24. The case page should show what each check looks at, and where it failed

- **Seen on:** many cases in this review (groove mouth, crossing round, sphere poles, lemon and
  apple, ball and rod): a failure the drawing cannot show, so the page looks like a pass.
- **Gap:** the page lists checks as text and draws only the result. Nothing in the viewport says
  what a check measured.
- **Fix:** give every check a picture, recorded by the suite in the flat report and drawn on
  selecting the check (failed ones shown by default):
  - points (B9, B15, B22, B25, B32, B34, B36, Q9, Q10): the sample points, wrong ones in red (item
    4);
  - normals and joints (B30, B31, Q6): the places, with the expected normal and the kernel's answer;
  - scans (Q11 to Q13): the scan lines across the blend, the crease found;
  - measures (B2, B14, B0): the expected and the kernel's figure beside the solid, and where it
    makes sense the expected solid as a ghost to compare;
  - derived results (B6, B12, B17, B20, B44): the moved, read-back or rebuilt solid (item 3);
  - validity (B1, B23, Q2): the open, overused or folded edges (item 17), and the checker's words;
  - refusals (B18): the request drawn on the ghosted input (item 12);
  - a check that did not run: said so, with why (item 21). Items 3, 4, 12, 17 and 21 are parts of
    this; it is the one place they come together.
- **Also, queries:** a `distance` case (e.g. `queries/distance-across-a-clearance-and-skew-rods`)
  should draw the suite's own closest pair and the segment between them (it knows them from its
  closed form), labelled with the exact length and each kernel's answer. `distance` returns only a
  length, so the kernel's own points cannot be drawn without a protocol change; the same holds for
  the other scalar queries (volume, area, section area), whose page should show the region measured.
- **Also, `section`:** it returns the curves' points, so the page can draw the kernel's own curves
  in the plane against the expected outline (B35). On `queries/section-in-a-face`, kernel A returns
  nothing for a plane lying in a box's face (expected the 10 × 20 rectangle) and only part of the
  step's outline at its ledge (60 against the 20 × 20 square's 80); drawn, both are plain at once.
- **Release:** a reporting and site change; no verdict moves.

## 25. `fillets/rides-a-hole-rim` holds its mirror, a solid rod, under the hole's name

- **Seen on:** cases 2 and 3: a 12 × 12 × 9 block with a solid rod of the hole's size through its
  face at x = 12, sticking out 5, and the block's bottom edge there rounded. It is the hole case
  turned inside out (the round takes the same section the hole case fills), so its figures check the
  hole case's, but the page shows a solid cylinder under a name about a hole.
- **Fix:** split the mirror into its own test, e.g. `fillets/rides-a-rod-root`, and say in each
  description which it is. If kept together, the case labels (item 16) say "hole" or "rod".
- **Also:** the bowed-wall family is the same: the room with the rod (cases 17–20, 22–24, 26) and
  the tub with the bore (15, 16, 21, 25), drawn by coin flip, 8 to 4 in this run (item 20). kernel A
  passes every rod case and answers unsupported on every bore, which the shared name hides.
- **Release:** 3.0.1, with items 16 and 23.

## 26. `fillets/runs-on-past-a-narrow-chamfer` reads as if the round goes round the chamfer

- **Seen on:** case 6: the floor rounds stop at the pocket's corner chamfers.
- **Gap:** the test is right (each round runs on past its edge's end and is cut by the chamfer's
  plane continued; a chamfer narrower than the round leaves fill against the end wall too), but
  "runs on past" reads as the round carrying on round the chamfer.
- **Fix:** rename, e.g. `fillets/ends-against-a-narrow-corner-chamfer`, and say in the description
  that the round is cut by the chamfer's plane. Case ids and verdicts do not change.
- **Release:** 3.0.1, with item 16.

## 27. A second round wider than the first: a refusal in one test, sound in another

- **Seen on:** `fillets/two-calls-at-a-sharp-corner` cases 9–12 (second top edge rounded r2 > r1
  after the first): every kernel builds, every kernel fails as "accepted an act the input does not
  allow".
- **Gap:** the second chain runs on round the first round's end, where the ball touches a flat face
  and the first round along an arc of radius r1 < r2. `fillets/crossing-an-earlier-round` has the
  same geometry turned 90° (upright edge rounded ρ, then a top edge r > ρ) and judges it as a chain
  turning more tightly than the ball: sound, the runs exact, the corner open within limits. The two
  disagree; api.md's rule for a chain that turns more tightly than the ball covers both.
- **Fix:** make cases 9–12 sound like the crossing test (exact runs, the corner between the pivoting
  ball's limits); keep a refusal allowed only for the hair (r2 = r1·(1 + 10⁻⁶), at the limit,
  checked against item 22's margin). Check api.md's refusal table row "A radius too large for the
  faces its ball must fit on" does not read as covering this. This reverses the advice given on
  kernel A's matching issue.
- **Decided:** sound. Outside the ball's reach of the turn the result is exact (Q4: both runs, the
  top edge and on down the upright edge at r2, and what is left of the first round); within it,
  between the pivoting ball's limits, as no rolling ball defines the corner there.
- **Release:** 3.0.1, contract wording with items 10, 11 and 14 if api.md needs it.

## 28. `queries/interference-inside-the-box-but-clear` never calls `interference`

- **Seen on:** case 3, a pin of radius 2 in a hole of radius 2, which looks like a boolean case.
- **Gap:** it is a boolean case: the operands' booleans, `distance` and `classify`, judged on
  `a ∩ b`'s volume and the distance. `interference` itself is called only by the assembly tests.
  Also the oversize pin's shared volume, π((2 + 10⁻⁶)² − 4)·8 ≈ 1.0e-4 mm³, is under the volume
  bound of 9.2e-4, so an empty intersection passes too (item 19).
- **Fix:** call `interference(a, b)` in this test as well and judge its `volume` and `gap` against
  the same figures; size the oversize so the shared volume is above the bound, or judge it by the
  gap being 0 and the volume above 0. The page draws the gap's closest pair and the shared region
  (item 24).
- **Release:** 3.0.1, Tests fixed.

## 29. `queries/section-in-a-face` also holds a cylinder cut through its axis

- **Seen on:** cases 5, 6 and 8: a cylinder of radius 5 and height 10 cut through its axis, the
  rectangle 2r × h (40 round). The plane lies in no face there; it crosses the side along two lines,
  one of them often the seam. The box (bottom or top face, 60) and step (ledge, the 20 × 20
  outline, 80) cases are the ones the name describes.
- **Fix:** move the cylinder to its own test, e.g. `queries/section-through-a-cylinders-axis`, or
  say in the description that the test has both; label each case (item 16).
- **Release:** 3.0.1, with items 16 and 23.

## 30. `step/blend-a-read-solid` draws only the solid read, not the blend

- **Seen on:** case 3, a slab read from a fixture file and then chamfered: the chamfer is built and
  checked exactly (B14, B15), but the case's drawing holds one solid, the one read.
- **Gap:** the fixture runner publishes the read solid only. Also case 1 (`fixture-slab-read`) is a
  plain read with no blend, under a test named for the blend.
- **Fix:** publish the blended result as the case's result, with the read solid as the "before"
  view, as the feature cases do; move the plain read to the read tests (or label it, item 16).
- **Release:** a reporting change for the drawing; the move with 3.0.1.
