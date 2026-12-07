# Changelog

Every release of the suite, newest first. [doc/versioning.md](doc/versioning.md) says what each
number promises and what an entry records.

## Next major (unreleased)

The contract text below is settled in [api.md](doc/api.md). The scoring changes and the new tests
that go with it land before the release, which is a major one because of them.

### Protocol

No field changes on the wire, and adapters written to 1.1.0 run unchanged. Every function is now
specified; only patches stay open within limits (the setback patch, the corner of unequal radii or
distances, the variable fillet's surface, a corner of four or more mixed named edges, the corner of
a chain tighter than the ball, and the side of a loft).

- [`fillet`](doc/api.md#fillet) states its corners as a rule in place of "other corners are not yet
  specified":
  - a round ending at one named edge runs on and is cut by the face at its end;
  - two rounds of one convexity, where the third edge is sharp and of the other convexity, roll
    round that edge as part of a horn torus;
  - two rounds of one convexity, where the third edge is sharp and of the same convexity, are
    trimmed against each other, and the sharp edge carries on between them;
  - every edge named and all convex gives what the balls inside leave, and all concave the mirror;
  - mixed corners make the odd edge's round first, and the other two roll over it.

  Each rule holds with the solid and the space round it exchanged. A fillet leaves no crease except
  where an unnamed sharp edge carries on. The ball rides the edge where a face it touches ends (a
  rim, such as a hole through a wall), where it can touch that edge from its own side (a convex edge
  from outside the solid, a concave one from inside), and a chain turning from convex to concave
  narrows to nothing and carries on; where the convexity changes at a vertex, the chain stops there.
  The end rule decides only where a round ends: along its run the ball rides any rim it can touch.
  Where a chain turns tighter than the ball, the fillet follows the trimmed path of centres, and the
  corner where that path turns sharply is open within limits: within a ball about the turn of radius
  `radius·(1 + 1/sin(α/2))`, α the angle between the path's two branches, the result lies between
  `s` and what `s` becomes when the ball pivots there, with no crease. Smooth edges and earlier
  rounds are faces like any other to the ball. A fillet changes nothing farther than the ball's
  contacts, in place of twice the radius, which was false at knife edges.

- [`chamfer`](doc/api.md#chamfer), [`chamfer_two`](doc/api.md#chamfer_two) and
  [`fillet_conic`](doc/api.md#fillet_conic) measure their distances straight from the edge, in the
  plane square to it, not along a curved face. Where three or more chamfers meet in one call, the
  planes run to their point or are cut flat across the corner. A conic's legs are the faces'
  tangents at its contacts, and a conic standing proud of a convex face is built. Off planes and
  turned circles, a chamfer's cut is ruled, each line in a plane square to the edge; it runs on past
  the edge's end and is cut there, and a cut whose contact would lie past the edge's centre of
  curvature, where the cut would fold back, is refused.
- [`loft_through`](doc/api.md#loft_through) takes sections with holes. Each hole joins the hole of
  the next section that overlaps it. Holes that do not pair one to one are refused.
- [`thicken`](doc/api.md#thicken) joins named faces that share an edge, and its limit applies toward
  the face's centre of curvature.
- [`shell`](doc/api.md#shell) runs a wall that reaches its opening through a round straight on to
  the opening, and refuses a shell exactly as thick as the part.
- [`offset_faces`](doc/api.md#offset_faces) drops a round that the move takes past its radius.
- [`section`](doc/api.md#section) and [`section_area`](doc/api.md#section_area), where the plane
  lies in a face, give all of the plane the solid holds, that face included.
- [`normal`](doc/api.md#normal) is null at a cone's apex and where a horn torus closes, and is
  defined at a ball's pole.
- [`raycast`](doc/api.md#raycast) may list a ray that only touches a face, or not.
- [`transform`](doc/api.md#transform) takes a matrix within `‖MᵀM − c²I‖ ≤ 1e-8·c²` of a similarity.
- A profile's loops may touch at isolated points, and every function builds a solid that touches
  itself, except a blend on the edge where it touches, which is refused.
- [Refusals](doc/api.md#refusals) lists twelve new inputs, untested so far: loft sections whose
  holes do not pair or that cross, a blend on an edge where the solid touches itself, a matrix too
  far from a similarity, faces moved through the part, a sweep that meets itself, a tolerance of
  zero or less, a draft of π/2 or more, a slab height of zero or less, a variable fillet on a closed
  chain, a STEP instance naming a missing part, and faces that leave a gap when sewn.
- Planned for a later protocol release, as optional fields whose defaults are the behaviour above,
  so that adapters written to 1.1.0 keep working:
  - `fillet`'s `corner`: `roll`, the ball pivoting on the unnamed sharp edge between two rounds, or
    `miter`, the two rounds running on past it and trimmed against each other;
  - `fillet`'s `rim`: `ride`, the ball touching the edge where a face it touches ends, or `extend`,
    the face taken as running on past its edge and what lies beyond then cutting the round;
  - `fillet`'s `swallowed`: `drop`, a feature lying wholly in the material the round removes going
    with it, or `keep`, the feature cut again through the round;
  - `fillet_variable`'s `law`: `linear` in length along the edge, or `eased`,
    `r₀ + (r₁ − r₀)(3t² − 2t³)` with `t` the fraction of the edge's length.

  The suite will then run the tests each field touches under every value a kernel names.

### Scoring (to land before release)

- [brep-conformance#150](https://github.com/springcraft-ai/brep-conformance/issues/150): B9, B15,
  B22, B25, B32, B34 and B36 excuse any answer at a sample point within `10·ε` of the exact
  boundary, as `classify` allows. No kernel loses a case.
- `fillets/concave-meets-convex-corner` is judged exactly by the corner rule, in place of bounds.

## 2.0.2 (unreleased)

Verdicts and scores on 2.0.1 stand, except on the three tests below, where a case can only move from
failed to passed. Case times do not compare with 2.0.1's.

### Tests fixed

- `queries/hidden-lines-of-a-cylinder`, `queries/hidden-lines-of-a-drilled-box` and
  `queries/hidden-lines-of-a-sphere`: B38 could measure a drawing's vertex just short of a whole
  circle's seam by its distance round the circle to the seam, about `r·2π·(1 − t)`, instead of 0. An
  exact drawing with a vertex there failed. The search for the nearest point now runs across the
  seam. Results move from failed to passed only.

### Timing

- The runner sends each request to the adapter in one write. It wrote the request into the adapter's
  unbuffered input pipe as it formatted it, a system call for each number, comma and bracket, inside
  the call's timed span. A call carrying thousands of points spent most of its time there: B9's
  classification of 4096 points took about 50 ms where the kernel's answer took under 1 ms. Every
  case is timed lower, most of all those that send many points, so case times do not compare with
  2.0.1's. No verdict changes.

## 2.0.1 (2026-11-22)

Verdicts and scores on 2.0.0 stand. Case times do not compare with 2.0.0's.

### Timing

- A case's `time_ms` leaves out the B17 round trip through STEP, which only kernels that read and
  write STEP run, so every kernel is timed on the same work; its time is the case's new `step_ms`,
  null where none ran. The site shows the median of `step_ms` beside the median case time. No
  verdict changes.

### Reporting

- With `--bench DIR --run ID`, the flat report records the Benchmark workflow's run (`run.id`),
  whether the pass ran every test (`run.complete`), the suite's and the adapter's commits, and the
  machine (`environment.machine`). Without the options these fields are null or absent. No verdict
  changes.

## 2.0.0 (2026-11-22)

Results on 1.0.0 do not compare with results on 2.0.0: every case has a new id, and two checks score
a refused blend differently.

### Protocol

- Protocol 1.1.0. [`display`](doc/api.md#display) gains four fields: `edge_faces`, the faces each
  edge bounds; `edge_turns`, the least and greatest signed angle between those faces' normals along
  it; `edge_split`, which flags an edge between two faces on one surface; and `seams`, a list of
  their own. Split edges, left out before, now come in `edges`, flagged. Adapters written to 1.0.0
  run on this release, and a client reads the fields they omit as not known.
- The Rust crate's `Display` holds its edges as `DisplayEdge` and has `seams`. The C++ binding's
  `Display` changes the same way, which makes that binding 2.0.0.
- [`display`](doc/api.md#display) now says what a vertex's normal is where the surface has no one
  normal, as at a cone's apex: each triangle that meets there has its own vertex there, with a
  normal that the surface has along that triangle. It also says that `edges` holds every edge
  between two faces, including an edge where two faces meet smoothly, and it leaves to the viewer
  which of them count as creases.
- [`shell`](doc/api.md#shell) is defined by faces moved inward instead of by distance to the
  boundary. A wall ends flush with each opening, and the cavity is sharp inside each concave edge.

### Scoring

- Contract 2.0.0. B42 adds a cone to the solids it displays. A vertex at the cone's apex must have,
  in each triangle that uses it, one of the normals that the cone has across that triangle, to
  within 1e-3.
- B42 has a fourth check, of what each edge says: the faces it names, the turn between them against
  its closed form to within 1e-3, and the flag on an edge a split made. Each of these is judged only
  where the display gives it, and seams are not scored. A display that gives none of them, as from
  an adapter written to protocol 1.0.0, passes this check as not reported. B42 also displays a box
  with its upright edges rounded, where faces meet smoothly, and a box with one side in two faces.
- B31 and B39 no longer run when the kernel refused the blend. Before, a kernel that offers `normal`
  or curvatures at probes got a failed case for a refused blend. Now the case is a refusal, as every
  other check of a blend case already scored it.
- Case ids changed for every case of the default seed. A case id now hashes its key rounded to nine
  significant digits, with any magnitude below a picometre as zero, and the generator uses the same
  maths on every platform. So the same seed draws the same cases and ids on every platform. The
  cases themselves are the same as before to within their last bits, and no verdict changes.

### Reporting

- The results file records when the run started (`started_unix`), how long it took (`wall_ms`) and
  the time limit of one call (`time_limit_ms`). Each case records its steps (`ops`) and whether a
  newly started kernel answered it (`cold`), so that its time includes that kernel's first calls.
  The flat report carries the same fields. No verdict changes.

### Tests added

- 3617 cases in 250 tests for the default seed: 130 cases in 12 tests more than 1.0.0.
- `queries/display-of-a-cone`, `queries/display-of-a-filleted-box` and
  `queries/display-of-a-split-box`: the cone, the rounded box and the box with a split side in B42.
- Edits against curved faces: `modify/delete-faces-of-turned-parts`,
  `modify/delete-faces-taking-material-away`, `modify/offset-boss-with-a-root-round`,
  `modify/offset-cone-to-its-apex`, `modify/offset-torus`, `modify/shell-ball-or-cone`,
  `modify/shell-frustum`, `modify/shell-l-prism-open-at-its-step` and `modify/shell-rounded-puck`.
- `step/read-nist`: one case for each of NIST's STEP files, with `--nist DIR`. These cases are not
  in the default seed, and the Benchmark workflow runs them by default.

### Tests fixed

- Every test with a blend whose kernel refused the blend, in B31 and B39, as **Scoring** says.
  Results move from failed to refused.

## 1.0.0 (2026-11-18)

The first public release, and the version every later entry is measured against.

### Protocol

- Protocol 1.0.0, as [doc/api.md](doc/api.md) defines it.

### Scoring

- Contract 1.0.0, as [doc/contract.md](doc/contract.md) defines it. A case passes when every check
  holds at the suite's tolerance of 1e-7 mm, and every case counts once in one total, whether it is
  exact, sound or a rejection.

### Tests added

- 3487 cases in 238 tests for the default seed, under `booleans/`, `constructions/`, `fillets/`,
  `chamfers/`, `modify/`, `queries/`, `step/` and `parts/`.
