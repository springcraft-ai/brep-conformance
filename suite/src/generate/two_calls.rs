//! Two edges meeting at a sharp corner, rounded in one call and in two. In two calls the second
//! round sees the first as a face like any other, and the contract decides the corner from that:
//! on a box, whose three edges at the corner are convex, the second edge's chain runs on over the
//! first round's end and down the upright, so the second call rounds the upright too; at a pocket's
//! rim, or a boss's foot, where the upright has the other convexity, the second round runs past the
//! corner, rides nothing there, and is trimmed against the first along a crease. Each is scored
//! against its own figure. At the pocket's rim and the boss's foot one call miters the corner, so
//! two calls at one radius give the one call's solid.

use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use crate::swept::integrate;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

/// The square spandrel a round of radius `r` takes off (or fills in) along a right-angled edge.
fn sp(r: f64) -> f64 {
    r * r * (1.0 - FRAC_PI_4)
}

/// The spandrel's moment about either of its faces.
fn moment(r: f64) -> f64 {
    r.ppowi(3) * (5.0 / 6.0 - FRAC_PI_4)
}

/// The solid two square spandrel prisms of radius `r` share where they cross at right angles.
fn crossed(r: f64) -> f64 {
    r.ppowi(3) * (5.0 / 3.0 - FRAC_PI_2)
}

/// How far the square spandrel of radius `r` reaches from one face at a distance `t` from the
/// other: `r − √(2rt − t²)`.
fn reach(r: f64, t: f64) -> f64 {
    r - (2.0 * r * t - t * t).max(0.0).sqrt()
}

/// `∫₀ᵗ √(2ρs − s²) ds`, the area under the circle of radius ρ through the origin, `t ≤ 2ρ`.
fn under_circle(rho: f64, t: f64) -> f64 {
    let q = (2.0 * rho * t - t * t).max(0.0).sqrt();
    (t - rho) / 2.0 * q + rho * rho / 2.0 * (((t - rho) / rho).clamp(-1.0, 1.0).pasin() + FRAC_PI_2)
}

/// What a second round of radius `r2` takes past the corner where a first of radius `r1 ≥ r2`
/// ends: at depth `t` it spans `reach(r2, t)` from the plane of the first round's end and
/// `reach(r1, t)` from the first round's wall, so `I = ∫₀^{r2} reach(r1, t)·reach(r2, t) dt`.
/// Multiplied out, `r1·r2² − r1·πr2²/4 − r2·∫√(2r1t − t²) + J`, with `J = ∫ t√((2r1 − t)(2r2 −
/// t)) dt` smooth on [0, r2] and taken by quadrature; `I = r³(5/3 − π/2)` at `r1 = r2`.
pub(super) fn trimmed_volume(r1: f64, r2: f64) -> f64 {
    let j = integrate(
        |t| t * ((2.0 * r1 - t) * (2.0 * r2 - t)).max(0.0).sqrt(),
        0.0,
        r2,
    );
    r1 * r2 * r2 - r1 * PI * r2 * r2 / 4.0 - r2 * under_circle(r1, r2) + j
}

/// What the same corner does to the area: the top's `r1·r2` past the corner and the part
/// `∫₀^{r2} reach(r1, t) dt` of the first round's end face that the second opens go; the second
/// round's cylinder over the part the first round's surface leaves, `∫₀^{π/2} reach(r1, r2(1 −
/// sin θ))·r2 dθ`, and the first round's cylinder run on over the second's spandrel,
/// `∫₀^{acos(1 − r2/r1)} reach(r2, r1(1 − cos φ))·r1 dφ`, come.
pub(super) fn trimmed_area(r1: f64, r2: f64) -> f64 {
    let face = r1 * r2 - under_circle(r1, r2);
    let second = integrate(|th| reach(r1, r2 * (1.0 - th.psin())) * r2, 0.0, FRAC_PI_2);
    let first = integrate(
        |ph| reach(r2, r1 * (1.0 - ph.pcos())) * r1,
        0.0,
        (1.0 - r2 / r1).pacos(),
    );
    -face - r1 * r2 + second + first
}

/// A chamfer of `d ≤ r1` past the corner, trimmed against a first round of `r1`: the triangle
/// `d − t` wide at depth `t`, volume `∫₀^d reach(r1, t)(d − t) dt` and area: the top's `r1·d` and
/// the opened `∫₀^d reach(r1, t) dt` go, the cut, `√2` times that, comes, and the round's cylinder
/// run on over the triangle, `∫₀^{acos(1 − d/r1)} (d − r1(1 − cos φ))·r1 dφ`.
fn chamfer_past_round(r1: f64, d: f64) -> (f64, f64) {
    // Under t = s², which takes the square root at the wall.
    let v = integrate(|s| reach(r1, s * s) * (d - s * s) * 2.0 * s, 0.0, d.sqrt());
    let face = r1 * d - under_circle(r1, d);
    let cyl = integrate(
        |ph| (d - r1 * (1.0 - ph.pcos())) * r1,
        0.0,
        (1.0 - d / r1).pacos(),
    );
    (v, -face - r1 * d + SQRT_2 * face + cyl)
}

/// A round of `r2 ≤ d1` past the corner, cut by a first chamfer's plane of `d1` run on: at depth
/// `t` it runs `d1 − t` past the corner, so it takes `S(r2)·d1 − M(r2)`; the area loses the top's
/// `d1·r2` and the chamfer's end face's `d1·r2 − r2²/2`, and gains the round's cylinder,
/// `(π/2)r2(d1 − r2) + r2²`, and the chamfer's plane over the spandrel, `√2·S(r2)`.
fn round_past_chamfer(d1: f64, r2: f64) -> (f64, f64) {
    (
        sp(r2) * d1 - moment(r2),
        -(d1 * r2 - r2 * r2 / 2.0) - d1 * r2
            + (FRAC_PI_2 * r2 * (d1 - r2) + r2 * r2)
            + SQRT_2 * sp(r2),
    )
}

fn at(p: Vec3, d: Vec3, s: f64) -> Vec3 {
    [p[0] + d[0] * s, p[1] + d[1] * s, p[2] + d[2] * s]
}

/// The right-handed frame at `corner` with x along `u1` and y along `u2`, its z along `along` or
/// against it; in the second case the origin moves to the far end, so that the box `[0, a]×[0,
/// b]×[0, len]` in it covers the same run.
fn run_frame(corner: Vec3, along: Vec3, u1: Vec3, u2: Vec3, len: f64) -> Frame {
    let z = cross3(u1, u2);
    let same = z[0] * along[0] + z[1] * along[1] + z[2] * along[2] > 0.0;
    Frame {
        origin: if same { corner } else { at(corner, along, len) },
        x: u1,
        y: u2,
        z,
    }
}

/// The spandrel a round of radius `r` takes off (or fills in) along an edge from `corner` for
/// `len` along unit `along`, its faces running from the edge along the unit `u1` and `u2`: the
/// square on the corner less the rod about the ball's centre line.
fn spandrel_run(corner: Vec3, along: Vec3, u1: Vec3, u2: Vec3, len: f64, r: f64) -> Shape {
    let square = Primitive::Box {
        frame: run_frame(corner, along, u1, u2, len),
        size: [r, r, len],
    };
    let c = at(at(corner, u1, r), u2, r);
    Shape::bool(
        Op::Difference,
        square,
        rod(at(c, along, -1.0), at(c, along, len + 1.0), r),
    )
}

/// The triangle a chamfer of `d` takes off (or fills in) along the same run: the square on the
/// corner cut by the plane through the two lines `d` back along each face.
fn chamfer_run(corner: Vec3, along: Vec3, u1: Vec3, u2: Vec3, len: f64, d: f64) -> Shape {
    let square = Primitive::Box {
        frame: run_frame(corner, along, u1, u2, len),
        size: [d, d, len],
    };
    let n = [0, 1, 2].map(|k| -(u1[k] + u2[k]) * FRAC_1_SQRT_2);
    Shape::bool(
        Op::Intersection,
        square,
        halfspace(at(corner, u1, d), n, along),
    )
}

/// The quarter turn about the upright through the middle of a plan `w × d` from the origin: the
/// same corner drawn facing another way.
fn quarter(w: f64, d: f64) -> Rigid {
    // Exact, so that the case's numbers are the same on every platform.
    Rigid {
        r: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        t: [(w + d) / 2.0, (d - w) / 2.0, 0.0],
    }
}

/// What one draw at a box's corner gives: the base, the result, its volume and area, the steps.
struct Draw {
    base: Shape,
    want: Shape,
    volume: f64,
    area: f64,
    steps: Vec<Step>,
    limit: bool,
}

/// A box `l1 × l2 × h`: edge A along x at `y = 0, z = h`, edge B along y at `x = l1, z = h`,
/// meeting at `(l1, 0, h)`. `first` blends A and then `second` blends B; `None` for `second`
/// blends both in `first`'s one call.
fn box_corner(l1: f64, l2: f64, h: f64, first: (Act, f64), second: Option<(Act, f64)>) -> Draw {
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let (nx, nz) = ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]);
    let base = axis_box([0.0; 3], [l1, l2, h]);
    let a_pt = [l1 * 0.4, 0.0, h];
    let run = |act: Act, corner: Vec3, along: Vec3, u1: Vec3, u2: Vec3, len: f64, s: f64| {
        if act == Act::Fillet {
            spandrel_run(corner, along, u1, u2, len, s)
        } else {
            chamfer_run(corner, along, u1, u2, len, s)
        }
    };
    let (act1, s1) = first;
    let a_run = run(act1, [0.0, 0.0, h], x, y, nz, l1, s1);
    let box_area = 2.0 * (l1 * l2 + l1 * h + l2 * h);
    let Some((act2, s2)) = second else {
        // One call: both rounds run to the corner and cross there, each cut flush at its far end.
        let b_run = run(act1, [l1, 0.0, h], y, nx, nz, l2, s1);
        let want = Shape::bool(
            Op::Difference,
            Shape::bool(Op::Difference, base.clone(), a_run),
            b_run,
        );
        let r = s1;
        return Draw {
            base: base.into(),
            want,
            volume: l1 * l2 * h - sp(r) * (l1 + l2) + crossed(r),
            area: box_area - (2.0 - FRAC_PI_2) * r * (l1 + l2) + (3.0 - PI) * r * r - 2.0 * sp(r),
            steps: vec![Step::Act(blend(
                Act::Fillet,
                vec![a_pt, [l1, l2 * 0.6, h]],
                r,
                vec![],
            ))],
            limit: false,
        };
    };
    let mut want = Shape::bool(Op::Difference, base.clone(), a_run);
    let (volume, area, b_pt);
    if act1 == Act::Fillet {
        // The second edge's chain runs on from B over the arc where A's round meets the end face
        // x = l1, and down the upright to the floor.
        let r1 = s1;
        b_pt = [l1, (r1 + l2) / 2.0, h];
        want = Shape::bool(
            Op::Difference,
            want,
            run(act2, [l1, r1, h], y, nx, nz, l2 - r1, s2),
        );
        want = Shape::bool(
            Op::Difference,
            want,
            run(act2, [l1, 0.0, 0.0], z, nx, y, h - r1, s2),
        );
        // Round the arc: in each half-plane through A's axis the section is the run's, turned a
        // quarter about the axis, inside the quadrant box by the corner.
        let axis = |x0: f64, rad: f64| rod([x0, r1, h - r1], [l1 + 1.0, r1, h - r1], rad);
        let quad = Shape::bool(
            Op::Intersection,
            axis_box([l1 - s2, 0.0, h - r1], [l1, r1, h]),
            axis(l1 - s2 - 1.0, r1),
        );
        let keep: Shape = if act2 == Act::Fillet {
            let r2 = s2;
            let ball_path: Shape = if r1 - r2 > 1e-12 {
                Shape::bool(
                    Op::Union,
                    axis(l1 - r2 - 1.0, r1 - r2),
                    Primitive::Torus {
                        frame: Frame::along([l1 - r2, r1, h - r1], x),
                        major: r1 - r2,
                        minor: r2,
                    },
                )
            } else {
                sphere([l1 - r2, r1, h - r1], r2).into()
            };
            ball_path
        } else {
            // The cone through the end face's circle of radius r1 − d and the cylinder's circle
            // d in from its end.
            cone(Frame::along([l1, r1, h - r1], nx), r1 - s2, r1, s2).into()
        };
        want = Shape::bool(
            Op::Difference,
            want,
            Shape::bool(Op::Difference, quad, keep),
        );
        let before = box_area - (2.0 - FRAC_PI_2) * r1 * l1 - 2.0 * sp(r1);
        let runs = (l2 - r1) + (h - r1);
        if act2 == Act::Fillet {
            let r2 = s2;
            volume =
                l1 * l2 * h - sp(r1) * l1 - sp(r2) * runs - FRAC_PI_2 * (sp(r2) * r1 - moment(r2));
            area = before
                - (2.0 - FRAC_PI_2) * r2 * runs
                - 2.0 * sp(r2)
                - FRAC_PI_4 * (2.0 * r1 * r2 - r2 * r2)
                - FRAC_PI_2 * r1 * r2
                + FRAC_PI_2 * r2 * (FRAC_PI_2 * (r1 - r2) + r2);
        } else {
            let d = s2;
            volume =
                l1 * l2 * h - sp(r1) * l1 - d * d / 2.0 * runs - FRAC_PI_4 * d * d * (r1 - d / 3.0);
            area = before + (SQRT_2 - 2.0) * d * runs
                - d * d
                - FRAC_PI_4 * (2.0 * r1 * d - d * d)
                - FRAC_PI_2 * r1 * d
                + FRAC_PI_2 * SQRT_2 * d * (r1 - d / 2.0);
        }
    } else {
        // A chamfer first: its edge leaves the top at 45°, so B's chain ends where it meets it, and
        // B's round runs straight on until A's plane cuts it. Run from y = 0, the round's part
        // short of that plane lies in what the chamfer took, as the second size is at most the
        // first.
        let (d1, r2) = (s1, s2);
        b_pt = [l1, (d1 + l2) / 2.0, h];
        want = Shape::bool(
            Op::Difference,
            want,
            spandrel_run([l1, 0.0, h], y, nx, nz, l2, r2),
        );
        volume = l1 * l2 * h - d1 * d1 / 2.0 * l1 - sp(r2) * (l2 - d1) - moment(r2);
        area = box_area + (SQRT_2 - 2.0) * d1 * l1
            - d1 * d1
            - 2.0 * r2 * (l2 - d1)
            - r2 * r2 / 2.0
            - SQRT_2 * sp(r2)
            + FRAC_PI_2 * r2 * (l2 - d1)
            + r2 * r2 * (FRAC_PI_2 - 1.0)
            - sp(r2);
    }
    Draw {
        base: base.into(),
        want,
        volume,
        area,
        steps: vec![
            Step::Act(blend(act1, vec![a_pt], s1, vec![])),
            Step::Act(blend(act2, vec![b_pt], s2, vec![])),
        ],
        limit: act1 == Act::Fillet && act2 == Act::Fillet && (s1 == s2 || inside_the_band(s1 - s2)),
    }
}

/// A rim of a centred `a × a` pocket `depth` deep in a `w × w × h` block (`fill` false), or the
/// foot of a centred `a × a` boss `tall` high on it (`fill` true): edge A along x at `y = lo` and
/// edge B along y at `x = hi`, meeting at the corner `(hi, lo, h)`. The pocket's upright there is
/// concave and the boss's convex, the other convexity from the rim's or foot's: the corner table's
/// row for a sharp edge of the other convexity. `first` blends A, then `second` blends B; `None`
/// blends both in one call, where the two rounds run on past the corner and are trimmed against
/// each other: the solid two calls at the one radius make. The boss is the pocket with solid and
/// air exchanged, so its figures are the pocket's with the volume's changes turned round.
fn rim_corner(fill: bool, a: f64, first: (Act, f64), second: Option<(Act, f64)>) -> Draw {
    rim_corner_at(fill, a, first, second, CornerOther::Miter)
}

/// [`rim_corner`] at either value of `corner_other`, which decides only the one call's corner:
/// under `Sweep` the ball swings round the upright there.
fn rim_corner_at(
    fill: bool,
    a: f64,
    first: (Act, f64),
    second: Option<(Act, f64)>,
    corner: CornerOther,
) -> Draw {
    if second.is_none() && corner == CornerOther::Miter {
        // B's run on past the corner, trimmed against A's run on: the two calls at one radius,
        // their two edges named in one call.
        let two = rim_corner_at(fill, a, first, Some(first), corner);
        let points = two
            .steps
            .iter()
            .flat_map(|s| match s {
                Step::Act(f) => f.points.clone(),
                _ => unreachable!("two blends"),
            })
            .collect();
        let (act, r) = first;
        return Draw {
            steps: vec![Step::Act(blend(act, points, r, vec![]))],
            ..two
        };
    }
    let (w, h) = (40.0, 12.0);
    let (lo, hi) = ((w - a) / 2.0, (w + a) / 2.0);
    let deep = if fill { 4.0 } else { 6.0 };
    let block = axis_box([0.0; 3], [w, w, h]);
    let base: Shape = if fill {
        Shape::bool(Op::Union, block, axis_box([lo, lo, h], [hi, hi, h + deep]))
    } else {
        Shape::bool(
            Op::Difference,
            block,
            axis_box([lo, lo, h - deep], [hi, hi, h + 1.0]),
        )
    };
    let (v0, a0) = (
        w * w * h + if fill { a * a * deep } else { -a * a * deep },
        2.0 * w * w + 4.0 * w * h + 4.0 * a * deep,
    );
    let sign = if fill { 1.0 } else { -1.0 };
    // Away from the wall into the round's region, and up (a foot) or down (a rim).
    let vert = [0.0, 0.0, sign];
    let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let (ny, px) = ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
    let a_pt = [lo + 0.4 * a, lo, h];
    let b_pt = [hi, lo + 0.6 * a, h];
    let op = if fill { Op::Union } else { Op::Difference };
    let run = |act: Act, corner: Vec3, along: Vec3, u1: Vec3, len: f64, s: f64| {
        if act == Act::Fillet {
            spandrel_run(corner, along, u1, vert, len, s)
        } else {
            chamfer_run(corner, along, u1, vert, len, s)
        }
    };
    let (act1, s1) = first;
    let a_run = run(act1, [lo, lo, h], x, ny, a, s1);
    let mut want = Shape::bool(op, base.clone(), a_run);
    let Some((act2, s2)) = second else {
        let r = s1;
        want = Shape::bool(op, want, run(act1, [hi, lo, h], y, px, a, r));
        // The ball swings round the upright at (hi, lo): the quarter of the can of radius r about
        // it outside the walls, less the horn torus the ball sweeps.
        let zc = h + sign * r;
        let can = axis_box([hi, lo - r, h.min(zc)], [hi + r, lo, h.max(zc)]);
        let can = Shape::bool(
            Op::Intersection,
            can,
            Primitive::Cylinder {
                frame: Frame::at([hi, lo, h.min(zc)]),
                radius: r,
                height: r,
            },
        );
        let horn = Primitive::Revolve {
            frame: Frame::at([hi, lo, zc]),
            profile: Profile {
                loops: vec![circle([r, 0.0], r, true)],
            },
            angle: TAU,
        };
        want = Shape::bool(op, want, Shape::bool(Op::Difference, can, horn));
        let swing = FRAC_PI_4 * crossed(r);
        return Draw {
            base,
            want,
            volume: v0 + sign * (2.0 * a * sp(r) + swing),
            area: a0 - (2.0 - FRAC_PI_2) * r * 2.0 * a
                + FRAC_PI_4 * (PI - 3.0) * r * r
                + 2.0 * sp(r),
            steps: vec![Step::Act(blend(Act::Fillet, vec![a_pt, b_pt], r, vec![]))],
            limit: false,
        };
    };
    // B's own run, then its run on past the corner along the plane x = hi, to where A's end face
    // turns back: there it is trimmed against A's surface continued (a round's rod, or a
    // chamfer's plane).
    want = Shape::bool(op, want, run(act2, [hi, lo, h], y, px, a, s2));
    let past = run(act2, [hi, lo - s1, h], y, px, s1, s2);
    let trimmed = if act1 == Act::Fillet {
        let c = [0.0, lo - s1, h + sign * s1];
        Shape::bool(
            Op::Difference,
            past,
            rod([hi - 1.0, c[1], c[2]], [hi + s2 + 1.0, c[1], c[2]], s1),
        )
    } else {
        // A's plane: (lo − y) + |h − z| ≤ d1 holds A's cut and its run on.
        let n = [0.0, FRAC_1_SQRT_2, -sign * FRAC_1_SQRT_2];
        Shape::bool(Op::Intersection, past, halfspace([0.0, lo - s1, h], n, x))
    };
    want = Shape::bool(op, want, trimmed);
    let flat = |act: Act, s: f64| {
        if act == Act::Fillet {
            (sp(s), -(2.0 - FRAC_PI_2) * s)
        } else {
            (s * s / 2.0, (SQRT_2 - 2.0) * s)
        }
    };
    let (q1, per1) = flat(act1, s1);
    let (q2, per2) = flat(act2, s2);
    let (cv, ca) = match (act1, act2) {
        (Act::Fillet, Act::Fillet) => (trimmed_volume(s1, s2), trimmed_area(s1, s2)),
        (Act::Fillet, _) => chamfer_past_round(s1, s2),
        _ => round_past_chamfer(s1, s2),
    };
    Draw {
        base,
        want,
        volume: v0 + sign * (a * q1 + a * q2 + cv),
        // Each run's far end leaves its section as a face: A's two, B's one.
        area: a0 + per1 * a + 2.0 * q1 + per2 * a + q2 + ca,
        steps: vec![
            Step::Act(blend(act1, vec![a_pt], s1, vec![])),
            Step::Act(blend(act2, vec![b_pt], s2, vec![])),
        ],
        limit: false,
    }
}

fn finish(d: Draw, turn: Option<Rigid>, variant: &'static str) -> Drawn {
    let Draw {
        base,
        want,
        volume,
        area,
        steps,
        limit,
    } = d;
    let (base, want, steps) = match turn {
        None => (base, want, steps),
        Some(m) => (
            base.moved(&m),
            want.moved(&m),
            steps
                .into_iter()
                .map(|s| match s {
                    Step::Act(f) => Step::Act(f.moved(&m)),
                    other => other,
                })
                .collect(),
        ),
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(steps),
        variant: Some(variant),
        at_limit: limit.then_some(AtLimit::Formed),
        ..Default::default()
    };
    (base, want, exact)
}

/// Two fillets at a sharp corner, in one call and in two in either order (the first round on
/// either wall), at equal and unequal radii: a box's top corner, a pocket's rim corner and a
/// boss's foot corner. On the box the second radius is at most the first's: the second ball rolls
/// round the first round's end, inside it, which it fits up to the first's radius. At that radius,
/// or a millionth under it with the first at most 1 so that the gap lies within `10·ε`, it is at
/// the limit, its centre all but standing still. Past it the second chain turns at the first round
/// more tightly than its ball, which [`second_round_wider_than_the_first`] draws. The three
/// corners, and the four pairs of radii, are each taken in turn.
pub(super) fn two_calls_at_a_sharp_corner(r: &mut Rng) -> Drawn {
    let kind = r.turn(3) as u64;
    let one = r.next_u64().is_multiple_of(3);
    let turned = r.next_u64().is_multiple_of(2);
    let (r1, r2) = match r.turn(4) {
        0 => {
            let r1 = r.range(1.2, 2.0);
            (r1, r1)
        }
        1 => {
            let r1 = r.range(0.8, 1.0);
            (r1, r1 * (1.0 - 1e-6))
        }
        _ => {
            let r1 = r.range(1.2, 2.0);
            (r1, r1 * r.range(0.55, 0.9))
        }
    };
    let second = (!one).then_some((Act::Fillet, r2));
    let variant = "fillets/two-calls-at-a-sharp-corner";
    match kind {
        0 => {
            let (l1, l2, h) = (r.range(9.0, 14.0), r.range(9.0, 14.0), r.range(6.0, 9.0));
            let d = box_corner(l1, l2, h, (Act::Fillet, r1), second);
            finish(d, turned.then(|| quarter(l1, l2)), variant)
        }
        k => {
            let a = r.range(10.0, 14.0);
            let d = rim_corner(k == 2, a, (Act::Fillet, r1), second);
            finish(d, turned.then(|| quarter(40.0, 40.0)), variant)
        }
    }
}

/// A fillet and a chamfer at the same corners, one call after the other in either order: on a
/// box (over the round's end the chamfer is a cone; after the chamfer the round runs on and is cut
/// by its plane), at a pocket's rim and at a boss's foot (each trimmed against the first's surface
/// run on). The second is at most the first, so that it ends within the first's section. Each
/// corner in each order is taken in turn.
pub(super) fn fillet_and_chamfer_at_a_sharp_corner(r: &mut Rng) -> Drawn {
    let [corner, order] = r.turns([3, 2]);
    let kind = corner as u64;
    let chamfer_first = order == 1;
    let turned = r.next_u64().is_multiple_of(2);
    let s1 = r.range(1.4, 2.2);
    let s2 = s1 * r.range(0.5, 0.9);
    let (first, second) = if chamfer_first {
        ((Act::Chamfer, s1), (Act::Fillet, s2))
    } else {
        ((Act::Fillet, s1), (Act::Chamfer, s2))
    };
    let variant = "chamfers/beside-a-fillet-at-a-sharp-corner";
    match kind {
        0 => {
            let (l1, l2, h) = (r.range(9.0, 14.0), r.range(9.0, 14.0), r.range(6.0, 9.0));
            let d = box_corner(l1, l2, h, first, Some(second));
            finish(d, turned.then(|| quarter(l1, l2)), variant)
        }
        k => {
            let a = r.range(10.0, 14.0);
            let d = rim_corner(k == 2, a, first, Some(second));
            finish(d, turned.then(|| quarter(40.0, 40.0)), variant)
        }
    }
}

/// The two top steps of a box `l1 × l2 × h`: edge A, along x at `y = 0`, rounded `r1`, then edge
/// B, along y at `x = l1`, rounded `r2`.
fn a_then_b(l1: f64, l2: f64, h: f64, r1: f64, r2: f64) -> Vec<Step> {
    vec![
        Step::Act(blend(Act::Fillet, vec![[l1 * 0.4, 0.0, h]], r1, vec![])),
        Step::Act(blend(
            Act::Fillet,
            vec![[l1, (r1 + l2) / 2.0, h]],
            r2,
            vec![],
        )),
    ]
}

/// `p ↦ second(first(p))`.
fn then(first: &Rigid, second: &Rigid) -> Rigid {
    let r =
        [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| second.r[i][k] * first.r[k][j]).sum()));
    Rigid {
        r,
        t: second.point(first.t),
    }
}

/// A box's two top edges at a corner rounded in two calls, the second wider than the first. The
/// second edge's chain runs on over the first round's end and down the upright, and turns at the
/// first round more tightly than its ball: `fillets/crossing-an-earlier-round`'s corner turned a
/// third of a turn about the corner's diagonal, the first round in the place of that test's
/// upright one. As there, the runs are exact, and within the ball about the turn the result lies
/// between the box with its first round and what the pivoting ball leaves (sound). Or, one case in
/// two, the first round 0.8 to 0.99 and the second a millionth wider, within `10·ε` of it: at the
/// limit, where a refusal passes and a build is held to the two rounds at equal radii.
pub(super) fn second_round_wider_than_the_first(rng: &mut Rng) -> Drawn {
    let turned = rng.next_u64().is_multiple_of(2);
    let variant = "fillets/two-calls-at-a-sharp-corner";
    if rng.turn(2) == 0 {
        let (l1, l2, h) = (
            rng.range(9.0, 14.0),
            rng.range(9.0, 14.0),
            rng.range(6.0, 9.0),
        );
        let r1 = rng.range(0.8, 0.99);
        let r2 = r1 * (1.0 + 1e-6);
        let mut d = box_corner(l1, l2, h, (Act::Fillet, r1), Some((Act::Fillet, r1)));
        d.steps = a_then_b(l1, l2, h, r1, r2);
        d.limit = true;
        return finish(d, turned.then(|| quarter(l1, l2)), variant);
    }
    // The second round `r` 1 to 3, the first 0.35 to 0.8 of it.
    let r = rng.range(1.0, 3.0);
    let cr = super::tight::crossing(rng, r, 0.35, 0.8);
    let (rho, a, b, h) = (cr.turn.rho, cr.a, cr.b, cr.h);
    let (_, sound) = super::tight::crossing_sound(&cr);
    // The crossing's upright (−z) onto A (−x), its first top edge (−x) onto B (+y) and its second
    // (+y) onto the upright (−z): its corner (a, 0, h) onto ours, (l1, 0, h') with l1 = h,
    // l2 = a, h' = b.
    let onto = Rigid {
        r: [[0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]],
        t: [0.0, a, b],
    };
    let (l1, l2, height) = (h, a, b);
    let turn = turned.then(|| quarter(l1, l2));
    let motion = match &turn {
        Some(q) => then(&onto, q),
        None => onto,
    };
    let base: Shape = axis_box([0.0; 3], [l1, l2, height]).into();
    let d = Draw {
        base: base.clone(),
        want: base,
        volume: 0.0,
        area: 0.0,
        steps: a_then_b(l1, l2, height, rho, r),
        limit: false,
    };
    let (base, _, e) = finish(d, turn, variant);
    let exact = Exact {
        chain: e.chain,
        variant: e.variant,
        sound: Some(super::tight::sound_moved(sound, &motion)),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle;
    use crate::swept::gauss;

    /// The worked figures of the spec, which a Python check of their own reproduces.
    #[test]
    fn the_worked_figures() {
        let close = |got: f64, want: f64| (got - want).abs() < 1e-6 * want.abs().max(1.0);
        let fig = |d: Draw| (d.volume, d.area);
        let f = Act::Fillet;
        let c = Act::Chamfer;
        for (got, want) in [
            (
                fig(box_corner(12.0, 10.0, 8.0, (f, 2.0), None)),
                (941.8820011, 570.8318531),
            ),
            (
                fig(box_corner(12.0, 10.0, 8.0, (f, 2.0), Some((f, 1.5)))),
                (941.6763483, 567.7305222),
            ),
            (
                fig(box_corner(10.0, 12.0, 8.0, (f, 2.0), Some((f, 1.5)))),
                (942.4274547, 568.1597259),
            ),
            (
                fig(box_corner(12.0, 10.0, 8.0, (f, 2.0), Some((f, 2.0)))),
                (935.5870139, 563.1061870),
            ),
            (
                fig(box_corner(12.0, 10.0, 8.0, (f, 2.0), Some((c, 1.2)))),
                (937.8095545, 566.0242577),
            ),
            (
                fig(box_corner(12.0, 10.0, 8.0, (c, 2.0), Some((f, 1.5)))),
                (931.9753857, 567.7842602),
            ),
            (
                fig(rim_corner(false, 12.0, (f, 2.0), None)),
                (18314.63126, 5389.681409),
            ),
            (
                fig(rim_corner_at(
                    false,
                    12.0,
                    (f, 2.0),
                    None,
                    CornerOther::Sweep,
                )),
                (18314.79585, 5389.559865),
            ),
            (
                fig(rim_corner(false, 12.0, (f, 2.0), Some((f, 2.0)))),
                (18314.63126, 5389.681409),
            ),
            (
                fig(rim_corner(false, 12.0, (f, 2.0), Some((f, 1.5)))),
                (18319.41279, 5391.787946),
            ),
            (
                fig(rim_corner(false, 12.0, (f, 2.0), Some((c, 1.2)))),
                (18316.40383, 5391.449256),
            ),
            (
                fig(rim_corner(false, 12.0, (c, 2.0), Some((f, 1.5)))),
                (18305.40182, 5389.934270),
            ),
        ] {
            assert!(
                close(got.0, want.0) && close(got.1, want.1),
                "{got:?} {want:?}"
            );
        }
        // The boss's foot on 20 × 20 × 10 with a 10 × 10 × 4 boss, as the spec works it, is the
        // pocket's terms with its own base: its corner terms are rim_corner's. In one call the
        // miter fills the square both runs reach, `crossed`, and the swept corner a quarter turn
        // of the section.
        let (base_v, base_a) = (20.0 * 20.0 * 10.0 + 400.0, 2.0 * 400.0 + 800.0 + 160.0);
        let one_v = base_v + 2.0 * 10.0 * sp(1.5) + crossed(1.5);
        assert!(close(one_v, 4409.980645), "{one_v}");
        let swept_v = base_v + 2.0 * 10.0 * sp(1.5) + FRAC_PI_4 * crossed(1.5);
        assert!(close(swept_v, 4409.911208), "{swept_v}");
        let two_v = base_v + 10.0 * sp(1.5) + 10.0 * sp(1.0) + trimmed_volume(1.5, 1.0);
        let two_a =
            base_a - (2.0 - FRAC_PI_2) * 25.0 + 2.0 * sp(1.5) + sp(1.0) + trimmed_area(1.5, 1.0);
        assert!(
            close(two_v, 4407.146495) && close(two_a, 1750.228359),
            "{two_v} {two_a}"
        );
    }

    /// The trimmed corner's volume and area another way: the volume as the integral of the two
    /// widths' product; the area as the top over the corner's plan, a graph of depth
    /// `min(D₁(u), D₂(v))`, `D(u) = r − √(2ru − u²)`, integrated across `v` where each branch is
    /// the lesser. At equal radii, `r³(5/3 − π/2)` and `2r²(π/2 − 1)` less what the top and face
    /// lose.
    #[test]
    fn the_trimmed_corner_by_its_widths_and_as_a_graph() {
        for (r1, r2) in [(1.5f64, 1.5f64), (2.0, 1.3), (1.7, 1.0), (1.0, 0.6)] {
            let v = integrate(
                |s| reach(r1, s * s) * reach(r2, s * s) * 2.0 * s,
                0.0,
                r2.sqrt(),
            );
            let i = trimmed_volume(r1, r2);
            assert!((v - i).abs() < 1e-9 * i, "{r1} {r2}: {v} {i}");
            let slope = |r: f64, u: f64| {
                let q = (2.0 * r * u - u * u).max(1e-300).sqrt();
                (1.0 + ((r - u) / q).powi(2)).sqrt()
            };
            // Substitute u = r(1 − cos θ) on each axis, which takes the slope's 1/√u at the wall.
            // The branches cross at a kink, so by plain panels rather than to rounding.
            let graph = gauss(
                &|th: f64| {
                    let u = r1 * (1.0 - th.pcos());
                    let du = r1 * th.psin();
                    let da = reach(r1, u);
                    let vs = if da <= r2 { reach(r2, da) } else { 0.0 };
                    let mine = vs * slope(r1, u) * du;
                    let theirs = if vs < r2 {
                        let lo = (1.0 - vs / r2).clamp(-1.0, 1.0).pacos();
                        gauss(
                            &|ph: f64| {
                                let v = r2 * (1.0 - ph.pcos());
                                slope(r2, v) * r2 * ph.psin()
                            },
                            lo,
                            FRAC_PI_2,
                            8,
                        )
                    } else {
                        0.0
                    };
                    mine + theirs * du
                },
                0.0,
                FRAC_PI_2,
                400,
            );
            let face = r1 * r2 - under_circle(r1, r2);
            let want = trimmed_area(r1, r2) + face + r1 * r2;
            assert!(
                (graph - want).abs() < 1e-6 * want,
                "{r1} {r2}: {graph} {want}"
            );
            if r1 == r2 {
                assert!((i - crossed(r1)).abs() < 1e-13);
                assert!((want - 2.0 * r1 * r1 * (FRAC_PI_2 - 1.0)).abs() < 1e-12);
            }
        }
    }

    /// The box's pieces round the first round's end by slices: the arc's spandrel turned a
    /// quarter, sliced across A's axis, `(π/4)(r1² − ρ_in(s)²)` with `ρ_in` the ball's tube's
    /// inner edge; the torus piece as a surface of revolution; the chamfer's cone by slices.
    #[test]
    fn the_pieces_round_the_box_corner_by_slices() {
        let (r1, r2, d) = (2.0, 1.5, 1.2);
        let slice = |s: f64| {
            let inner = r1 - r2 + (r2 * r2 - s * s).max(0.0).sqrt();
            FRAC_PI_4 * (r1 * r1 - inner * inner)
        };
        // Under s = r2 sin u, which takes the square root at the tube's edge.
        let v = integrate(|u| slice(r2 * u.psin()) * r2 * u.pcos(), 0.0, FRAC_PI_2);
        let want = FRAC_PI_2 * (sp(r2) * r1 - moment(r2));
        assert!((v - want).abs() < 1e-8 * want, "{v} {want}");
        let torus = integrate(
            |a| FRAC_PI_2 * (r1 - r2 + r2 * a.psin()) * r2,
            0.0,
            FRAC_PI_2,
        );
        let want = FRAC_PI_2 * r2 * (FRAC_PI_2 * (r1 - r2) + r2);
        assert!((torus - want).abs() < 1e-12 * want);
        let cone_v = integrate(|s| FRAC_PI_4 * (r1 * r1 - (r1 - d + s).powi(2)), 0.0, d);
        let want = FRAC_PI_4 * d * d * (r1 - d / 3.0);
        assert!((cone_v - want).abs() < 1e-12 * want);
    }

    /// How far `want` differs from `base` in volume, by a jittered grid over boxes that hold every
    /// point where they differ, each point counted in the first box that holds it.
    fn sampled_change(base: &Shape, want: &Shape, boxes: &[(Vec3, Vec3)], rng: &mut Rng) -> f64 {
        let cell = 0.04;
        let mut change = 0.0;
        for (k, &(lo, hi)) in boxes.iter().enumerate() {
            let n = [0, 1, 2].map(|a| ((hi[a] - lo[a]) / cell).ceil().max(1.0) as usize);
            let step = [0, 1, 2].map(|a| (hi[a] - lo[a]) / n[a] as f64);
            let vol = step[0] * step[1] * step[2];
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for l in 0..n[2] {
                        let q = [i, j, l];
                        let q = [0, 1, 2]
                            .map(|a| lo[a] + (q[a] as f64 + rng.range(0.0, 1.0)) * step[a]);
                        let inside =
                            |b: &(Vec3, Vec3)| (0..3).all(|a| b.0[a] <= q[a] && q[a] < b.1[a]);
                        if boxes[..k].iter().any(inside) {
                            continue;
                        }
                        let (x, y) = (oracle::contains(want, q), oracle::contains(base, q));
                        change += vol * (x as i32 - y as i32) as f64;
                    }
                }
            }
        }
        change
    }

    /// Each expected shape holds its stated volume: sampled where it differs from the base, the
    /// change agrees with the closed form's within the sample's error, far finer than the gap
    /// between one call and two at the corner.
    #[test]
    fn the_shapes_hold_their_volumes() {
        let mut rng = Rng::new(29);
        let (f, c) = (Act::Fillet, Act::Chamfer);
        let (l1, l2, h) = (11.0, 9.0, 7.0);
        let base_box = l1 * l2 * h;
        for (first, second) in [
            ((f, 2.0), None),
            ((f, 2.0), Some((f, 1.5))),
            ((f, 1.8), Some((f, 1.8))),
            ((f, 2.0), Some((c, 1.2))),
            ((c, 2.0), Some((f, 1.5))),
        ] {
            let d = box_corner(l1, l2, h, first, second);
            let s = 2.0;
            let boxes = [
                ([0.0, 0.0, h - s], [l1, s, h]),
                ([l1 - s, 0.0, h - s], [l1, l2, h]),
                ([l1 - s, 0.0, 0.0], [l1, s, h]),
            ];
            let got = sampled_change(&d.base, &d.want, &boxes, &mut rng);
            let want = d.volume - base_box;
            assert!(
                (got - want).abs() < 0.03,
                "box {first:?} {second:?}: {got} {want}"
            );
        }
        let a = 12.0;
        let (lo, hi) = ((40.0 - a) / 2.0, (40.0 + a) / 2.0);
        for fill in [false, true] {
            for (first, second, corner) in [
                ((f, 2.0), None, CornerOther::Miter),
                ((f, 2.0), None, CornerOther::Sweep),
                ((f, 2.0), Some((f, 2.0)), CornerOther::Miter),
                ((f, 2.0), Some((f, 1.5)), CornerOther::Miter),
                ((f, 2.0), Some((c, 1.2)), CornerOther::Miter),
                ((c, 2.0), Some((f, 1.5)), CornerOther::Miter),
            ] {
                let d = rim_corner_at(fill, a, first, second, corner);
                let (z0, z1) = if fill { (12.0, 14.0) } else { (10.0, 12.0) };
                let boxes = [
                    ([lo, lo - 2.0, z0], [hi + 2.0, lo, z1]),
                    ([hi, lo, z0], [hi + 2.0, hi, z1]),
                ];
                let got = sampled_change(&d.base, &d.want, &boxes, &mut rng);
                let v0 = 40.0 * 40.0 * 12.0 + if fill { 4.0 } else { -6.0 } * a * a;
                let want = d.volume - v0;
                assert!(
                    (got - want).abs() < 0.03,
                    "{fill} {first:?} {second:?} {corner:?}: {got} {want}"
                );
            }
        }
    }

    /// Both families draw, each case's steps one or two and its figures finite.
    #[test]
    fn the_families_draw() {
        let mut rng = Rng::new(31);
        let mut lens = std::collections::BTreeSet::new();
        for k in 0..40 {
            let (_, _, e) = if k % 2 == 0 {
                two_calls_at_a_sharp_corner(&mut rng)
            } else {
                fillet_and_chamfer_at_a_sharp_corner(&mut rng)
            };
            assert!(e.result_volume.unwrap().is_finite() && e.result_area.unwrap() > 0.0);
            lens.insert(e.chain.unwrap().len());
        }
        assert_eq!(lens.into_iter().collect::<Vec<_>>(), vec![1, 2]);
    }

    /// A second round wider than the first is at the limit within `10·ε` of it, held to the two
    /// rounds at equal radii; past that it is sound, the crossing's corner turned onto the box's:
    /// the ball about the turn centred `r` in from the end face, the first round's wall and the
    /// top, and each contact on a face of the box, square to it.
    #[test]
    fn a_second_round_wider_than_the_first_is_at_the_limit_or_sound() {
        let mut rng = Rng::new(37);
        let mut seen = [0usize; 2];
        for case in 0..40 {
            rng.at_case(case);
            let (base, _, e) = second_round_wider_than_the_first(&mut rng);
            let steps = e.chain.as_ref().unwrap();
            let size = |k: usize| match &steps[k] {
                Step::Act(f) => f.size,
                _ => unreachable!(),
            };
            let (r1, r2) = (size(0), size(1));
            assert!(r2 > r1);
            let at_limit = r2 - r1 <= 10.0 * crate::run::TOLERANCE;
            seen[usize::from(at_limit)] += 1;
            if at_limit {
                assert_eq!(e.at_limit, Some(AtLimit::Formed));
                assert!(e.sound.is_none() && e.result_volume.unwrap() > 0.0);
                continue;
            }
            assert!(e.at_limit.is_none() && e.result_volume.is_none());
            assert!(r2 >= r1 / 0.8 * (1.0 - 1e-12) && r1 >= 0.35 * r2 * (1.0 - 1e-12));
            let sound = e.sound.unwrap();
            let Shape::Prim(Primitive::Box { frame, size: w }) = base else {
                panic!("a box");
            };
            // In the box's own frame, which a turned case turns with it, A runs along x at y = 0
            // and B along y at x = w₀.
            let axes = [frame.x, frame.y, frame.z];
            let dot = |u: Vec3, v: Vec3| (0..3).map(|k| u[k] * v[k]).sum::<f64>();
            let local = |p: Vec3| axes.map(|v| dot([0, 1, 2].map(|k| p[k] - frame.origin[k]), v));
            let Some(Shape::Prim(Primitive::Sphere { frame: ball, .. })) = &sound.zone else {
                panic!("a ball about the turn");
            };
            let c = local(ball.origin);
            let want = [w[0] - r2, r2, w[2] - r2];
            assert!(
                (0..3).all(|k| (c[k] - want[k]).abs() < 1e-9),
                "{c:?} against {want:?}"
            );
            for (p, n) in &sound.contacts {
                let (q, m) = (local(*p), axes.map(|v| dot(*n, v)));
                let axis = (0..3).find(|&k| m[k].abs() > 1.0 - 1e-12).unwrap();
                let face = if m[axis] > 0.0 { w[axis] } else { 0.0 };
                assert!((q[axis] - face).abs() < 1e-9, "{q:?} {m:?}");
            }
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }
}
