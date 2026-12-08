//! The volume and area of the obround vane's round and chamfer on the crown of
//! [`super::posts::vane_on_a_crown`], to rounding.
//!
//! Either blend fills the ring `F` between the vane's wall, the crown and the blend's own surface,
//! which closes on itself round the vane. Its volume is the divergence theorem with the field
//! `(0, 0, z)`, whose divergence is 1: `V = ∮ z n_z dA` over `F`'s boundary. The wall is upright,
//! so it adds nothing; the crown between the edge and the blend's contacts adds `−∫∫ Z dA` over its
//! plan, in the coordinates of the segments from the edge to the crown's contact; the blend's
//! surface adds its own flux. For the round that surface is the canal surface of the ball along its centre's
//! path, whose element (do Carmo, §2-8; see [`crate::swept::round_area`]) is a trigonometric
//! polynomial in the ball's angle, so its flux is in closed form at each place along the path.
//! For the chamfer it is ruled, the chord between the two contacts in each plane square to the
//! edge, and its flux is a quadratic in the chord's parameter. What is left is one integral along
//! the vane's outline, split where the outline or a contact passes from a straight run to a half
//! circle. The areas are the disc's less the crown inside the contact curve, plus the wall above
//! it, the vane's top and the blend's own surface.

use super::posts::{CROWN, crown_centre, obround};
use crate::portable::Portable;
use crate::swept::{brent, integrate, integrate2};
use std::f64::consts::PI;

type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}

/// `x` with rows `r` and right side `b`, by Cramer's rule.
fn solve3(r: [V; 3], b: V) -> V {
    let det = dot(r[0], cross(r[1], r[2]));
    let x = add(
        add(
            scale(cross(r[1], r[2]), b[0]),
            scale(cross(r[2], r[0]), b[1]),
        ),
        scale(cross(r[0], r[1]), b[2]),
    );
    scale(x, 1.0 / det)
}

/// The top of the vane.
const TOP: f64 = 31.0;

/// The ends of the four pieces of the outline offset by `half`, in its arc length: the straight
/// run along y = −half, the half circle about (88, 0), the run back and the half circle about
/// (22, 0).
pub(super) fn pieces(half: f64) -> [f64; 5] {
    let arc = PI * half;
    [0.0, 66.0, 66.0 + arc, 132.0 + arc, 132.0 + 2.0 * arc]
}

/// The outline offset by `half` at `t` on its piece `k`: the point, the unit tangent, the outward
/// normal and the second derivative, `−n/half` on a half circle.
fn outline(half: f64, k: usize, t: f64) -> ([f64; 2], [f64; 2], [f64; 2], [f64; 2]) {
    // The point and tangent run on smoothly from piece to piece; only the bend is the piece's.
    let (p, tan, n) = obround(half, t);
    let bend = if k % 2 == 1 {
        [-n[0] / half, -n[1] / half]
    } else {
        [0.0; 2]
    };
    (p, tan, n, bend)
}

/// The sphere of radius `rad` about the crown's centre over the outline offset by `half`: the
/// point at `t` on piece `k`, its first two derivatives in `t`, and the outline's normal.
fn lifted(rad: f64, half: f64, k: usize, t: f64) -> (V, V, V, [f64; 2]) {
    let (p, tan, n, bend) = outline(half, k, t);
    let w = (rad * rad - p[0] * p[0] - p[1] * p[1]).sqrt();
    let grad = [-p[0] / w, -p[1] / w];
    let w3 = w * w * w;
    let hxx = -1.0 / w - p[0] * p[0] / w3;
    let hxy = -p[0] * p[1] / w3;
    let hyy = -1.0 / w - p[1] * p[1] / w3;
    let tht = tan[0] * tan[0] * hxx + 2.0 * tan[0] * tan[1] * hxy + tan[1] * tan[1] * hyy;
    (
        [p[0], p[1], crown_centre() + w],
        [tan[0], tan[1], grad[0] * tan[0] + grad[1] * tan[1]],
        [
            bend[0],
            bend[1],
            tht + grad[0] * bend[0] + grad[1] * bend[1],
        ],
        n,
    )
}

/// The crown's height over `(x, y)`, and its area per unit area of plan.
fn height(x: f64, y: f64) -> f64 {
    crown_centre() + (CROWN * CROWN - x * x - y * y).sqrt()
}

fn slope(x: f64, y: f64) -> f64 {
    CROWN / (CROWN * CROWN - x * x - y * y).sqrt()
}

/// `∫∫ g` over the plan between two curves, `inner(t)` and `outer(t)` with their derivatives in
/// `t`, over [a, b]: in the coordinates `(t, λ)` of the segment from one to the other,
/// `P = I + λ(O − I)`, whose element is `|det(P_t, P_λ)|`.
fn band(
    g: impl Fn(f64, f64) -> f64,
    curves: impl Fn(f64) -> ([f64; 2], [f64; 2], [f64; 2], [f64; 2]),
    a: f64,
    b: f64,
) -> f64 {
    integrate(
        |t| {
            let (i, i1, o, o1) = curves(t);
            let across = [o[0] - i[0], o[1] - i[1]];
            integrate(
                |l| {
                    let along = [i1[0] + l * (o1[0] - i1[0]), i1[1] + l * (o1[1] - i1[1])];
                    let p = [i[0] + l * across[0], i[1] + l * across[1]];
                    g(p[0], p[1]) * (along[0] * across[1] - along[1] * across[0]).abs()
                },
                0.0,
                1.0,
            )
        },
        a,
        b,
    )
}

/// `∫∫ g` over the plan of the vane's foot: the rectangle and its two half discs.
fn over_foot(g: impl Fn(f64, f64) -> f64 + Copy) -> f64 {
    let end = |cx: f64, from: f64| {
        integrate2(
            |phi, rho| {
                let (sn, co) = phi.psin_cos();
                rho * g(cx + rho * co, rho * sn)
            },
            [from, from + PI],
            [0.0, 2.0],
        )
    };
    integrate2(g, [22.0, 88.0], [-2.0, 2.0])
        + end(88.0, -std::f64::consts::FRAC_PI_2)
        + end(22.0, std::f64::consts::FRAC_PI_2)
}

/// What a blend of the vane's foot makes: the volume it fills, the crown's area inside its
/// contact curve (the vane's foot and the band the blend covers), the wall's area above its
/// contact curve up to the vane's top, and the blend's own area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Measures {
    pub fill: f64,
    pub crown_inside: f64,
    pub wall_above: f64,
    pub blend: f64,
}

/// The round of radius `r`: the ball's centre over the outline offset by `2 + r`, `CROWN + r`
/// from the crown's centre. Over each piece of its path, with the ball's angle `θ` from the
/// direction `d1` to the wall's contact toward `d2` to the crown's, `n = cos θ d1 + sin θ e2`,
/// `z = C_z + r n_z` and `n_z = e2_z sin θ` (`d1` is level), and the element
/// `r(|C′| − r n·C″/|C′|)`: the flux `∫ z n_z dA` is a sum of `∫ sinᵃθ cosᵇθ dθ` in closed form.
/// The outward normal of `F` there is `−n`. The crown's contact lies `CROWN/(CROWN + r)` of the
/// way from the crown's axis to the centre's plan, so its curve is the centre's plan scaled.
pub(super) fn round_measures(r: f64) -> Measures {
    let big = CROWN + r;
    let half = 2.0 + r;
    let o = [0.0, 0.0, crown_centre()];
    let ends = pieces(half);
    let at = |k: usize, t: f64| {
        let (c, c1, c2, n) = lifted(big, half, k, t);
        let d1 = [-n[0], -n[1], 0.0];
        let d2 = scale(sub(o, c), 1.0 / big);
        (c, c1, c2, d1, d2)
    };
    let mut fill = 0.0;
    let mut crown_inside = 0.0;
    let mut wall_above = 0.0;
    let mut blend = 0.0;
    let shrink = CROWN / big;
    for k in 0..4 {
        let (a, b) = (ends[k], ends[k + 1]);
        let flux = integrate(
            |t| {
                let (c, c1, c2, d1, d2) = at(k, t);
                let kk = dot(d1, d2);
                let th = kk.pacos();
                let v = sub(d2, scale(d1, kk));
                let e2 = scale(v, 1.0 / norm(v));
                let e = e2[2];
                let (aa, bb) = (dot(d1, c2), dot(e2, c2));
                let l = norm(c1);
                let (s, co) = th.psin_cos();
                let i_s = 1.0 - co;
                let i_ss = th / 2.0 - s * co / 2.0;
                let i_sc = s * s / 2.0;
                let i_sss = 2.0 / 3.0 - co + co * co * co / 3.0;
                let i_ssc = s * s * s / 3.0;
                r * e
                    * (c[2] * l * i_s + r * e * l * i_ss
                        - r / l * c[2] * (aa * i_sc + bb * i_ss)
                        - r * r / l * e * (aa * i_ssc + bb * i_sss))
            },
            a,
            b,
        );
        // From the edge, the outline offset by 2 at the same normal, to the crown's contact.
        let curves = |t: f64| {
            let (p, tan, n, _) = outline(half, k, t);
            let speed = if k % 2 == 1 { 2.0 / half } else { 1.0 };
            (
                [p[0] - r * n[0], p[1] - r * n[1]],
                [tan[0] * speed, tan[1] * speed],
                [p[0] * shrink, p[1] * shrink],
                [tan[0] * shrink, tan[1] * shrink],
            )
        };
        fill += -flux - band(height, curves, a, b);
        crown_inside += band(slope, curves, a, b);
        // The wall's contact, level with the centre, runs along the outline offset by 2 at
        // 2/(2 + r) of the centre's speed on a half circle.
        let speed = if k % 2 == 1 { 2.0 / half } else { 1.0 };
        wall_above += integrate(|t| (TOP - at(k, t).0[2]) * speed, a, b);
        blend += crate::swept::round_area(
            r,
            |t| {
                let (_, c1, c2, d1, d2) = at(k, t);
                (c1, c2, d1, d2)
            },
            a,
            b,
        );
    }
    crown_inside += over_foot(slope);
    Measures {
        fill,
        crown_inside,
        wall_above,
        blend,
    }
}

/// The vane's wall as a level set: the distance from the segment from (22, 0) to (88, 0) less 2,
/// and its gradient.
fn wall(p: V) -> (f64, V) {
    let x = p[0].clamp(22.0, 88.0);
    let v = [p[0] - x, p[1]];
    let l = v[0].hypot(v[1]);
    (l - 2.0, [v[0] / l, v[1] / l, 0.0])
}

/// The crown as a level set, and its gradient.
fn crown(p: V) -> (f64, V) {
    let v = sub(p, [0.0, 0.0, crown_centre()]);
    let l = norm(v);
    (l - CROWN, scale(v, 1.0 / l))
}

/// The point of the surface `f = 0` in the plane square to the edge at `e` (along `e1`) and `d`
/// from `e`, by Newton's method from `p`, and its derivative along the edge by the implicit
/// function theorem: differentiating `f(p) = 0`, `(p − e)·e′ = 0` and `|p − e|² = d²` gives
/// `∇f·p′ = 0`, `e′·p′ = e′·e′ − (p − e)·e″` and `(p − e)·p′ = (p − e)·e′`.
fn contact(f: impl Fn(V) -> (f64, V), e: V, e1: V, e2: V, d: f64, p: V) -> (V, V) {
    let mut p = p;
    // Newton's steps until one is down to rounding, and one more.
    let mut close = false;
    for _ in 0..40 {
        let (fv, g) = f(p);
        let off = sub(p, e);
        let step = solve3(
            [g, e1, scale(off, 2.0)],
            [fv, dot(off, e1), dot(off, off) - d * d],
        );
        p = sub(p, step);
        if close {
            break;
        }
        close = norm(step) < 1e-11;
    }
    assert!(close, "a chamfer's contact by Newton's method");
    let (_, g) = f(p);
    let off = sub(p, e);
    let d1 = solve3(
        [g, e1, off],
        [0.0, dot(e1, e1) - dot(off, e2), dot(off, e1)],
    );
    (p, d1)
}

/// The chamfer `d` at `t` on the edge's piece `k`: the edge's point and its first two
/// derivatives, the contacts on the wall and on the crown and their derivatives.
fn chamfer_at(d: f64, k: usize, t: f64) -> (V, V, V, V, V, V, V) {
    let (e, e1, e2, n) = lifted(CROWN, 2.0, k, t);
    let (a, a1) = contact(wall, e, e1, e2, d, add(e, [0.0, 0.0, d]));
    let (q, q1) = contact(crown, e, e1, e2, d, add(e, [d * n[0], d * n[1], 0.0]));
    (e, e1, e2, a, a1, q, q1)
}

/// The places on the edge's piece `k` between which the chamfer's wall contact stays on one
/// piece of the wall: where its x passes 22 or 88, found by a scan of 64 steps and Brent's method.
fn chamfer_splits(d: f64, k: usize) -> Vec<f64> {
    let ends = pieces(2.0);
    let (a, b) = (ends[k], ends[k + 1]);
    let x = |t: f64| chamfer_at(d, k, t).3[0];
    let mut out = vec![a];
    let n = 64;
    for end in [22.0, 88.0] {
        let g = |t: f64| x(t) - end;
        for i in 0..n {
            let (lo, hi) = (
                a + (b - a) * i as f64 / n as f64,
                a + (b - a) * (i + 1) as f64 / n as f64,
            );
            if g(lo) * g(hi) < 0.0 {
                out.extend(brent(g, lo, hi, 1e-15));
            }
        }
    }
    out.push(b);
    out.sort_by(f64::total_cmp);
    out
}

/// The chamfer `d`: in each plane square to the edge, the chord between the points `d` from the
/// edge on the wall and on the crown. The chord sweeps the ruled surface `a + λ(q − a)`, whose
/// flux `∫∫ z (X_t × X_λ)_z dλ dt` is a quadratic in `λ`; its sign is set by the outward side,
/// away from the edge.
pub(super) fn chamfer_measures(d: f64) -> Measures {
    let mut fill = 0.0;
    let mut crown_inside = 0.0;
    let mut wall_above = 0.0;
    let mut blend = 0.0;
    for k in 0..4 {
        let splits = chamfer_splits(d, k);
        for w in splits.windows(2) {
            let (a, b) = (w[0], w[1]);
            let at = |t: f64| chamfer_at(d, k, t);
            fill += integrate(
                |t| {
                    let (e, _, _, a, a1, q, q1) = at(t);
                    let chord = sub(q, a);
                    let u = cross(a1, chord);
                    let v = cross(sub(q1, a1), chord);
                    let mid = scale(add(a, q), 0.5);
                    let sign = dot(add(u, scale(v, 0.5)), sub(mid, e)).signum();
                    let (z0, z1) = (a[2], q[2] - a[2]);
                    sign * (z0 * u[2] + (z0 * v[2] + z1 * u[2]) / 2.0 + z1 * v[2] / 3.0)
                },
                a,
                b,
            );
            let curves = |t: f64| {
                let (e, e1, _, _, _, q, q1) = at(t);
                ([e[0], e[1]], [e1[0], e1[1]], [q[0], q[1]], [q1[0], q1[1]])
            };
            fill -= band(height, curves, a, b);
            crown_inside += band(slope, curves, a, b);
            wall_above += integrate(
                |t| {
                    let (_, _, _, a, a1, ..) = at(t);
                    (TOP - a[2]) * a1[0].hypot(a1[1])
                },
                a,
                b,
            );
            blend += integrate(
                |t| {
                    let (_, _, _, a, a1, q, q1) = at(t);
                    let chord = sub(q, a);
                    let u = cross(a1, chord);
                    let v = cross(sub(q1, a1), chord);
                    integrate(|l| norm(add(u, scale(v, l))), 0.0, 1.0)
                },
                a,
                b,
            );
        }
    }
    crown_inside += over_foot(slope);
    Measures {
        fill,
        crown_inside,
        wall_above,
        blend,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swept::gauss;

    /// The first crossing of the ray from `m` along unit `u` with the crown, from outside it.
    fn hit_crown(m: V, u: V) -> f64 {
        let g = sub(m, [0.0, 0.0, crown_centre()]);
        let b = dot(u, g);
        let disc = b * b - (dot(g, g) - CROWN * CROWN);
        let s = -b - disc.max(0.0).sqrt();
        if disc >= 0.0 && s > 0.0 {
            s
        } else {
            f64::INFINITY
        }
    }

    /// The first crossing of the ray with the vane's upright wall, from outside it: its two flat
    /// sides and its two half cylinders.
    fn hit_wall(m: V, u: V) -> f64 {
        let mut best = f64::INFINITY;
        for side in [-2.0, 2.0] {
            let s = (side - m[1]) / u[1];
            let x = m[0] + s * u[0];
            if s > 0.0 && (22.0..=88.0).contains(&x) {
                best = best.min(s);
            }
        }
        for (cx, out) in [(22.0, -1.0), (88.0, 1.0)] {
            let (dx, dy) = (m[0] - cx, m[1]);
            let a = u[0] * u[0] + u[1] * u[1];
            let b = dx * u[0] + dy * u[1];
            let disc = b * b - a * (dx * dx + dy * dy - 4.0);
            let s = (-b - disc.max(0.0).sqrt()) / a;
            if disc >= 0.0 && s > 0.0 && (m[0] + s * u[0] - cx) * out >= 0.0 {
                best = best.min(s);
            }
        }
        best
    }

    /// The area and first moment about `m` of the part of the plane of `x` and `y` (unit, square)
    /// that rays from `m` sweep over `[a, b]` between `from` and the base: by Gauss–Legendre on
    /// fixed panels.
    fn polar(m: V, x: V, y: V, from: f64, a: f64, b: f64) -> (f64, V) {
        let dir = |p: f64| {
            let (s, c) = p.psin_cos();
            add(scale(x, c), scale(y, s))
        };
        let len = |p: f64| {
            let u = dir(p);
            hit_wall(m, u).min(hit_crown(m, u))
        };
        let area = gauss(&|p| (len(p).powi(2) - from * from) / 2.0, a, b, 16);
        let moment = [0, 1, 2].map(|k| {
            gauss(
                &|p| (len(p).powi(3) - from.powi(3)) / 3.0 * dir(p)[k],
                a,
                b,
                16,
            )
        });
        (area, moment)
    }

    /// The angle in [a, b] where the ray from `m` passes from the wall to the crown, by bisection.
    fn edge_angle(m: V, x: V, y: V, mut a: f64, mut b: f64, wall_first: bool) -> f64 {
        for _ in 0..60 {
            let c = 0.5 * (a + b);
            let (s, co) = c.psin_cos();
            let u = add(scale(x, co), scale(y, s));
            if (hit_wall(m, u) < hit_crown(m, u)) == wall_first {
                a = c;
            } else {
                b = c;
            }
        }
        0.5 * (a + b)
    }

    /// The fill of the round 2 and of the chamfer 1 by the tube formula (Pappus–Guldin with the
    /// curvature's correction: Gray, *Tubes*, ch. 1), `∫ (A|S′| − M·S″/|S′|) dt`, each section in
    /// the plane square to its spine by rays to the base's own faces: for the round from the
    /// ball's centre past the ball, for the chamfer from the chord's midpoint toward the edge. A
    /// method apart from the divergence theorem the measures use, and a Python check of the same
    /// (in the scratch notes) agrees: here to 10⁻⁸, fixed panels across the wall's seams.
    #[test]
    fn a_vanes_fill_is_the_tube_formula() {
        let r = 2.0;
        let (big, half) = (CROWN + r, 2.0 + r);
        let o = [0.0, 0.0, crown_centre()];
        let ends = pieces(half);
        let mut tube = 0.0;
        for k in 0..4 {
            tube += gauss(
                &|t| {
                    let (c, c1, c2, n) = lifted(big, half, k, t);
                    let d1 = [-n[0], -n[1], 0.0];
                    let d2 = scale(sub(o, c), 1.0 / big);
                    let kk = dot(d1, d2);
                    let v = sub(d2, scale(d1, kk));
                    let e2 = scale(v, 1.0 / norm(v));
                    let th = kk.pacos();
                    let split = edge_angle(c, d1, e2, 0.0, th, true);
                    let (a1, m1) = polar(c, d1, e2, r, 0.0, split);
                    let (a2, m2) = polar(c, d1, e2, r, split, th);
                    let l = norm(c1);
                    (a1 + a2) * l - dot(add(m1, m2), c2) / l
                },
                ends[k],
                ends[k + 1],
                256,
            );
        }
        let want = round_measures(r).fill;
        assert!((tube - want).abs() < 1e-8 * want, "{tube} {want}");
        let d = 1.0;
        let mut tube = 0.0;
        for k in 0..4 {
            for w in chamfer_splits(d, k).windows(2) {
                tube += gauss(
                    &|t| {
                        let (e, e1, e2, a, _, q, _) = chamfer_at(d, k, t);
                        let m = scale(add(a, q), 0.5);
                        let x = scale(sub(q, m), 1.0 / norm(sub(q, m)));
                        let y = sub(sub(e, m), scale(x, dot(sub(e, m), x)));
                        let y = scale(y, 1.0 / norm(y));
                        let ge = dot(sub(e, m), y).patan2(dot(sub(e, m), x));
                        let (a1, m1) = polar(m, x, y, 0.0, 0.0, ge);
                        let (a2, m2) = polar(m, x, y, 0.0, ge, PI);
                        let area = a1 + a2;
                        // The moment about the edge's point.
                        let moment = add(add(m1, m2), scale(sub(m, e), area));
                        let l = norm(e1);
                        area * l - dot(moment, e2) / l
                    },
                    w[0],
                    w[1],
                    16,
                );
            }
        }
        let want = chamfer_measures(d).fill;
        assert!((tube - want).abs() < 1e-8 * want, "{tube} {want}");
    }

    /// The area of the surface `x(t, λ)` over `[a, b] × [0, 1]` by a mesh of `n × m` quads, each
    /// two flat triangles.
    fn mesh(x: &impl Fn(f64, f64) -> V, a: f64, b: f64, n: usize, m: usize) -> f64 {
        let at = |i: usize, j: usize| x(a + (b - a) * i as f64 / n as f64, j as f64 / m as f64);
        let tri = |p: V, q: V, w: V| norm(cross(sub(q, p), sub(w, p))) / 2.0;
        let mut sum = 0.0;
        for i in 0..n {
            for j in 0..m {
                let (p, q, w, z) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                sum += tri(p, q, w) + tri(p, w, z);
            }
        }
        sum
    }

    /// [`mesh`] at `n × m` and twice as fine, extrapolated (Richardson): the flat triangles'
    /// error falls with the square of the step.
    fn fine(x: &impl Fn(f64, f64) -> V, a: f64, b: f64, n: usize, m: usize) -> f64 {
        (4.0 * mesh(x, a, b, 2 * n, 2 * m) - mesh(x, a, b, n, m)) / 3.0
    }

    /// The round's and the chamfer's areas against meshes: the ball's arc between its contacts,
    /// the chord between the chamfer's contacts, the crown's band from the edge to the contacts
    /// lifted onto the crown, and the wall above the contact by its polyline. The crown inside
    /// the round's contact curve, an obround scaled from the crown's axis, against the suite's
    /// quadrature over that obround's rectangle and half discs.
    #[test]
    fn a_vanes_areas_meet_their_meshes() {
        let rel = |got: f64, want: f64| (got - want).abs() / want;
        let r = 2.0;
        let (big, half) = (CROWN + r, 2.0 + r);
        let o = [0.0, 0.0, crown_centre()];
        let ends = pieces(half);
        let got = round_measures(r);
        let mut arcs = 0.0;
        let mut wall = 0.0;
        for k in 0..4 {
            let ball = |t: f64, l: f64| {
                let (c, _, _, n) = lifted(big, half, k, t);
                let d1 = [-n[0], -n[1], 0.0];
                let d2 = scale(sub(o, c), 1.0 / big);
                let kk = dot(d1, d2);
                let v = sub(d2, scale(d1, kk));
                let e2 = scale(v, 1.0 / norm(v));
                let (sn, co) = (l * kk.pacos()).psin_cos();
                add(c, scale(add(scale(d1, co), scale(e2, sn)), r))
            };
            arcs += fine(&ball, ends[k], ends[k + 1], 400, 16);
            let up = |t: f64, l: f64| {
                let p = ball(t, 0.0);
                [p[0], p[1], p[2] + l * (TOP - p[2])]
            };
            wall += fine(&up, ends[k], ends[k + 1], 400, 1);
        }
        assert!(rel(arcs, got.blend) < 1e-7, "{arcs} {}", got.blend);
        assert!(
            rel(wall, got.wall_above) < 1e-9,
            "{wall} {}",
            got.wall_above
        );
        let s = CROWN / big;
        let slope = |x: f64, y: f64| CROWN / (CROWN * CROWN - x * x - y * y).sqrt();
        let end = |cx: f64, from: f64| {
            integrate2(
                |phi, rho| {
                    let (sn, co) = phi.psin_cos();
                    rho * slope(cx + rho * co, rho * sn)
                },
                [from, from + PI],
                [0.0, half * s],
            )
        };
        let inside = integrate2(slope, [22.0 * s, 88.0 * s], [-half * s, half * s])
            + end(88.0 * s, -std::f64::consts::FRAC_PI_2)
            + end(22.0 * s, std::f64::consts::FRAC_PI_2);
        assert!(
            rel(inside, got.crown_inside) < 1e-12,
            "{inside} {}",
            got.crown_inside
        );

        let d = 1.0;
        let got = chamfer_measures(d);
        let (mut chords, mut band_, mut wall) = (0.0, 0.0, 0.0);
        for k in 0..4 {
            for w in chamfer_splits(d, k).windows(2) {
                let n = (((w[1] - w[0]) * 32.0) as usize).max(16);
                let chord = |t: f64, l: f64| {
                    let (_, _, _, a, _, q, _) = chamfer_at(d, k, t);
                    add(a, scale(sub(q, a), l))
                };
                chords += fine(&chord, w[0], w[1], n, 4);
                let on_crown = |t: f64, l: f64| {
                    let (e, _, _, _, _, q, _) = chamfer_at(d, k, t);
                    let (x, y) = (e[0] + l * (q[0] - e[0]), e[1] + l * (q[1] - e[1]));
                    [x, y, height(x, y)]
                };
                band_ += fine(&on_crown, w[0], w[1], n, 4);
                let up = |t: f64, l: f64| {
                    let (_, _, _, a, ..) = chamfer_at(d, k, t);
                    [a[0], a[1], a[2] + l * (TOP - a[2])]
                };
                wall += fine(&up, w[0], w[1], n, 1);
            }
        }
        assert!(rel(chords, got.blend) < 1e-8, "{chords} {}", got.blend);
        let band_want = got.crown_inside - over_foot(slope);
        assert!(rel(band_, band_want) < 1e-8, "{band_} {band_want}");
        assert!(
            rel(wall, got.wall_above) < 1e-9,
            "{wall} {}",
            got.wall_above
        );
    }
}
