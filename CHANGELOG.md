# Changelog

Every release of the suite, newest first. [doc/versioning.md](doc/versioning.md) says what each
number promises and what an entry records.

## 3.0.0 (2026-12-09)

Results on 2.0.2 do not compare with results on 3.0.0: the scoring changes, 121 tests are added, and
a kernel's time is a different statistic. Every case that 2.0.2 ran keeps its id.

### Scoring

- Contract 3.0.0. [api.md](doc/api.md) settles what several functions must give where it was open or
  loose, and the tests judge those results:
  - `fillet`'s corners are a rule: a round ending at one named edge runs on and is cut by the face
    at its end; rounds of one convexity roll round a sharp edge of the other and are trimmed against
    one of the same convexity.
  - The ball rides the edge where a face it touches ends, where it can reach that edge from its own
    side; otherwise the round runs straight on and is cut. The fit rule allows this, and says when a
    ball does not fit beside a narrow face.
  - A blend's chain runs on through a vertex where the next edge leaves within `chain_angle` (5°) of
    the direction the last edge arrived, with the same convexity.
  - `fillet_g2` off planes, chamfers off planes and turned circles, `loft_through` with holes,
    `thicken`, `shell`, `offset_faces`, `section`, `normal`, `raycast`, `transform` and solids that
    touch themselves are stated where they were open.
  - Each convention on which kernels differ is named as a setting where its default is stated. Every
    kernel is scored at the defaults.
- A refusal is required only where a function's construction breaks. A limit is a band: an input
  within `10·ε` of it may be built or refused, and a build there is judged against the shape as sent
  or at the limit, whichever it meets at the tighter tier.
- New clauses B43 (a round base gives the same result wherever its seam lies), B44 (the same act on
  a solid made afresh gives the same result, to the bit) and B45 (edges apart, blended one at a time
  or in another order, give the one call's solid).
- Normals (B30, B31, Q6) and principal curvatures (B37) are judged at every tier, at 10 rad, and 10
  relative, per mm of the tolerance. At 1e-7 mm the bounds are as before; a value a little off now
  counts at a looser tier instead of failing.
- A point of the exact boundary (B41) holds at a tier when the kernel calls it on, or calls the
  points that far to either side in and out. Feature results ask B41 at up to 64 points of their
  exact boundary.
- A sample point within `10·ε` of the exact boundary is excused in B9, B15, B22, B25, B32, B34 and
  B36, since `classify` may call it on.
- B15 also asks at 4096 points about a blend, where a uniform sample rarely falls.
- Ten blend tests that checked only volume now check an exact area too.

### Tests added

121 tests and 1557 cases, 5104 cases in all:

| Directory        | Tests | Cases |
| ---------------- | ----: | ----: |
| `fillets/`       |    56 |   865 |
| `booleans/`      |    18 |   215 |
| `modify/`        |    13 |   212 |
| `constructions/` |    12 |   141 |
| `chamfers/`      |     8 |    69 |
| `queries/`       |     5 |    39 |
| `step/`          |     9 |    16 |

The blend tests take a ball onto, across and down earlier rounds, ride rims over curved and bowed
faces, end rounds where their faces touch, cut across a spline's repeated knot, run rounds and
chamfers on past slight kinks and stop them at real corners, and require a second round wider than
the one it runs across to be refused.

Six refusal tests are replaced so that every input the suite must see refused lies `100·ε` or more
past its limit: `chamfers/rejects-distance-of-zero-or-less`,
`chamfers/rejects-distance-too-big-for-its-faces`,
`chamfers/rejects-one-of-several-distances-too-big`,
`chamfers/rejects-two-distance-cut-deeper-than-a-face`, `fillets/rejects-radius-of-zero-or-less` and
`modify/rejects-shell-as-thick-as-the-part`.

### Timing

- A kernel's time is the geometric mean of the times of its cases that pass at 1e-7, each counted as
  at least 1 µs, in place of their median: a few slow cases no longer hide the rest, and every case
  weighs the same. The flat report's summary gives it as `time_geomean_ms`, beside `time_median_ms`.
  A test's time stays the median of its cases. The site shows reports from earlier versions with
  their median.
- The runner sends each request to the adapter in one write. It wrote the request into the adapter's
  unbuffered input pipe as it formatted it, a system call for each number, comma and bracket, inside
  the call's timed span. A call carrying thousands of points spent most of its time there: B9's
  classification of 4096 points took about 50 ms where the kernel's answer took under 1 ms. Every
  case is timed lower, most of all those that send many points.

### Reporting

- A crash is drawn apart from a failure, on the site and on the report page: its own mark, its own
  band and key, and its own list of cases.
- The report page ranks kernels by pass rate at 1e-7, then by time, then by name, as the site does,
  and gives each kernel's time on its card. A case's time there leaves out the STEP round trip, as
  the contract says.

## 2.0.2 (2026-11-25)

Verdicts and scores on 2.0.1 stand, except on the three tests below, where a case can only move from
failed to passed.

### Tests fixed

- `queries/hidden-lines-of-a-cylinder`, `queries/hidden-lines-of-a-drilled-box` and
  `queries/hidden-lines-of-a-sphere`: B38 could measure a drawing's vertex just short of a whole
  circle's seam by its distance round the circle to the seam, about `r·2π·(1 − t)`, instead of 0. An
  exact drawing with a vertex there failed. The search for the nearest point now runs across the
  seam. Results move from failed to passed only.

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
  or curvatures at probes got a failed case for a refused blend. Now the case is a refusal, as
  every other check of a blend case already scored it.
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
