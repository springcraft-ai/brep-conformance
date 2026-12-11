//! The surface-pair matrix: a tool, a solid of revolution about a line, pushed through the face of
//! a body, so that the tool's face crosses the body's in one closed edge round the line, and that
//! edge rounded or chamfered. The bodies carry a plane, a ball, a cylinder, a cone or a ring, or
//! a face swept from a loop (a spline, a conic or a Gⁿ section, extruded or turned about an axis;
//! see [`super::kinds`]); the tools a cylinder, a cone, a ball or (through a ring) a plane. The blend is the pair solver's;
//! the volume the two solids share is the suite's own quadrature in cylindrical coordinates about
//! the line, split where each line parallel to it passes the edge.

use super::kinds::Loop;
use super::pairs::{
    Blend, Join, Pair, Surf, adaptive, add, case, cross, dot, doubling, mul, norm, off_axis, sub,
    unit,
};
use super::{Drawn, Op, Primitive, Rng, rod};
use crate::model::Spline;
use crate::model::{Frame, Shape, Vec3};
use crate::portable::Portable;
use crate::profile::{Profile, Seg, gn_equal_area_w};
use std::f64::consts::PI;

const X: Vec3 = [1.0, 0.0, 0.0];
const Y: Vec3 = [0.0, 1.0, 0.0];
const Z: Vec3 = [0.0, 0.0, 1.0];

/// What the tool spans along the line, in the line's coordinate `z` from the point where it meets
/// the body's face, at distance `ρ` from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Reach {
    /// A cylinder of `radius` from `from` to `to`.
    Rod { radius: f64, from: f64, to: f64 },
    /// A cone with its apex at `apex`, opening up the line as `tan` (the tangent of its
    /// half-angle), cut off at `to`.
    Spike { tan: f64, apex: f64, to: f64 },
    /// A ball of `radius` centred at `centre`.
    Ball { radius: f64, centre: f64 },
    /// A frustum of a cone with its apex out at `apex`, narrowing up the line as `tan` (the
    /// tangent of its half-angle), from its wide end at `from` in the body to `to`.
    Frustum {
        tan: f64,
        apex: f64,
        from: f64,
        to: f64,
    },
    /// A box whose bottom face is the plane square to the line at 0, reaching to `to`: wider than
    /// all the body it holds.
    Half { to: f64 },
}

impl Reach {
    /// The stretch of the line at distance `rho` that the tool holds; empty where `lo ≥ hi`.
    fn span(&self, rho: f64) -> (f64, f64) {
        match *self {
            Reach::Rod { from, to, .. } => (from, to),
            Reach::Spike { tan, apex, to } => (apex + rho / tan, to),
            Reach::Ball { radius, centre } => {
                let h = (radius * radius - rho * rho).max(0.0).sqrt();
                (centre - h, centre + h)
            }
            Reach::Frustum {
                tan,
                apex,
                from,
                to,
            } => (from, to.min(apex - rho / tan)),
            Reach::Half { to } => (0.0, to),
        }
    }

    /// How far from the line the tool reaches, where that is past the edge; `None` for a box,
    /// whose part in the body ends at the edge.
    fn widest(&self) -> Option<f64> {
        match *self {
            Reach::Rod { radius, .. } => Some(radius),
            Reach::Spike { tan, apex, to } => Some((to - apex) * tan),
            Reach::Ball { radius, .. } => Some(radius),
            Reach::Frustum {
                tan, apex, from, ..
            } => Some((apex - from) * tan),
            Reach::Half { .. } => None,
        }
    }

    /// The tool's face in a half-plane about the line, `(ρ, z)` for `s` from 0 inside the body to
    /// 1 outside it.
    fn generator(&self, s: f64, far: f64) -> [f64; 2] {
        match *self {
            Reach::Rod { radius, from, to } => [radius, from + s * (to - from)],
            Reach::Spike { tan, apex, to } => [s * (to - apex) * tan, apex + s * (to - apex)],
            Reach::Ball { radius, centre } => {
                let (sn, co) = (PI * s).psin_cos();
                [radius * sn, centre - radius * co]
            }
            Reach::Frustum {
                tan,
                apex,
                from,
                to,
            } => {
                let z = from + s * (to - from);
                [(apex - z) * tan, z]
            }
            Reach::Half { .. } => [s * far, 0.0],
        }
    }
}

/// The volume the body bounded by `pair.a` and the tool share: in cylindrical coordinates about
/// the pair's line, `∫∫ ρ ℓ(ρ, ψ) dρ dψ`, with `ℓ` the length of the line at `(ρ, ψ)` that both
/// hold, from the tool's span and the body face's crossings. Each half-plane's integral is split
/// where its line passes the edge, and each piece is smoothed by ρ = ρ0 + (ρ1 − ρ0)(3s² − 2s³),
/// which takes the square root at a ball's rim; the half-planes by the pair's mirror.
pub(super) fn shared(pair: &Pair, reach: Reach) -> f64 {
    let table = pair.table(0.0);
    let length = |rho: f64, psi: f64| {
        let (lo, hi) = reach.span(rho);
        if hi <= lo {
            return 0.0;
        }
        let (s, c) = psi.psin_cos();
        let u = add(mul(pair.e1, c), mul(pair.e2, s));
        let p = add(add(pair.o, mul(u, rho)), mul(pair.e3, lo));
        let mut cuts = vec![0.0];
        cuts.extend(pair.a.crossings(p, pair.e3, hi - lo));
        cuts.push(hi - lo);
        // A face drawn from a loop is told by the side the line starts on, changed at each
        // crossing: one foot a line, not one a stretch.
        let first = pair.a.lp().map(|_| pair.a.dist(p) <= 0.0);
        cuts.windows(2)
            .enumerate()
            .filter(|&(i, w)| match first {
                Some(inside) => inside == (i % 2 == 0),
                None => pair.a.dist(add(p, mul(pair.e3, 0.5 * (w[0] + w[1])))) <= 0.0,
            })
            .map(|(_, w)| w[1] - w[0])
            .sum::<f64>()
    };
    let slice = |psi: f64| {
        let (c, _, _) = pair.curve(psi, 0.0, &table);
        let edge = norm(off_axis(sub(c, pair.o), pair.e3));
        let mut ends = vec![0.0];
        match reach.widest() {
            // The edge lies on a cylinder's side, to rounding.
            Some(w) if (w - edge).abs() <= 1e-9 * w => ends.push(w),
            Some(w) => ends.extend([edge, w]),
            None => ends.push(edge),
        }
        ends.windows(2)
            .map(|w| {
                let h = w[1] - w[0];
                adaptive(
                    &|s: f64| {
                        let rho = w[0] + h * s * s * (3.0 - 2.0 * s);
                        rho * length(rho, psi) * h * 6.0 * s * (1.0 - s)
                    },
                    0.0,
                    1.0,
                    0.25,
                    1e-11,
                )
            })
            .sum::<f64>()
    };
    2.0 * doubling(&slice, 0.0, PI, 1e-10)
}

/// The least radius of curvature of the edge, from its first and second derivatives at points
/// half the way round (the other half is their mirror).
fn edge_radius(pair: &Pair) -> f64 {
    let table = pair.table(0.0);
    (0..=64)
        .map(|i| {
            let (_, d1, d2) = pair.curve(PI * i as f64 / 64.0, 0.0, &table);
            norm(d1).powi(3) / norm(cross(d1, d2))
        })
        .fold(f64::INFINITY, f64::min)
}

/// A drawn placement: the pair (its line, the body's face as A and the tool's as B), the two
/// solids, what the tool spans, a point on the body's face away from the edge, and the least
/// radius of curvature of either face near the crossing.
pub(super) struct Placed {
    pub pair: Pair,
    pub body: Primitive,
    pub tool: Primitive,
    pub reach: Reach,
    pub face: Vec3,
    pub least: f64,
    /// The body's face kind and the tool's, for the tests' tally.
    #[cfg_attr(not(test), allow(dead_code))]
    pub kinds: (&'static str, &'static str),
}

/// The body, its face, where the line meets that face and its outward normal there, the axis
/// the line leans about (square to the body's plane of mirror symmetry through that point), a
/// point on the face away from the edge, and the face's least radius of curvature.
type Body = (Primitive, Surf, Vec3, Vec3, Vec3, Vec3, f64, &'static str);

fn body(r: &mut Rng, kind: u64) -> Body {
    match kind {
        0 => (
            Primitive::Box {
                frame: Frame::at([-30.0, -30.0, -20.0]),
                size: [60.0, 60.0, 20.0],
            },
            Surf::Plane { o: [0.0; 3], n: Z },
            [0.0; 3],
            Z,
            Y,
            [-20.0, 0.0, 0.0],
            f64::INFINITY,
            "plane",
        ),
        1 => {
            let radius = r.range(12.0, 18.0);
            let (s, c) = r.range(0.0, 0.6).psin_cos();
            let n = [s, 0.0, c];
            (
                Primitive::Sphere {
                    frame: Frame::at([0.0; 3]),
                    radius,
                },
                Surf::Sphere {
                    o: [0.0; 3],
                    radius,
                },
                mul(n, radius),
                n,
                Y,
                mul(n, -radius),
                radius,
                "sphere",
            )
        }
        2 => {
            let radius = r.range(10.0, 15.0);
            // Leaning along the bar, through its top line, or across it, anywhere on its top.
            let (n, lean) = if r.next_u64().is_multiple_of(2) {
                (Z, Y)
            } else {
                let (s, c) = r.range(0.0, 0.6).psin_cos();
                ([0.0, s, c], X)
            };
            (
                rod([-40.0, 0.0, 0.0], [40.0, 0.0, 0.0], radius),
                Surf::Cylinder {
                    o: [0.0; 3],
                    a: X,
                    radius,
                },
                mul(n, radius),
                n,
                lean,
                [30.0, 0.0, radius],
                radius,
                "cylinder",
            )
        }
        3 => {
            let half = r.range(0.35, 0.6);
            let height = 50.0;
            let tan = half.ptan();
            let z = r.range(15.0, 25.0);
            let rho = (height - z) * tan;
            let (s, c) = half.psin_cos();
            (
                Primitive::Cone {
                    frame: Frame::at([0.0; 3]),
                    bottom: height * tan,
                    top: 0.0,
                    height,
                },
                Surf::Cone {
                    o: [0.0, 0.0, height],
                    a: [0.0, 0.0, -1.0],
                    half,
                },
                [rho, 0.0, z],
                [c, 0.0, s],
                Y,
                [-rho, 0.0, z],
                rho / c,
                "cone",
            )
        }
        5..=10 => swept_body(r, kind),
        _ => {
            let (major, minor) = (r.range(14.0, 18.0), r.range(6.0, 8.0));
            let (s, c) = r.range(-0.5, 0.5).psin_cos();
            (
                Primitive::Torus {
                    frame: Frame::at([0.0; 3]),
                    major,
                    minor,
                },
                Surf::Torus {
                    o: [0.0; 3],
                    a: Z,
                    major,
                    minor,
                },
                [major + minor * c, 0.0, minor * s],
                [c, 0.0, s],
                Y,
                [-(major + minor), 0.0, 0.0],
                minor,
                "torus",
            )
        }
    }
}

/// A loop for a swept body: a periodic uniform quintic B-spline of 8 to 12 control points round the
/// circle of `radius` about `centre`, each out or in by up to 0.12 of it (6 to 8 by 0.06 for a
/// radius under 10); or the arc of a
/// conic or Gⁿ section from `(u0, −c)` to `(u0, c)` bulging toward +x to the apex `(u0 + k, 0)`,
/// its legs carried on straight past both ends by `leg` and closed across. Counter-clockwise,
/// with the piece and the parameter range the crossing is drawn from.
fn swept_loop(
    r: &mut Rng,
    shape: u64,
    centre: [f64; 2],
    radius: f64,
) -> (Profile, usize, [f64; 2]) {
    match shape {
        0 => {
            // A small loop, a revolution's, on fewer points moved less, so it bends gently.
            let (n, wobble) = if radius < 10.0 {
                (6 + (r.next_u64() % 3) as usize, 0.06)
            } else {
                (8 + (r.next_u64() % 5) as usize, 0.12)
            };
            let mut ctrl: Vec<[f64; 2]> = (0..n)
                .map(|i| {
                    let (s, c) = (2.0 * PI * i as f64 / n as f64).psin_cos();
                    let rr = radius * r.range(1.0 - wobble, 1.0 + wobble);
                    [centre[0] + rr * c, centre[1] + rr * s]
                })
                .collect();
            ctrl.extend_from_within(..5);
            let piece = (r.next_u64() % n as u64) as usize;
            let outline = Spline::new(5, (0..n + 11).map(|k| k as f64).collect(), ctrl);
            (
                Profile {
                    loops: vec![vec![Seg::Spline(outline)]],
                },
                piece,
                [0.0, 1.0],
            )
        }
        _ => {
            let (u0, c, k, leg) = (centre[0], 14.0, r.range(7.0, 9.0), 20.0);
            let (a, apex, b) = ([u0, -c], [u0 + k, 0.0], [u0, c]);
            let past = |p: [f64; 2]| {
                let d = [p[0] - apex[0], p[1] - apex[1]];
                let l = d[0].hypot(d[1]);
                [p[0] + leg * d[0] / l, p[1] + leg * d[1] / l]
            };
            let arc = if shape == 1 {
                Seg::Conic {
                    a,
                    apex,
                    b,
                    w: r.range(0.5, 1.6),
                }
            } else {
                let order = 2 + (r.next_u64() % 2) as u32;
                let alpha = 2.0 * c.patan2(k);
                Seg::Gn {
                    a,
                    apex,
                    b,
                    order,
                    w: gn_equal_area_w(order, alpha),
                }
            };
            let (a2, b2) = (past(a), past(b));
            (
                Profile {
                    loops: vec![vec![
                        arc,
                        Seg::Line { a: b, b: b2 },
                        Seg::Line { a: b2, b: a2 },
                        Seg::Line { a: a2, b: a },
                    ]],
                },
                0,
                [0.35, 0.65],
            )
        }
    }
}

/// The least radius of curvature of the loop within `near` of `q`, and (turned about the drawing's
/// y axis) of the parallels there, `x / |n_x|`.
fn loop_least(lp: &Loop, q: [f64; 2], near: f64, turned: bool) -> f64 {
    let mut least = f64::INFINITY;
    for i in 0..lp.len() {
        for k in 0..=64 {
            let [c, d1, d2] = lp.eval(i, k as f64 / 64.0);
            if (c[0] - q[0]).hypot(c[1] - q[1]) > near {
                continue;
            }
            let speed = d1[0].hypot(d1[1]);
            let bend = (d1[0] * d2[1] - d1[1] * d2[0]).abs() / speed.powi(3);
            least = least.min(1.0 / bend);
            if turned {
                least = least.min(c[0] * speed / d1[1].abs());
            }
        }
    }
    least
}

/// An extrusion (kinds 5 to 7) or a revolution (8 to 10) of a spline, conic or Gⁿ loop: the
/// extrusion 60 long along y about the plane y = 0, its loop drawn in x and z; the revolution a
/// whole turn about z. Both are their own mirror images across y = 0, where the crossing is drawn,
/// on the loop where its radius of curvature within 10 of the crossing is 9 or more (for a
/// revolution's small loop, within 6 and 5 or more).
fn swept_body(r: &mut Rng, kind: u64) -> Body {
    let turned = kind >= 8;
    let shape = (kind - 5) % 3;
    let (centre, radius) = if turned {
        ([r.range(18.0, 22.0), 0.0], r.range(7.0, 8.0))
    } else {
        ([0.0, 0.0], r.range(14.0, 18.0))
    };
    let (profile, first, span) = swept_loop(r, shape, centre, radius);
    let lp = Loop::of(&profile);
    let t = r.range(span[0], span[1]);
    // The tube's loop is small: it is judged nearer the crossing, and may bend harder.
    let (near, gentle) = if turned { (6.0, 5.0) } else { (10.0, 9.0) };
    // The first piece from the drawn one on whose point the loop bends gently enough.
    let (q, least) = (0..lp.len())
        .map(|k| lp.eval((first + k) % lp.len(), t)[0])
        .map(|q| (q, loop_least(&lp, q, near, turned)))
        .find(|&(_, least)| least >= gentle)
        .expect("a stretch of the loop that bends gently");
    let nd = lp.foot(q).normal;
    let (p, n) = ([q[0], 0.0, q[1]], [nd[0], 0.0, nd[1]]);
    let names = ["extruded spline", "extruded conic", "extruded gn"];
    let turned_names = ["revolved spline", "revolved conic", "revolved gn"];
    if turned {
        (
            Primitive::Revolve {
                frame: Frame::at([0.0; 3]),
                profile,
                angle: 2.0 * PI,
            },
            Surf::Turned {
                o: [0.0; 3],
                z: Z,
                lp,
            },
            p,
            n,
            Y,
            [0.0, q[0], q[1]],
            least,
            turned_names[shape as usize],
        )
    } else {
        let origin = [0.0, 30.0, 0.0];
        (
            Primitive::Extrude {
                frame: Frame {
                    origin,
                    x: X,
                    y: Z,
                    z: [0.0, -1.0, 0.0],
                },
                profile,
                height: 60.0,
            },
            Surf::Prism {
                o: origin,
                x: X,
                y: Z,
                lp,
            },
            p,
            n,
            Y,
            [q[0], 20.0, q[1]],
            least,
            names[shape as usize],
        )
    }
}

/// Draws a tool for a body of the given kind, one of 11, the first [`ANALYTIC_BODIES`] analytic and
/// the rest swept from a loop, and places the tool through the body's face along a line leaning
/// up to 0.3 rad from the face's normal: the tool's face then crosses the body's at 30° or more
/// all the way round, and the tool's inner end lies deep in the body and its outer end well out.
fn place_kind(r: &mut Rng, kind: u64) -> Placed {
    let (body, a, p, n, lean, face, least_body, body_kind) = body(r, kind);
    // Through a ring, the tool may also be a box cutting off the tube's outer part.
    let tools = if kind == 4 { 4 } else { 3 };
    let tool = r.next_u64() % tools;
    if tool == 3 {
        return half_through_a_ring(r, body, a, face);
    }
    let beta = r.range(-0.3, 0.3);
    let (sb, cb) = beta.psin_cos();
    let e3 = add(mul(n, cb), mul(cross(lean, n), sb));
    let e1 = unit(cross(lean, e3));
    let at = |z: f64| add(p, mul(e3, z));
    let narrow = kind == 4 || kind >= 5;
    let (tool, b, reach, least_tool, tool_kind) = match tool {
        0 => {
            let radius = if narrow {
                r.range(2.5, 3.0)
            } else {
                r.range(2.5, 3.5)
            };
            let (from, to) = (-7.0, 7.0);
            (
                rod(at(from), at(to), radius),
                Surf::Cylinder {
                    o: p,
                    a: e3,
                    radius,
                },
                Reach::Rod { radius, from, to },
                radius,
                "cylinder",
            )
        }
        1 => {
            let half = r.range(0.4, 0.5);
            let tan = half.ptan();
            let apex = -r.range(2.5, 3.0) / tan;
            let to = 6.0;
            (
                Primitive::Cone {
                    frame: Frame::along(at(to), mul(e3, -1.0)),
                    bottom: (to - apex) * tan,
                    top: 0.0,
                    height: to - apex,
                },
                Surf::Cone {
                    o: at(apex),
                    a: e3,
                    half,
                },
                Reach::Spike { tan, apex, to },
                -apex * tan,
                "cone",
            )
        }
        _ => {
            let radius = if narrow {
                r.range(3.5, 4.0)
            } else {
                r.range(3.5, 4.5)
            };
            let centre = radius * r.range(-0.5, 0.5);
            (
                Primitive::Sphere {
                    frame: Frame::at(at(centre)),
                    radius,
                },
                Surf::Sphere {
                    o: at(centre),
                    radius,
                },
                Reach::Ball { radius, centre },
                radius,
                "sphere",
            )
        }
    };
    let pair = Pair {
        a,
        b,
        join: Join::Union,
        o: p,
        e1,
        e2: lean,
        e3,
        start: start(&a, p, e1, e3, reach),
        mirror: true,
    };
    Placed {
        pair,
        body,
        tool,
        reach,
        face,
        least: least_body.min(least_tool),
        kinds: (body_kind, tool_kind),
    }
}

/// Where the edge crosses the half-plane at angle 0: along the tool's face from inside the body
/// to outside it, by Brent's method.
fn start(a: &Surf, o: Vec3, e1: Vec3, e3: Vec3, reach: Reach) -> [f64; 2] {
    let far = 40.0;
    let at = |s: f64| {
        let [rho, z] = reach.generator(s, far);
        add(add(o, mul(e1, rho)), mul(e3, z))
    };
    let s = crate::swept::brent(|s| a.dist(at(s)), 0.0, 1.0, 1e-15)
        .expect("the tool's face leaves the body");
    reach.generator(s, far)
}

/// A box whose bottom face, the plane x = c, cuts the outer part of a ring's tube: for c past
/// the ring's major radius the tube's slice there is one convex region, and the plane meets the
/// tube at 35° or more round it while c stays within 0.3 of the tube's radius of it; c is 0.2 of
/// that radius past it or more.
fn half_through_a_ring(r: &mut Rng, body: Primitive, a: Surf, face: Vec3) -> Placed {
    let Primitive::Torus { major, minor, .. } = body else {
        unreachable!("a box cuts only a ring");
    };
    let c = major + minor * r.range(0.2, 0.3);
    let wide = major + minor + 2.0;
    let o = [c, 0.0, 0.0];
    let e1 = cross(Y, X);
    let reach = Reach::Half { to: wide };
    let pair = Pair {
        a,
        b: Surf::Plane {
            o,
            n: [-1.0, 0.0, 0.0],
        },
        join: Join::Union,
        o,
        e1,
        e2: Y,
        e3: X,
        start: start(&a, o, e1, X, reach),
        mirror: true,
    };
    Placed {
        pair,
        body,
        tool: Primitive::Box {
            frame: Frame::at([c, -wide, -wide]),
            size: [wide, 2.0 * wide, 2.0 * wide],
        },
        reach,
        face,
        // The blend stays within a quarter of c less the major radius of the plane, so its
        // contact on the tube stays on the tube's outer half, which is a graph over the plane.
        least: minor.min(c - major),
        kinds: ("torus", "plane"),
    }
}

/// The result's area: the body's and (united) the tool's, less the body's face inside the blend's
/// contact on it and the tool's face from its contact into the body (added, for a cut, as the
/// hole's wall), by [`faces`], plus the blend's face.
pub(super) fn result_area(placed: &Placed, blend: Blend) -> f64 {
    let pair = &placed.pair;
    let union = pair.join == Join::Union;
    let cap = match placed.reach {
        Reach::Rod { radius, .. } => PI * radius * radius,
        Reach::Frustum {
            tan, apex, from, ..
        } => PI * ((apex - from) * tan).powi(2),
        _ => 0.0,
    };
    let (tool, wall) = if union {
        (placed.tool.area(), -1.0)
    } else {
        (0.0, 1.0)
    };
    placed.body.area() + tool + wall * cap + faces(placed, blend) + pair.blend_area(blend)
}

/// Less the body's face inside the blend's contact on it, and less (united) or plus (cut) the
/// tool's side from its contact to its inner end. In half-plane ψ about the line with the contact
/// at distance ρ, the body's face inside it is `∫ ρ′/|n·e3| dρ′` from 0 to ρ, the face a graph
/// over the plane square to the line; the tool's side in closed form. Both are integrated round
/// the line through ψ(t), the contact's half-plane as the blend's curve runs on. A round of
/// radius 0 gives the faces inside the edge itself.
pub(super) fn faces(placed: &Placed, blend: Blend) -> f64 {
    let pair = &placed.pair;
    let union = pair.join == Join::Union;
    let table = pair.blend_table(blend);
    let polar = |p: Vec3, v: Vec3| {
        let d = sub(p, pair.o);
        let (x, y) = (dot(d, pair.e1), dot(d, pair.e2));
        let (vx, vy) = (dot(v, pair.e1), dot(v, pair.e2));
        let rr = x * x + y * y;
        (
            rr.sqrt(),
            y.patan2(x),
            (x * vy - y * vx) / rr,
            dot(d, pair.e3),
        )
    };
    // The body's face at (ρ, ψ), where its line leaves the body nearest the plane through the
    // line's foot, and the stretch of face per unit of its shadow there.
    let stretch = |rho: f64, psi: f64| {
        let (s, c) = psi.psin_cos();
        let u = add(mul(pair.e1, c), mul(pair.e2, s));
        let below = 20.0;
        let p = add(add(pair.o, mul(u, rho)), mul(pair.e3, -below));
        let (_, n) = pair
            .a
            .hits(p, pair.e3, 2.0 * below)
            .into_iter()
            .map(|(t, n)| ((t - below).abs(), dot(n, pair.e3)))
            .filter(|&(_, n)| n > 0.0)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .expect("the body's face crosses each line through the contact");
        1.0 / n
    };
    let inside =
        |rho: f64, psi: f64| adaptive(&|x: f64| x * stretch(x, psi), 0.0, rho, rho / 4.0, 1e-12);
    let tool = |rho: f64, z: f64| match placed.reach {
        Reach::Rod { radius, from, .. } => radius * (z - from),
        Reach::Spike { tan, apex, .. } => {
            let l2 = rho * rho + (z - apex) * (z - apex);
            0.5 * l2 * tan / (1.0 + tan * tan).sqrt()
        }
        Reach::Ball { radius, centre } => radius * (radius + z - centre),
        Reach::Frustum {
            tan, apex, from, ..
        } => {
            // From the wide end to the contact: the slant lengths from the apex, squared, differ
            // by (1 + tan²) times the heights' squares.
            let slant2 = 1.0 + tan * tan;
            let both = (apex - from).powi(2) - (apex - z).powi(2);
            0.5 * both * slant2 * tan / slant2.sqrt()
        }
        Reach::Half { .. } => 0.5 * rho * rho,
    };
    let wall = if union { -1.0 } else { 1.0 };
    let g = |t: f64| {
        let ([pa, pb], [va, vb]) = pair.contacts_moving(blend, t, &table);
        let (ra, psa, da, _) = polar(pa, va);
        let (rb, _, db, zb) = polar(pb, vb);
        -inside(ra, psa) * da + wall * tool(rb, zb) * db
    };
    // To 10⁻¹⁰ of the body's area per unit of the range: above the rounding of the contacts'
    // derivatives, and far below the suite's tolerance.
    let density = 1e-10 * placed.body.area().min(1e6) / PI;
    2.0 * doubling(&g, 0.0, PI, density)
}

/// The bodies [`place_kind`] draws whose faces are analytic, the first of its kinds.
const ANALYTIC_BODIES: usize = 5;

/// `fillets/surface-pair-matrix`: a placement from [`place_kind`], united (the edge concave) or the
/// tool cut from the body (convex), rounded by r, chamfered by r, or chamfered r along the body
/// and r/2 along the tool, with r from 0.6 to 1 of a quarter of the least radius of curvature of
/// both faces near the crossing and of the edge, and at most 1; on a face swept from a loop,
/// rounded only. Judged by the truth; the volume by the tube formula, the base's by [`shared`],
/// and the area by [`result_area`]. A round takes every body in turn, and a chamfer, under
/// `chamfers/surface-pair-matrix`, every analytic one with its one distance and two.
pub(super) fn surface_pair_matrix(r: &mut Rng, fillet: bool) -> Drawn {
    let [kind, cut] = if fillet {
        [r.turn(11), 0]
    } else {
        r.turns([ANALYTIC_BODIES, 2])
    };
    let mut placed = place_kind(r, kind as u64);
    let union = r.next_u64().is_multiple_of(2);
    placed.pair.join = if union { Join::Union } else { Join::Difference };
    let quarter = 0.25 * placed.least.min(edge_radius(&placed.pair));
    let size = (quarter * r.range(0.6, 1.0)).min(1.0);
    // A chamfer on a loop face is left for later: its section's cuts, where a ray from the
    // chamfer's edge grazes the face, are not yet found steadily enough for the quadrature.
    let looped = placed.pair.a.lp().is_some() || placed.pair.b.lp().is_some();
    assert!(fillet || !looped, "a chamfer on an analytic body");
    let blend = match (fillet, cut) {
        (true, _) => Blend::Round(size),
        (false, 0) => Blend::Chamfer(size, size),
        _ => Blend::Chamfer(size, 0.5 * size),
    };
    let t = r.range(0.0, 2.0 * PI);
    let shared = shared(&placed.pair, placed.reach);
    let (vb, vt) = (placed.body.volume(), placed.tool.volume());
    let (base, base_volume) = if union {
        (
            Shape::bool(Op::Union, placed.body.clone(), placed.tool.clone()),
            vb + vt - shared,
        )
    } else {
        (
            Shape::bool(Op::Difference, placed.body.clone(), placed.tool.clone()),
            vb - shared,
        )
    };
    let mut drawn = case(
        &placed.pair,
        base,
        base_volume,
        blend,
        t,
        placed.face,
        if fillet {
            "fillets/surface-pair-matrix"
        } else {
            "chamfers/surface-pair-matrix"
        },
    );
    drawn.2.result_area = Some(result_area(&placed, blend));
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rod of radius ρ standing square on a plane, or bored into it: the round's section is the
    /// square corner less the quarter disc, r²(1 − π/4), its centroid r(10 − 3π)/(12 − 3π) out
    /// from the corner; the chamfer's the triangle d²/2, its centroid d/3 out. Pappus turns each.
    #[test]
    fn a_rod_on_a_plane_blends_as_pappus_says() {
        let (rho, r) = (3.0f64, 0.7f64);
        for join in [Join::Union, Join::Difference] {
            let pair = Pair {
                a: Surf::Plane { o: [0.0; 3], n: Z },
                b: Surf::Cylinder {
                    o: [0.0; 3],
                    a: Z,
                    radius: rho,
                },
                join,
                o: [0.0; 3],
                e1: X,
                e2: Y,
                e3: Z,
                start: [rho, 0.0],
                mirror: true,
            };
            let bar = r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
            let want = 2.0 * PI * (rho + bar) * r * r * (1.0 - PI / 4.0);
            let v = pair.round_volume(r, 3.0 * r);
            assert!(
                (v - want).abs() < 1e-9 * want,
                "{join:?}: {v} against {want}"
            );
            let want = PI * r * r * (rho + r / 3.0);
            let v = pair.chamfer_volume(r, r);
            assert!(
                (v - want).abs() < 1e-9 * want,
                "{join:?}: {v} against {want}"
            );
        }
    }

    /// The shared volume by the quadrature, against closed forms: a rod leaning through a plane
    /// (its part below is a slanted cylinder, πρ²·7), a ball through a plane (the cap below,
    /// πh²(3R − h)/3), a cone's tip through a plane (πρ²h/3 with ρ = h tan α), and a rod square
    /// into a ball (the ball's cap over the rod's foot from its height down to the rod's end).
    #[test]
    fn the_shared_volume_meets_closed_forms() {
        let lean = 0.25f64;
        let (s, c) = lean.psin_cos();
        let e3 = [s, 0.0, c];
        let e1 = unit(cross(Y, e3));
        let plane = Surf::Plane { o: [0.0; 3], n: Z };
        let pair = |b: Surf, reach: Reach| Pair {
            a: plane,
            b,
            join: Join::Union,
            o: [0.0; 3],
            e1,
            e2: Y,
            e3,
            start: start(&plane, [0.0; 3], e1, e3, reach),
            mirror: true,
        };
        let rho = 3.0;
        let reach = Reach::Rod {
            radius: rho,
            from: -7.0,
            to: 7.0,
        };
        let v = shared(
            &pair(
                Surf::Cylinder {
                    o: [0.0; 3],
                    a: e3,
                    radius: rho,
                },
                reach,
            ),
            reach,
        );
        // Below the plane, each line parallel to the axis runs from its end at z = −7 to the
        // plane: the mean height over the rod's foot is 7, so the volume is the foot times 7.
        let want = PI * rho * rho * 7.0;
        assert!((v - want).abs() < 1e-9 * want, "rod: {v} against {want}");
        let (big, h) = (4.0, 2.5);
        // The ball's centre on the axis, R − h above the plane, so the cap below is h deep.
        let reach = Reach::Ball {
            radius: big,
            centre: (big - h) / c,
        };
        let centre = mul(e3, (big - h) / c);
        let v = shared(
            &pair(
                Surf::Sphere {
                    o: centre,
                    radius: big,
                },
                reach,
            ),
            reach,
        );
        let want = PI * h * h * (3.0 * big - h) / 3.0;
        assert!((v - want).abs() < 1e-9 * want, "ball: {v} against {want}");
        // A cone square to the plane, its apex 5 below it.
        let half = 0.45f64;
        let tan = half.ptan();
        let reach = Reach::Spike {
            tan,
            apex: -5.0,
            to: 6.0,
        };
        let square = Pair {
            a: plane,
            b: Surf::Cone {
                o: [0.0, 0.0, -5.0],
                a: Z,
                half,
            },
            join: Join::Union,
            o: [0.0; 3],
            e1: X,
            e2: Y,
            e3: Z,
            start: start(&plane, [0.0; 3], X, Z, reach),
            mirror: true,
        };
        let v = shared(&square, reach);
        let want = PI * (5.0 * tan).powi(2) * 5.0 / 3.0;
        assert!((v - want).abs() < 1e-9 * want, "cone: {v} against {want}");
        // A rod of radius 3 down the axis into a ball of radius 12 to 7 below its top.
        let (big, rho) = (12.0f64, 3.0f64);
        let ball = Surf::Sphere {
            o: [0.0; 3],
            radius: big,
        };
        let reach = Reach::Rod {
            radius: rho,
            from: -7.0,
            to: 7.0,
        };
        let top = Pair {
            a: ball,
            b: Surf::Cylinder {
                o: [0.0, 0.0, big],
                a: Z,
                radius: rho,
            },
            join: Join::Union,
            o: [0.0, 0.0, big],
            e1: X,
            e2: Y,
            e3: Z,
            start: start(&ball, [0.0, 0.0, big], X, Z, reach),
            mirror: true,
        };
        let v = shared(&top, reach);
        // ∫ 2πρ (√(R² − ρ²) − (R − 7)) dρ over [0, 3].
        let k = big * big - rho * rho;
        let want = 2.0 * PI * ((big.powi(3) - k.powf(1.5)) / 3.0 - (big - 7.0) * rho * rho / 2.0);
        assert!(
            (v - want).abs() < 1e-9 * want,
            "rod in ball: {v} against {want}"
        );
    }

    /// A rod of radius ρ square into a ball of radius R on its axis, rounded by r: the ball's
    /// centre lies R ± r from the ball's and ρ + r from the axis, the contacts on the ball's
    /// radius and square to the rod, so the ball keeps a cap, the rod a band, and the round is an
    /// arc turned about the axis (Pappus); and a rod square on a plane chamfered d and d2.
    #[test]
    fn the_result_area_meets_closed_forms() {
        let (big, rho, r) = (12.0f64, 3.0f64, 0.7f64);
        let top = [0.0, 0.0, big];
        let (from, to) = (-7.0, 7.0);
        for union in [true, false] {
            let up = if union { 1.0 } else { -1.0 };
            let ball = Surf::Sphere {
                o: [0.0; 3],
                radius: big,
            };
            let reach = Reach::Rod {
                radius: rho,
                from,
                to,
            };
            let placed = Placed {
                pair: Pair {
                    a: ball,
                    b: Surf::Cylinder {
                        o: top,
                        a: Z,
                        radius: rho,
                    },
                    join: if union { Join::Union } else { Join::Difference },
                    o: top,
                    e1: X,
                    e2: Y,
                    e3: Z,
                    start: start(&ball, top, X, Z, reach),
                    mirror: true,
                },
                body: Primitive::Sphere {
                    frame: Frame::at([0.0; 3]),
                    radius: big,
                },
                tool: rod([0.0, 0.0, big + from], [0.0, 0.0, big + to], rho),
                reach,
                face: [0.0, 0.0, -big],
                least: rho,
                kinds: ("sphere", "cylinder"),
            };
            let (rc, far) = (rho + r, big + up * r);
            let zc = (far * far - rc * rc).sqrt();
            let za = zc * big / far;
            let da = [-up * rc / far, 0.0, -up * zc / far];
            let db = [-1.0, 0.0, 0.0];
            let theta = dot(da, db).acos();
            let bisector = unit(add(da, db));
            let arc_rho = rc + r * (theta / 2.0).sin() / (theta / 2.0) * bisector[0];
            let round = 2.0 * PI * arc_rho * r * theta;
            let cap = 2.0 * PI * big * (big - za);
            let band = 2.0 * PI * rho * (zc - (big + from)) + PI * rho * rho;
            let rod_area = 2.0 * PI * rho * (to - from) + 2.0 * PI * rho * rho;
            let want = if union {
                4.0 * PI * big * big + rod_area - cap - band + round
            } else {
                4.0 * PI * big * big - cap + band + round
            };
            let got = result_area(&placed, Blend::Round(r));
            assert!(
                (got - want).abs() < 1e-9 * want,
                "{union}: {got} against {want}"
            );
        }
        // A sharp edge: the ball's cap over the rod and the rod's side from z = 0 up to the edge.
        let ball = Surf::Sphere {
            o: [0.0; 3],
            radius: big,
        };
        let reach = Reach::Rod {
            radius: rho,
            from: 0.0,
            to: 0.0,
        };
        for union in [true, false] {
            let placed = Placed {
                pair: Pair {
                    a: ball,
                    b: Surf::Cylinder {
                        o: [0.0; 3],
                        a: Z,
                        radius: rho,
                    },
                    join: if union { Join::Union } else { Join::Difference },
                    o: [0.0; 3],
                    e1: X,
                    e2: Y,
                    e3: Z,
                    start: [rho, (big * big - rho * rho).sqrt()],
                    mirror: true,
                },
                body: Primitive::Sphere {
                    frame: Frame::at([0.0; 3]),
                    radius: big,
                },
                tool: rod([0.0, 0.0, -14.0], [0.0, 0.0, 14.0], rho),
                reach,
                face: [0.0, 0.0, -big],
                least: rho,
                kinds: ("sphere", "cylinder"),
            };
            let ze = (big * big - rho * rho).sqrt();
            let wall = if union { -1.0 } else { 1.0 };
            let want = -2.0 * PI * big * (big - ze) + wall * 2.0 * PI * rho * ze;
            let got = faces(&placed, Blend::Round(0.0));
            assert!(
                (got - want).abs() < 1e-9 * want.abs(),
                "{union}: {got} against {want}"
            );
        }
        let (d, d2) = (0.8f64, 0.5f64);
        let plane = Surf::Plane { o: [0.0; 3], n: Z };
        let reach = Reach::Rod {
            radius: rho,
            from,
            to,
        };
        let body = Primitive::Box {
            frame: Frame::at([-30.0, -30.0, -20.0]),
            size: [60.0, 60.0, 20.0],
        };
        let tool = rod([0.0, 0.0, from], [0.0, 0.0, to], rho);
        for union in [true, false] {
            let placed = Placed {
                pair: Pair {
                    a: plane,
                    b: Surf::Cylinder {
                        o: [0.0; 3],
                        a: Z,
                        radius: rho,
                    },
                    join: if union { Join::Union } else { Join::Difference },
                    o: [0.0; 3],
                    e1: X,
                    e2: Y,
                    e3: Z,
                    start: [rho, 0.0],
                    mirror: true,
                },
                body: body.clone(),
                tool: tool.clone(),
                reach,
                face: [-20.0, 0.0, 0.0],
                least: rho,
                kinds: ("plane", "cylinder"),
            };
            let up = if union { 1.0 } else { -1.0 };
            let disc = PI * (rho + d) * (rho + d);
            let band = 2.0 * PI * rho * (up * d2 - from) + PI * rho * rho;
            let cone = PI * (2.0 * rho + d) * d.hypot(d2);
            let want = if union {
                body.area() + tool.area() - disc - band + cone
            } else {
                body.area() - disc + band + cone
            };
            let got = result_area(&placed, Blend::Chamfer(d, d2));
            assert!(
                (got - want).abs() < 1e-9 * want,
                "{union}: {got} against {want}"
            );
        }
    }

    /// The first draws of the family, each under a second or so in a debug build, and a sample of
    /// each kind pair.
    #[test]
    fn the_matrix_draws_every_kind() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..32 {
            let mut r = Rng::new(seed);
            r.at_case(seed as usize / 2);
            let kinds = place_kind(&mut Rng::new(seed), seed % 11).kinds;
            seen.insert(kinds);
            let started = std::time::Instant::now();
            let (_, _, exact) = surface_pair_matrix(&mut r, seed % 2 == 0);
            let took = started.elapsed();
            eprintln!("{kinds:?}: {:.6} in {took:?}", exact.result_volume.unwrap());
        }
        eprintln!("{seen:?}");
        assert!(seen.len() >= 10, "{seen:?}");
    }

    /// Each swept kind with each tool, united and cut, with its volume and area, each in about a
    /// second or less in a debug build.
    #[test]
    fn the_swept_kinds_draw() {
        for kind in 5..11 {
            for seed in 0..3 {
                let started = std::time::Instant::now();
                let mut r = Rng::new(seed);
                let mut placed = place_kind(&mut r, kind);
                let union = seed % 2 == 0;
                placed.pair.join = if union { Join::Union } else { Join::Difference };
                let blend = Blend::Round(0.8);
                let v = placed.pair.round_volume(0.8, 2.4);
                let s = shared(&placed.pair, placed.reach);
                let a = result_area(&placed, blend);
                eprintln!(
                    "{:?} {union}: blend {v:.6} shared {s:.6} area {a:.6} least {:.3} in {:?}",
                    placed.kinds,
                    placed.least,
                    started.elapsed()
                );
                assert!(v > 0.0 && s > 0.0 && a > 0.0);
            }
        }
    }
}
