//! Refusal pairs: at each limit the functions set, a case just inside it, which must be built and
//! is judged exactly, and one past it by `100·ε` or more in the geometry, which must be refused.
//! Each pair shares a test, so a kernel that builds both, or refuses both, is seen to in one
//! place. An input within `100·ε` of its limit is drawn only as a case at the limit, where either
//! answer passes and a build is judged as built.

use super::*;
use crate::portable::Portable;

/// `10^x` for `x` drawn evenly from `lo` to `hi`: a margin drawn across several decades.
fn decade(r: &mut Rng, lo: f64, hi: f64) -> f64 {
    10f64.ppowf(r.range(lo, hi))
}

/// A box `w` from the origin, its least thickness for a shell open at the top: the walls meet at
/// half the narrower width, the floor reaches the opening at the height.
fn shell_limit(w: Vec3) -> f64 {
    (0.5 * w[0]).min(0.5 * w[1]).min(w[2])
}

fn shell_at(w: Vec3, t: f64) -> Feature {
    Feature {
        act: Act::Shell,
        points: vec![[w[0] / 2.0, w[1] / 2.0, w[2]]],
        size: t,
        pull: None,
        radii: Vec::new(),
        matrix: None,
    }
}

const SHELL: &str = "modify/shell-at-its-limit";

/// A box open at its top and shelled to a thickness short of where its walls, or its floor and
/// opening, meet by a thousandth to a tenth of it. The result is the box less the cavity
/// `[t, w₀ − t] × [t, w₁ − t] × [t, h]`.
pub(super) fn shell_inside(r: &mut Rng) -> FeatureDraw {
    let w = [r.range(4.0, 20.0), r.range(4.0, 20.0), r.range(2.0, 10.0)];
    let t = shell_limit(w) * (1.0 - decade(r, -3.0, -1.0));
    let base = axis_box([0.0; 3], w);
    let (a, b, c) = (w[0] - 2.0 * t, w[1] - 2.0 * t, w[2] - t);
    let cavity = axis_box([t, t, t], [w[0] - t, w[1] - t, w[2] + 1.0]);
    let volume = w[0] * w[1] * w[2] - a * b * c;
    // The box's skin less its open top, then the cavity's floor and four walls.
    let area = 2.0 * w[0] * w[1] + 2.0 * w[2] * (w[0] + w[1]) - a * b + a * b + 2.0 * c * (a + b);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some(SHELL),
        ..Default::default()
    };
    let want = Shape::bool(Op::Difference, base.clone(), cavity);
    (base, shell_at(w, t), want, exact)
}

/// The same box shelled past its limit by a hundred-thousandth to a tenth of it, 2e-5 mm or more
/// since the limit is 2 or more: refused. A shell exactly at the limit, where the walls meet and
/// leave no cavity, is not drawn: there a kernel may defend either answer.
pub(super) fn shell_past(r: &mut Rng) -> FeatureDraw {
    let w = [r.range(4.0, 20.0), r.range(4.0, 20.0), r.range(2.0, 10.0)];
    let past = decade(r, -5.0, -1.0);
    let t = shell_limit(w) * (1.0 + past);
    let base = axis_box([0.0; 3], w);
    let exact = Exact {
        variant: Some(SHELL),
        ..Default::default()
    };
    (base.clone(), shell_at(w, t), base.into(), exact)
}

const MOVE: &str = "modify/move-faces-at-their-limit";

/// A box's top moved straight down by `d`.
fn top_moved(w: Vec3, d: f64) -> Feature {
    Feature {
        act: Act::MoveFaces,
        points: vec![[w[0] / 2.0, w[1] / 2.0, w[2]]],
        size: d,
        pull: None,
        radii: Vec::new(),
        matrix: Some([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, -d],
        ]),
    }
}

/// A box's top moved down to a thousandth to a tenth of the height above its floor: the box that
/// thin.
pub(super) fn move_inside(r: &mut Rng) -> FeatureDraw {
    let w = [r.range(3.0, 10.0), r.range(3.0, 10.0), r.range(2.0, 8.0)];
    let left = w[2] * decade(r, -3.0, -1.0);
    let base = axis_box([0.0; 3], w);
    let want = axis_box([0.0; 3], [w[0], w[1], left]);
    let exact = Exact {
        variant: Some(MOVE),
        ..Default::default()
    };
    (base, top_moved(w, w[2] - left), want.into(), exact)
}

/// A box's top moved down through its floor, by a thousandth to the whole height more than the
/// height: refused.
pub(super) fn move_past(r: &mut Rng) -> FeatureDraw {
    let w = [r.range(3.0, 10.0), r.range(3.0, 10.0), r.range(2.0, 8.0)];
    let d = w[2] * (1.0 + decade(r, -3.0, 0.0));
    let base = axis_box([0.0; 3], w);
    let exact = Exact {
        variant: Some(MOVE),
        ..Default::default()
    };
    (base.clone(), top_moved(w, d), base.into(), exact)
}

const DRAFT: &str = "modify/draft-at-its-limit";

/// A box's side x = 0 drafted by `angle` about its floor, pulled up z.
fn side_drafted(w: Vec3, angle: f64) -> Feature {
    Feature {
        act: Act::Draft,
        points: vec![[0.0, w[1] / 2.0, w[2] / 2.0]],
        size: angle,
        pull: Some(([0.0; 3], [0.0, 0.0, 1.0])),
        radii: Vec::new(),
        matrix: None,
    }
}

/// A box's side x = 0 drafted inward about its floor by π/2 less a thousandth to a tenth of it.
/// The side then leans to `x = z·tan θ` and meets the opposite side at `z = w/tan θ`, well below
/// the top: the result is the wedge under it, as the `drafts` family's closed forms give with one
/// side drafted.
pub(super) fn draft_inside(r: &mut Rng) -> FeatureDraw {
    let w = [r.range(3.0, 10.0), r.range(3.0, 10.0), r.range(2.0, 8.0)];
    let angle = FRAC_PI_2 * (1.0 - decade(r, -3.0, -1.0));
    let base = axis_box([0.0; 3], w);
    let (s, c) = angle.psin_cos();
    let tau = angle.ptan();
    let z = w[2].min(w[0] / tau);
    let want = Shape::bool(
        Op::Intersection,
        base.clone(),
        halfspace([0.0; 3], [c, 0.0, -s], [0.0, 1.0, 0.0]),
    );
    // The section at height z' is (w − z'·tan θ) by w₁, down to z.
    let volume = w[1] * (w[0] * z - tau * z * z / 2.0);
    let top = (w[0] - tau * z).max(0.0) * w[1];
    let (x_face, y_face) = (w[1] * z, w[0] * z - tau * z * z / 2.0);
    let area = w[0] * w[1] + top + x_face / c + x_face + 2.0 * y_face;
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some(DRAFT),
        ..Default::default()
    };
    (base, side_drafted(w, angle), want, exact)
}

/// The same side drafted past π/2 by a hundred-thousandth to a tenth of it: refused. The side's
/// top, 2 or more above the pivot, then leans past upright by 3e-5 mm or more. π/2 itself is not
/// drawn: no float is π/2, and the nearest lies below it, so a kernel that builds there is within
/// the limit as given.
pub(super) fn draft_past(r: &mut Rng) -> FeatureDraw {
    let w = [r.range(3.0, 10.0), r.range(3.0, 10.0), r.range(2.0, 8.0)];
    let past = decade(r, -5.0, -1.0);
    let base = axis_box([0.0; 3], w);
    let exact = Exact {
        variant: Some(DRAFT),
        ..Default::default()
    };
    let f = side_drafted(w, FRAC_PI_2 * (1.0 + past));
    (base.clone(), f, base.into(), exact)
}

/// Two cubes of side `s` that share only the upright edge `x = y = s`, as one prism: its outline
/// passes through `(s, s)` twice, once round each square.
fn touching_cubes(s: f64) -> [[f64; 2]; 8] {
    [
        [0.0, 0.0],
        [s, 0.0],
        [s, s],
        [2.0 * s, s],
        [2.0 * s, 2.0 * s],
        [s, 2.0 * s],
        [s, s],
        [0.0, s],
    ]
}

fn blend_of(act: Act, at: Vec3, size: f64) -> Feature {
    Feature {
        act,
        points: vec![at],
        size,
        pull: None,
        radii: Vec::new(),
        matrix: None,
    }
}

fn touching_test(act: Act) -> &'static str {
    match act {
        Act::Fillet => "fillets/edge-where-the-solid-touches-itself",
        _ => "chamfers/edge-where-the-solid-touches-itself",
    }
}

/// The two touching cubes, side 6 to 10, filleted or chamfered by a tenth to a quarter of the side
/// on the far upright edge of one, at the origin: built, the prism on the outline with that
/// corner rounded or cut, 2s³ less (1 − π/4)·r²·s or r²·s/2. The solid touches itself along the
/// shared edge, and must be built there as anywhere. The fillet and the chamfer are taken in turn.
pub(super) fn touching_inside(r: &mut Rng) -> FeatureDraw {
    let s = r.range(6.0, 10.0);
    let d = s * r.range(0.1, 0.25);
    let pts = touching_cubes(s);
    let act = if r.turn(2) == 0 {
        Act::Fillet
    } else {
        Act::Chamfer
    };
    let mut sizes = [0.0; 8];
    sizes[0] = d;
    let outline = match act {
        Act::Fillet => rounded(&pts, &sizes),
        _ => chamfered(&pts, &sizes),
    };
    let prism = |lp: Vec<Seg>| Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile { loops: vec![lp] },
        height: s,
    };
    let base = prism(rounded(&pts, &[0.0; 8]));
    let want = prism(outline);
    let exact = Exact {
        variant: Some(touching_test(act)),
        ..Default::default()
    };
    let at = [0.0, 0.0, s * r.range(0.3, 0.7)];
    (base, blend_of(act, at, d), want.into(), exact)
}

/// The same solid filleted or chamfered on the edge it touches itself along: four faces meet
/// there, no two of them are the edge's faces, and every function must refuse it. The solid
/// returned unchanged is valid, so a build of any kind fails. The fillet and the chamfer are taken
/// in turn.
pub(super) fn touching_past(r: &mut Rng) -> FeatureDraw {
    let s = r.range(6.0, 10.0);
    let d = s * r.range(0.1, 0.25);
    let act = if r.turn(2) == 0 {
        Act::Fillet
    } else {
        Act::Chamfer
    };
    let base = Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![rounded(&touching_cubes(s), &[0.0; 8])],
        },
        height: s,
    };
    let exact = Exact {
        variant: Some(touching_test(act)),
        ..Default::default()
    };
    let at = [s, s, s * r.range(0.3, 0.7)];
    (base.clone(), blend_of(act, at, d), base.into(), exact)
}

const CLOSED_CHAIN: &str = "fillets/variable-radius-on-a-closed-chain";

/// A cylinder of radius 3 to 8 and height 3 to 8, and two points of its top rim, a closed chain:
/// the edge, and the point named as its start.
fn rim_and_start(r: &mut Rng) -> (Primitive, f64, f64, [Vec3; 2]) {
    let (rad, h) = (r.range(3.0, 8.0), r.range(3.0, 8.0));
    let base = Primitive::Cylinder {
        frame: Frame::at([0.0; 3]),
        radius: rad,
        height: h,
    };
    let (a, b) = (r.range(0.0, TAU), r.range(0.0, TAU));
    let on_rim = |t: f64| [rad * t.pcos(), rad * t.psin(), h];
    (base, rad, h, [on_rim(a), on_rim(b)])
}

fn variable_fillet(points: [Vec3; 2], r_from: f64, r_to: f64) -> Feature {
    Feature {
        act: Act::FilletVariable,
        points: points.to_vec(),
        size: r_from,
        pull: None,
        radii: vec![r_to],
        matrix: None,
    }
}

/// A variable fillet on a cylinder's rim, a closed chain with no end for `from` to name, its radii
/// unequal: `r_from` a twentieth to a sixth of the cylinder's radius, `r_to` 1.1 to 1.6 times it
/// or that much less, taken in turn. A closed edge has no end for the radius to change between.
/// Refused.
pub(super) fn variable_on_a_closed_chain(r: &mut Rng) -> FeatureDraw {
    let (base, rad, _, points) = rim_and_start(r);
    let r_from = rad * r.range(0.05, 0.16);
    let ratio = r.range(1.1, 1.6);
    let r_to = if r.turn(2) == 0 {
        r_from * ratio
    } else {
        r_from / ratio
    };
    let exact = Exact {
        variant: Some(CLOSED_CHAIN),
        ..Default::default()
    };
    (
        base.clone(),
        variable_fillet(points, r_from, r_to),
        base.into(),
        exact,
    )
}

/// The same with both radii equal, a twentieth to a quarter of the cylinder's radius: `fillet`'s
/// round of the rim at that radius, the cylinder's meridian with its top corner rounded and turned
/// about the axis.
pub(super) fn equal_on_a_closed_chain(r: &mut Rng) -> FeatureDraw {
    let (base, rad, h, points) = rim_and_start(r);
    let round = rad * r.range(0.05, 0.25);
    let pts = [[0.0, 0.0], [rad, 0.0], [rad, h], [0.0, h]];
    let want = Primitive::Revolve {
        frame: Frame::at([0.0; 3]),
        profile: blended(Act::Fillet, &pts, &[0.0, 0.0, round, 0.0]),
        angle: TAU,
    };
    let exact = Exact {
        variant: Some(CLOSED_CHAIN),
        ..Default::default()
    };
    (
        base,
        variable_fillet(points, round, round),
        want.into(),
        exact,
    )
}

const SLAB: &str = "constructions/slab-height-at-its-limit";

/// A slab of 4 to 6 control heights each way, 2 to 6 high, one corner's height set to `corner`.
fn slab_with_corner(r: &mut Rng, corner: f64) -> Primitive {
    let knots = |n: usize| -> Vec<f64> {
        let inner = n - 4;
        let mut k = vec![0.0; 4];
        k.extend((1..=inner).map(|i| i as f64 / (inner + 1) as f64));
        k.extend([1.0; 4]);
        k
    };
    let (nu, nv) = (
        4 + (r.next_u64() % 3) as usize,
        4 + (r.next_u64() % 3) as usize,
    );
    let mut heights: Vec<Vec<f64>> = (0..nu)
        .map(|_| (0..nv).map(|_| r.range(2.0, 6.0)).collect())
        .collect();
    let (i, j) = (
        if r.next_u64().is_multiple_of(2) {
            0
        } else {
            nu - 1
        },
        if r.next_u64().is_multiple_of(2) {
            0
        } else {
            nv - 1
        },
    );
    heights[i][j] = corner;
    Primitive::Slab {
        frame: Frame::at([0.0; 3]),
        size: [r.range(4.0, 10.0), r.range(4.0, 10.0)],
        knots_u: knots(nu),
        knots_v: knots(nv),
        heights,
    }
}

/// A slab with one corner's height a thousandth to a tenth: every height positive, so built. A
/// clamped spline surface lies within its control heights' hull, so the top stays above the floor
/// everywhere, and meets the corner's height there.
pub(super) fn slab_inside(r: &mut Rng) -> (Primitive, Primitive, Exact) {
    let low = decade(r, -3.0, -1.0);
    let a = slab_with_corner(r, low);
    let b = axis_box(
        [r.range(1.0, 3.0), r.range(1.0, 3.0), r.range(0.5, 1.5)],
        [r.range(4.0, 6.0), r.range(4.0, 6.0), 8.0],
    );
    let exact = Exact {
        variant: Some(SLAB),
        ..Default::default()
    };
    (a, b, exact)
}

/// A slab with one corner's height below 0 by a hundredth to one: refused. A height of exactly 0,
/// where the slab closes to an edge, is not drawn.
pub(super) fn slab_past(r: &mut Rng) -> Drawn {
    let low = -decade(r, -2.0, 0.0);
    let a = slab_with_corner(r, low);
    let exact = Exact {
        variant: Some(SLAB),
        ..Default::default()
    };
    (a.into(), axis_box([0.0; 3], [1.0; 3]).into(), exact)
}

/// A horn torus: a circle of radius `ρ` touching the axis, turned about it. It pinches to a point
/// at its centre, where its profile touches the axis without crossing it: a solid that touches
/// itself, which `revolve` must build, held to Pappus, 2π·ρ·πρ². The closed set has no tunnel,
/// and its interior, an open solid torus, has one; B19 takes either.
pub(super) fn horn_torus(r: &mut Rng) -> (Primitive, Primitive, Exact) {
    let rho = r.range(1.5, 5.0);
    let a = Primitive::Revolve {
        frame: Frame::along([0; 3].map(|_| r.range(-2.0, 2.0)), r.direction()),
        profile: Profile {
            loops: vec![circle([rho, 0.0], rho, true)],
        },
        angle: TAU,
    };
    let centre = a.frame().origin;
    let b = crossing(r, [0, 1, 2].map(|k| centre[k] + rho * 0.5), 2.0 * rho);
    let exact = Exact {
        betti_a_interior: Some([1, 1, 0]),
        ..Default::default()
    };
    (a, b, exact)
}

const CROSSING: &str = "constructions/rejects-self-crossing-curved-profile";
const TOUCHING_PROFILE: &str = "constructions/curved-profile-touching-itself";

/// A loop of lines and arcs, or of conic arcs or a spline, that crosses itself or another loop,
/// scaled by 1 to 4 and extruded or turned about an axis it stays clear of. Each crossing is set
/// where a test below finds it:
/// - lines from (0, 0) to (0.3, 0.4) to (0.4, 0), closed by the half circle on (0, 0)–(0.4, 0),
///   which the first line crosses 0.24 along from the shared vertex;
/// - arcs of one circle that run from 0 to 1.2π, back to 0.8π and on to 2π, so retrace;
/// - an arc of one and a quarter turns closed by its chord, so overlapping itself;
/// - the circle of radius 5 about the origin with the ellipse of semi-axes 3 and 1 about (4, 0)
///   as its hole, as four conic arcs, crossing it at x = (√117 − 1)/2;
/// - a figure-eight spline;
/// - a square with a round hole about its corner. Each, extruded and turned, is taken in turn.
pub(super) fn crossing_curved(r: &mut Rng) -> Drawn {
    let k = r.range(1.0, 4.0);
    let [shape, made] = r.turns([6, 2]);
    let loops = crossing_loops(shape as u64, k);
    let profile = Profile { loops };
    let a = if made == 0 {
        Primitive::Extrude {
            frame: Frame::along([0.0; 3], r.direction()),
            profile,
            height: k * r.range(1.0, 4.0),
        }
    } else {
        // Shifted clear of the axis: every loop lies within 6k of the origin.
        let lo = profile.bounds().0;
        Primitive::Revolve {
            frame: Frame::along([0.0; 3], r.direction()),
            profile: shifted(&profile, [k - lo[0], 0.0]),
            angle: TAU,
        }
    };
    let exact = Exact {
        variant: Some(CROSSING),
        ..Default::default()
    };
    (a.into(), axis_box([0.0; 3], [1.0; 3]).into(), exact)
}

/// The loops of `crossing_curved`'s draw `which`, scaled by `k`.
fn crossing_loops(which: u64, k: f64) -> Vec<Vec<Seg>> {
    let p = |x: f64, y: f64| [k * x, k * y];
    let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
    match which {
        0 => vec![vec![
            line(p(0.0, 0.0), p(0.3, 0.4)),
            line(p(0.3, 0.4), p(0.4, 0.0)),
            Seg::Arc {
                center: p(0.2, 0.0),
                radius: 0.2 * k,
                start: 0.0,
                sweep: PI,
            },
        ]],
        1 => {
            let arc = |start: f64, sweep: f64| Seg::Arc {
                center: [0.0; 2],
                radius: k,
                start,
                sweep,
            };
            vec![vec![
                arc(0.0, 1.2 * PI),
                arc(1.2 * PI, -0.4 * PI),
                arc(0.8 * PI, 1.2 * PI),
            ]]
        }
        2 => vec![vec![
            Seg::Arc {
                center: [0.0; 2],
                radius: k,
                start: 0.0,
                sweep: 2.5 * PI,
            },
            line(p(0.0, 1.0), p(1.0, 0.0)),
        ]],
        3 => {
            // The ellipse clockwise from (7, 0), each quarter the conic with its corner of the
            // bounding box as apex and weight cos(π/4).
            let w = FRAC_PI_4.pcos();
            let q = |a: [f64; 2], apex: [f64; 2], b: [f64; 2]| Seg::Conic {
                a: p(a[0], a[1]),
                apex: p(apex[0], apex[1]),
                b: p(b[0], b[1]),
                w,
            };
            let ellipse = vec![
                q([7.0, 0.0], [7.0, -1.0], [4.0, -1.0]),
                q([4.0, -1.0], [1.0, -1.0], [1.0, 0.0]),
                q([1.0, 0.0], [1.0, 1.0], [4.0, 1.0]),
                q([4.0, 1.0], [7.0, 1.0], [7.0, 0.0]),
            ];
            vec![circle([0.0; 2], 5.0 * k, true), ellipse]
        }
        4 => vec![vec![Seg::Spline(figure_eight(k))]],
        _ => vec![
            rounded(
                &[p(0.0, 0.0), p(4.0, 0.0), p(4.0, 4.0), p(0.0, 4.0)],
                &[0.0; 4],
            ),
            circle(p(4.0, 4.0), k, false),
        ],
    }
}

/// A periodic cubic spline whose control points sample the figure eight (2 cos t, sin 2t), scaled
/// by `k`: it is symmetric in both axes, and its loop crosses itself at the origin.
fn figure_eight(k: f64) -> Spline {
    let n = 12;
    let mut ctrl: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let t = TAU * i as f64 / n as f64;
            [2.0 * k * t.pcos(), k * (2.0 * t).psin()]
        })
        .collect();
    ctrl.extend_from_within(..3);
    Spline::new(3, (0..n + 7).map(|i| i as f64).collect(), ctrl)
}

/// `p` moved by `d`; it holds lines, arcs, conics and splines only.
fn shifted(p: &Profile, d: [f64; 2]) -> Profile {
    let m = |q: [f64; 2]| [q[0] + d[0], q[1] + d[1]];
    Profile {
        loops: p
            .loops
            .iter()
            .map(|lp| {
                lp.iter()
                    .map(|s| match s {
                        Seg::Line { a, b } => Seg::Line { a: m(*a), b: m(*b) },
                        Seg::Arc {
                            center,
                            radius,
                            start,
                            sweep,
                        } => Seg::Arc {
                            center: m(*center),
                            radius: *radius,
                            start: *start,
                            sweep: *sweep,
                        },
                        Seg::Conic { a, apex, b, w } => Seg::Conic {
                            a: m(*a),
                            apex: m(*apex),
                            b: m(*b),
                            w: *w,
                        },
                        Seg::Spline(sp) => Seg::Spline(Spline::new(
                            sp.degree,
                            sp.knots.clone(),
                            sp.ctrl.iter().map(|&q| m(q)).collect(),
                        )),
                        _ => unreachable!(
                            "the profiles drawn here hold lines, arcs, conics and splines"
                        ),
                    })
                    .collect()
            })
            .collect(),
    }
}

/// Profiles that touch but do not cross, which must be built:
/// - a 24 × 24 square with a hole of radius 6 about (6, 12), touching its left side at (0, 12),
///   area 576 − 36π;
/// - a 10 × 2 slot, lines running on into the tangent half circles at its ends, area 20 + π,
///   turned by 0.37 rad.
///
/// Each scaled by a quarter to one, extruded, or turned about an axis it stays clear of. `B0` holds
/// it to the closed forms by area and Pappus. The square's hole touches its outline at one point
/// without crossing it, which a profile may: that solid touches itself along a line or round a
/// circle, and must be built. Extruded, it has the tunnel of its closed set, or none, as its
/// interior has; B19 takes either.
pub(super) fn touching_curved(r: &mut Rng) -> (Primitive, Primitive, Exact) {
    let k = r.range(0.25, 1.0);
    let touches = r.next_u64().is_multiple_of(2);
    let profile = if touches {
        let mut p = polygon(&[
            [0.0, 0.0],
            [24.0 * k, 0.0],
            [24.0 * k, 24.0 * k],
            [0.0, 24.0 * k],
        ]);
        p.loops.push(circle([6.0 * k, 12.0 * k], 6.0 * k, false));
        p
    } else {
        let (s, c) = 0.37f64.psin_cos();
        let turn = |q: [f64; 2]| [k * (c * q[0] - s * q[1]), k * (s * q[0] + c * q[1])];
        let arc = |x: f64, start: f64| Seg::Arc {
            center: turn([x, 0.0]),
            radius: k,
            start: start + 0.37,
            sweep: PI,
        };
        Profile {
            loops: vec![vec![
                Seg::Line {
                    a: turn([0.0, -1.0]),
                    b: turn([10.0, -1.0]),
                },
                arc(10.0, -FRAC_PI_2),
                Seg::Line {
                    a: turn([10.0, 1.0]),
                    b: turn([0.0, 1.0]),
                },
                arc(0.0, FRAC_PI_2),
            ]],
        }
    };
    let centre;
    let a = if r.next_u64().is_multiple_of(2) {
        let h = r.range(2.0, 8.0);
        let (lo, hi) = profile.bounds();
        centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, h / 2.0];
        Primitive::Extrude {
            frame: Frame::at([0.0; 3]),
            profile,
            height: h,
        }
    } else {
        let (lo, hi) = profile.bounds();
        let off = 2.0 * k - lo[0];
        centre = [(lo[0] + hi[0]) / 2.0 + off, 0.0, (lo[1] + hi[1]) / 2.0];
        Primitive::Revolve {
            frame: Frame::at([0.0; 3]),
            profile: shifted(&profile, [off, 0.0]),
            angle: TAU,
        }
    };
    let size = 6.0 * k;
    let b = crossing(r, centre, size);
    let extruded = matches!(a, Primitive::Extrude { .. });
    let exact = Exact {
        variant: Some(TOUCHING_PROFILE),
        betti_a_interior: (touches && extruded).then_some([1, 0, 0]),
        ..Default::default()
    };
    (a, b, exact)
}

/// A rotation scaled by `factor`, its first row scaled again by `1 + e`: a similarity when `e` is
/// 0, and `MᵀM` then lies about `2e·factor²` from the nearest `c²I`.
fn near_similarity(m: &Rigid, factor: f64, e: f64) -> [[f64; 4]; 3] {
    [0, 1, 2].map(|i| {
        let s = factor * if i == 0 { 1.0 + e } else { 1.0 };
        [s * m.r[i][0], s * m.r[i][1], s * m.r[i][2], m.t[i]]
    })
}

/// How many transform cases sit at the limit `transform` sets.
pub const TRANSFORM_LIMITS: usize = 16;

/// A matrix off a similarity by 5e-10 to 2e-9 in one row, within the 1e-8 that `transform` takes
/// for one (built: the volume within its bound of factor³ times the solid's), or off it by 1e-7 to
/// 1e-5, further than that, where a kernel may refuse it or map the solid by it as `affine` does
/// (`true`). Alternately, from the first.
pub(super) fn transform_limit(r: &mut Rng, motion: &Rigid, i: usize) -> ([[f64; 4]; 3], bool) {
    let factor = r.range(0.5, 2.0);
    let past = i % 2 == 1;
    let e = if past {
        decade(r, -7.0, -5.0)
    } else {
        r.range(5e-10, 2e-9)
    };
    let e = if r.next_u64().is_multiple_of(2) {
        e
    } else {
        -e
    };
    (near_similarity(motion, factor, e), past)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle;

    /// Sampled volume and its allowance, as the runner's B8 has it.
    fn sampled(s: &Shape, n: usize) -> (f64, f64) {
        let b = oracle::bounds(s).unwrap();
        let pts = oracle::samples(b, n);
        let f = pts.iter().filter(|&&p| oracle::contains(s, p)).count() as f64 / n as f64;
        let v = oracle::volume(b);
        (
            f * v,
            5.0 * v * (f * (1.0 - f) / n as f64).sqrt() + 2.0 * v / n as f64,
        )
    }

    #[test]
    fn each_built_case_at_a_limit_meets_its_closed_form_by_the_suites_own_sample() {
        let mut rng = Rng::new(7);
        let draws: [fn(&mut Rng) -> FeatureDraw; 5] = [
            shell_inside,
            move_inside,
            draft_inside,
            touching_inside,
            equal_on_a_closed_chain,
        ];
        for draw in draws {
            for _ in 0..6 {
                let (_, _, want, exact) = draw(&mut rng);
                let v = match (&want, exact.result_volume) {
                    (_, Some(v)) => v,
                    (Shape::Prim(p), None) => p.volume(),
                    _ => panic!("a built case states its volume"),
                };
                let (est, allow) = sampled(&want, 200_000);
                assert!((est - v).abs() < allow, "{est} against {v} ± {allow}");
            }
        }
    }

    #[test]
    fn a_shell_s_area_and_a_draft_s_are_their_faces_added_up() {
        // The shell: a 10 × 8 × 6 box, 1 thick, has outside 2·80 + 2·6·18 − 48 = 328 and inside
        // 48 + 2·5·(8 + 6) = 188.
        let (w, t): ([f64; 3], f64) = ([10.0, 8.0, 6.0], 1.0);
        let (a, b, c) = (w[0] - 2.0 * t, w[1] - 2.0 * t, w[2] - t);
        let area =
            2.0 * w[0] * w[1] + 2.0 * w[2] * (w[0] + w[1]) - a * b + a * b + 2.0 * c * (a + b);
        assert!((area - 516.0).abs() < 1e-12);
        // A draft at 45° on a 4 × 3 × 6 box closes at z = 4: the wedge has volume 3·4²/2 = 24,
        // floor 12, slope 3·4·√2, back 12 and two triangles of 8.
        let mut rng = Rng::new(1);
        let (_, _, _, _) = draft_inside(&mut rng);
        let (w, tau, z): ([f64; 3], f64, f64) = ([4.0, 3.0, 6.0], 1.0, 4.0);
        let c = FRAC_PI_4.pcos();
        let vol = w[1] * (w[0] * z - tau * z * z / 2.0);
        let area =
            w[0] * w[1] + 0.0 + w[1] * z / c + w[1] * z + 2.0 * (w[0] * z - tau * z * z / 2.0);
        assert!((vol - 24.0).abs() < 1e-12);
        assert!((area - (12.0 + 12.0 * 2f64.sqrt() + 12.0 + 16.0)).abs() < 1e-12);
    }

    #[test]
    fn the_touching_cubes_hold_twice_a_cube_and_their_blends_take_the_corner_s_closed_form() {
        let s = 8.0;
        let outline = Profile {
            loops: vec![rounded(&touching_cubes(s), &[0.0; 8])],
        };
        assert!((outline.area() - 128.0).abs() < 1e-12);
        let mut sizes = [0.0; 8];
        sizes[0] = 1.0;
        let round = Profile {
            loops: vec![rounded(&touching_cubes(s), &sizes)],
        };
        let cut = Profile {
            loops: vec![chamfered(&touching_cubes(s), &sizes)],
        };
        assert!((round.area() * s - (1024.0 - (1.0 - FRAC_PI_4) * 8.0)).abs() < 1e-9);
        assert!((cut.area() * s - 1020.0).abs() < 1e-9);
    }

    #[test]
    fn the_touching_profiles_have_their_closed_form_areas() {
        let mut rng = Rng::new(3);
        let (mut square, mut slot) = (false, false);
        for _ in 0..40 {
            let (a, _, _) = touching_curved(&mut rng);
            let (Primitive::Extrude { profile, .. } | Primitive::Revolve { profile, .. }) = &a
            else {
                panic!("an extrusion or a revolution");
            };
            let (lo, hi) = profile.bounds();
            let k = if profile.loops.len() == 2 {
                square = true;
                (hi[0] - lo[0]) / 24.0
            } else {
                slot = true;
                // The slot's straight sides are 10k long: its outline is 2k + 2·10k.
                (profile.perimeter() / (20.0 + TAU)).max(0.0)
            };
            let want = if profile.loops.len() == 2 {
                (576.0 - 36.0 * PI) * k * k
            } else {
                (20.0 + PI) * k * k
            };
            assert!(
                (profile.area() - want).abs() < 1e-9 * want,
                "{} against {want}",
                profile.area()
            );
        }
        assert!(square && slot);
    }

    /// Whether two closed polygons' edges, or one's own edges that are not neighbours, cross.
    fn polylines_cross(polys: &[Vec<[f64; 2]>]) -> bool {
        let seg = |a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]| {
            let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
                (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
            };
            o(a, b, c) * o(a, b, d) < 0.0 && o(c, d, a) * o(c, d, b) < 0.0
        };
        let edges: Vec<(usize, usize, [f64; 2], [f64; 2])> = polys
            .iter()
            .enumerate()
            .flat_map(|(l, p)| (0..p.len()).map(move |i| (l, i, p[i], p[(i + 1) % p.len()])))
            .collect();
        edges.iter().enumerate().any(|(x, e)| {
            edges[x + 1..].iter().any(|f| {
                let near = e.0 == f.0 && {
                    let n = polys[e.0].len();
                    (e.1 + 1) % n == f.1 || (f.1 + 1) % n == e.1
                };
                !near && seg(e.2, e.3, f.2, f.3)
            })
        })
    }

    fn polygonized(lp: &[Seg]) -> Vec<[f64; 2]> {
        lp.iter()
            .flat_map(|s| (0..397).map(move |i| s.eval(i as f64 / 397.0).0))
            .collect()
    }

    #[test]
    fn each_refused_curved_profile_crosses_itself_and_each_built_one_does_not() {
        for which in 0..6 {
            let loops = crossing_loops(which, 1.7);
            let polys: Vec<_> = loops.iter().map(|l| polygonized(l)).collect();
            // The retracing arcs and the arc past a turn overlap rather than cross: their arcs,
            // all on one circle, sweep more than a whole turn between them, so run over each
            // other.
            if which == 1 || which == 2 {
                let swept: f64 = loops[0]
                    .iter()
                    .map(|s| match s {
                        Seg::Arc { center, sweep, .. } => {
                            assert_eq!(*center, [0.0; 2]);
                            sweep.abs()
                        }
                        _ => 0.0,
                    })
                    .sum();
                assert!(swept > TAU + 0.1, "draw {which} sweeps {swept}");
            } else {
                assert!(polylines_cross(&polys), "draw {which} crosses");
            }
        }
        // The first draw's crossing: the line through (0.3, 0.4) meets the circle on
        // (0, 0)–(0.4, 0) 0.24 along, at (0.144, 0.192); the ellipse meets the circle of 5 at
        // x = (√117 − 1)/2, where (x − 4)²/9 + y² = 1 and x² + y² = 25 agree.
        let x = (117f64.sqrt() - 1.0) / 2.0;
        let y2 = 25.0 - x * x;
        assert!(((x - 4.0).powi(2) / 9.0 + y2 - 1.0).abs() < 1e-12);
        let q: [f64; 2] = [0.6 * 0.24, 0.8 * 0.24];
        assert!(((q[0] - 0.2).powi(2) + q[1] * q[1] - 0.04).abs() < 1e-15);
        let mut rng = Rng::new(11);
        for _ in 0..20 {
            let (a, _, _) = touching_curved(&mut rng);
            let (Primitive::Extrude { profile, .. } | Primitive::Revolve { profile, .. }) = &a
            else {
                panic!("an extrusion or a revolution");
            };
            let polys: Vec<_> = profile.loops.iter().map(|l| polygonized(l)).collect();
            assert!(!polylines_cross(&polys));
        }
    }

    #[test]
    fn a_matrix_inside_the_limit_is_within_it_and_one_past_is_well_past() {
        // ‖MᵀM − c²I‖, Frobenius, against the nearest c² (a third of the trace), over c².
        let off = |m: &[[f64; 4]; 3]| {
            let g = |i: usize, j: usize| (0..3).map(|k| m[k][i] * m[k][j]).sum::<f64>();
            let c2 = (g(0, 0) + g(1, 1) + g(2, 2)) / 3.0;
            let f: f64 = (0..9)
                .map(|x| {
                    let (i, j) = (x / 3, x % 3);
                    let d = g(i, j) - if i == j { c2 } else { 0.0 };
                    d * d
                })
                .sum();
            f.sqrt() / c2
        };
        let mut rng = Rng::new(5);
        for i in 0..40 {
            let motion = rng.motion();
            let (m, refuse) = transform_limit(&mut rng, &motion, i);
            let o = off(&m);
            if refuse {
                assert!(o > 1e-7, "{o}");
            } else {
                assert!(o < 5e-9, "{o}");
            }
        }
    }

    #[test]
    fn the_figure_eight_crosses_at_the_origin_and_a_horn_torus_holds_two_pi_squared_rho_cubed() {
        let sp = figure_eight(1.0);
        let seg = Seg::Spline(sp);
        // Two passes through x = 0, at the same point: the origin.
        let pts: Vec<[f64; 2]> = (0..=4000).map(|i| seg.eval(i as f64 / 4000.0).0).collect();
        let at_zero: Vec<f64> = pts
            .windows(2)
            .filter(|w| w[0][0] * w[1][0] < 0.0)
            .map(|w| w[0][1])
            .collect();
        assert_eq!(at_zero.len(), 2);
        assert!(at_zero.iter().all(|y| y.abs() < 1e-2), "{at_zero:?}");
        let mut rng = Rng::new(2);
        let (a, _, _) = horn_torus(&mut rng);
        let Primitive::Revolve { profile, .. } = &a else {
            panic!()
        };
        let rho = profile.bounds().1[0] / 2.0;
        assert!((a.volume() - 2.0 * PI * PI * rho.powi(3)).abs() < 1e-9 * a.volume());
    }

    #[test]
    fn every_refused_draw_lies_a_hundred_epsilon_or_more_past_its_limit() {
        let margin = 100.0 * crate::run::TOLERANCE;
        let mut rng = Rng::new(13);
        for i in 0..400 {
            rng.at_case(i);
            // The shell's thickness past where its walls, or its floor and opening, meet.
            let (_, f, _, e) = shell_past(&mut rng);
            let w = [2.0 * f.points[0][0], 2.0 * f.points[0][1], f.points[0][2]];
            assert!(f.size - shell_limit(w) >= margin, "{f:?}");
            assert!(e.at_limit.is_none());
            // The drafted side's top, leaning past upright about the floor.
            let (_, f, _, _) = draft_past(&mut rng);
            let height = 2.0 * f.points[0][2];
            assert!((f.size - FRAC_PI_2) * height >= margin, "{f:?}");
            // The variable fillet's radii, a tenth or more apart.
            let (_, f, _, _) = variable_on_a_closed_chain(&mut rng);
            let (a, b) = (f.size, f.radii[0]);
            assert!(a.max(b) >= 1.1 * a.min(b) * (1.0 - 1e-12), "{a} and {b}");
            // The plate's fillet, past half its thickness of 6.
            let (_, f, _, e) = super::super::tight::plate_past_half_thickness(&mut rng);
            assert!(f.size - 3.0 >= margin, "{f:?}");
            assert!(e.at_limit.is_none());
            // The rim's fillet, past the cylinder's radius.
            let (base, f, _, e) = super::super::rolling::rim_past_the_radius(&mut rng);
            let Primitive::Cylinder { radius, .. } = base else {
                panic!("a cylinder");
            };
            assert!(f.size - radius >= margin, "{f:?}");
            assert!(e.at_limit.is_none());
            // The swept disc, past the bend's radius of 5.
            let (a, _, e) = super::super::bends::sweep_past_bend(&mut rng);
            let Shape::Prim(Primitive::Sweep { profile, .. }) = a else {
                panic!("a sweep");
            };
            assert!(profile.bounds().1[0] - 5.0 >= margin, "{profile:?}");
            assert!(e.at_limit.is_none());
            // The turned profile, dipping past the axis at the middle of its ends on it.
            let (a, _, e) = super::super::conics::dips_past_axis(&mut rng);
            let Shape::Prim(Primitive::Revolve { profile, .. }) = a else {
                panic!("a revolution");
            };
            assert!(profile.contains([-margin, 0.0]), "{profile:?}");
            assert!(e.at_limit.is_none());
        }
    }

    #[test]
    fn the_cases_at_a_limit_are_those_drawn_within_its_margin() {
        let mut rng = Rng::new(17);
        // A blend on the edge where the solid touches itself must be refused, and a solid that
        // touches itself at a point, a horn torus or a profile's touching loops, built: none is
        // at a limit.
        let mut seen = [0usize; 2];
        for case in 0..100 {
            rng.at_case(case);
            let (_, _, _, e) = touching_past(&mut rng);
            assert!(e.at_limit.is_none());
            let (_, _, e) = horn_torus(&mut rng);
            assert!(e.at_limit.is_none());
            assert_eq!(e.betti_a_interior, Some([1, 1, 0]));
            let (a, _, e) = touching_curved(&mut rng);
            let (Primitive::Extrude { profile, .. } | Primitive::Revolve { profile, .. }) = &a
            else {
                panic!("an extrusion or a revolution");
            };
            let touches = profile.loops.len() == 2;
            assert!(e.at_limit.is_none());
            seen[usize::from(touches)] += 1;
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
        // The plate filleted within 10·ε of half its thickness, and the rim within 10·ε of its
        // radius (10⁻⁴ of it under is clear, and 10⁻⁷ of a radius past 10), are at their limits.
        let mut seen = [0usize; 2];
        for i in 0..200 {
            rng.at_case(i / 2);
            let (_, f, _, e) = super::super::tight::plate_all_edges_at_half_thickness(&mut rng);
            let near = (f.size - 3.0).abs() <= 1e-6 * (1.0 + 1e-6);
            assert_eq!(e.at_limit.is_some(), near, "{}", f.size);
            seen[usize::from(near)] += 1;
            let (base, f, _, e) =
                super::super::rolling::rim_takes_the_whole_end(&mut rng, i % 2 == 0);
            let Primitive::Cylinder { radius, .. } = base else {
                panic!("a cylinder");
            };
            let near = radius - f.size <= 10.0 * crate::run::TOLERANCE;
            assert_eq!(e.at_limit.is_some(), near, "{} of {radius}", f.size);
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
        // Past the limit `transform` sets, the matrix is at a limit, never refused outright.
        for i in 0..8 {
            let motion = rng.motion();
            let (_, past) = transform_limit(&mut rng, &motion, i);
            assert_eq!(past, i % 2 == 1);
        }
    }
}
