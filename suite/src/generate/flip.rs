//! A round along an edge whose convexity flips partway: a box's flat top meeting a saddle-topped
//! slab, convex on one side of the middle, flat there, and concave on the other.

use super::rolling::blend;
use super::*;
use crate::portable::Portable;

/// The saddle's twist: the slab's top is `z = 10 + K·x·y`.
const K: f64 = 0.02;

/// The slab over x 0 to 10, y −10 to 10, one cubic span each way, whose top is the saddle
/// `z = 10 + K·x·y`. A Bernstein basis reproduces a bilinear function from its values at the
/// control abscissae, so the heights are `10 + 4(i/3)(j/3) − 2(i/3)`.
fn saddle_slab() -> Primitive {
    Primitive::Slab {
        frame: Frame::at([0.0, -10.0, 0.0]),
        size: [10.0, 20.0],
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        heights: (0..4)
            .map(|i| {
                (0..4)
                    .map(|j| {
                        let (u, v) = (i as f64 / 3.0, j as f64 / 3.0);
                        10.0 + 4.0 * u * v - 2.0 * u
                    })
                    .collect()
            })
            .collect(),
    }
}

/// The saddle's upward unit normal at `(x, y)`.
fn saddle_normal(x: f64, y: f64) -> Vec3 {
    let n = [-K * y, -K * x, 1.0];
    let q = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
    [n[0] / q, n[1] / q, n[2] / q]
}

/// The round's radius.
const R: f64 = 1.0;

/// How far from the flush point the truth's spines start: there the faces turn from flush by
/// `β ≈ K·0.001`, and the round lies within `R·β²/8 = 5·10⁻¹¹` of the edge, under a thousandth
/// of `ε`.
const FLUSH: f64 = 0.001;

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// One side of the flush point: `s = −1` the convex half (y < 0), the ball inside the solid, its
/// centre `R` under the box's top; `s = +1` the concave half (y > 0), the ball outside, `R` over.
/// The ball touches the saddle at `P = (u, v, 10 + K·u·v)`, its centre `C = P + s·R·N(P)`, and
/// `C_z = 10 + s·R` puts it `R` from the box's top: `K·u·v = s·R·(1 − 1/q)`,
/// `q = √(1 + K²(u² + v²))`. With `u = v·g` and `1 − 1/q = a·h(a)`, `a = K²v²(1 + g²)`,
/// `h(a) = 1/(√(1 + a)(√(1 + a) + 1))`, this is `g = s·R·K·(1 + g²)·h(a)`: smooth through
/// `v = 0`, where the faces meet flush, the ball touches both at the edge and the round narrows
/// to nothing. A contraction (its slope is under `2RK|g| + …`, far below 1), so it is iterated
/// to its fixed point.
fn lean(s: f64, v: f64) -> f64 {
    let mut g = 0.0;
    for _ in 0..100 {
        let b = 1.0 + g * g;
        let a = K * K * v * v * b;
        let w = (1.0 + a).sqrt();
        let next = s * R * K * b / (w * (w + 1.0));
        if next == g {
            break;
        }
        g = next;
    }
    g
}

/// The ball's centre on the side `s` with its saddle contact at y = `v`, less `(0, v, 10)`.
fn centre_off(s: f64, v: f64) -> Vec3 {
    let u = v * lean(s, v);
    let n = saddle_normal(u, v);
    [u + s * R * n[0], s * R * n[1], K * u * v + s * R * n[2]]
}

/// The ball at `v` on the side `s`: its centre, the centre's first two derivatives in `v` (by
/// five-point differences of the smooth `centre_off`, step 1/100: their error is under 10⁻¹¹),
/// the unit directions to its contacts on the box's top and the saddle, and the saddle contact.
fn ball(s: f64, v: f64) -> (Vec3, Vec3, Vec3, Vec3, Vec3, Vec3) {
    let h = 0.01;
    let f = |k: f64| centre_off(s, v + k * h);
    let (m2, m1, z, p1, p2) = (f(-2.0), f(-1.0), f(0.0), f(1.0), f(2.0));
    let d1 = [0, 1, 2].map(|i| (m2[i] - 8.0 * m1[i] + 8.0 * p1[i] - p2[i]) / (12.0 * h));
    let d2 = [0, 1, 2]
        .map(|i| (-m2[i] + 16.0 * m1[i] - 30.0 * z[i] + 16.0 * p1[i] - p2[i]) / (12.0 * h * h));
    let c = add(z, [0.0, v, 10.0]);
    let u = v * lean(s, v);
    let n = saddle_normal(u, v);
    (
        c,
        add(d1, [0.0, 1.0, 0.0]),
        d2,
        [0.0, 0.0, -s],
        scale(n, -s),
        [u, v, 10.0 + K * u * v],
    )
}

/// The part `[θ₀, θ₁]` of the ball's arc from its top contact (θ = 0) toward its saddle contact
/// (θ = Θ) that lies between the end faces y = ±10, where the round, run on past its edge's
/// ends, is cut; `None` where none does. The arc's y is `C_y + R·sin θ·e2_y` (`d1` is upright),
/// monotone over the arc, which is under a right angle.
fn clipped(c: Vec3, e2: Vec3, th: f64) -> Option<[f64; 2]> {
    let y = |t: f64| c[1] + R * t.psin() * e2[1];
    let inside = |t: f64| y(t).abs() <= 10.0;
    let cross = |end: f64| ((end - c[1]) / (R * e2[1])).clamp(-1.0, 1.0).pasin();
    match (inside(0.0), inside(th)) {
        (true, true) => Some([0.0, th]),
        (true, false) => Some([0.0, cross(y(th).signum() * 10.0)]),
        (false, true) => Some([cross(y(0.0).signum() * 10.0), th]),
        (false, false) => None,
    }
}

/// Where along `v` on the side `s` the ball's arc meets the end face: from where its first
/// contact reaches it to where its second does, past which the round is cut away.
fn end_window(s: f64) -> [f64; 2] {
    let end = s * 10.0;
    let cy = |v: f64| ball(s, v).0[1] - end;
    let at_top = crate::swept::brent(cy, end - 1.0, end + 1.0, 1e-15).expect("the top contact");
    let mut w = [at_top, end];
    w.sort_by(f64::total_cmp);
    w
}

/// What one side's round makes: the volume of the region `F` it takes off (convex) or fills in
/// (concave), the plan areas it takes from the box's top and from the saddle, the area of `F`'s
/// section by the end face, and the round's own area, all cut by the end faces.
///
/// `F` lies between the round, the box's top, the saddle and the end face. By the divergence
/// theorem with the field `(0, 0, z − 10)`, whose divergence is 1, its volume is the flux out
/// through its boundary: nothing through the box's top (z = 10) or the upright end face; through
/// the saddle `±∫∫ K·x·y dA` over the plan from the edge to the contact `x = u(y)`, out upward
/// from a convex `F` under it and downward from a concave one over it; through the round, the
/// flux of [`crate::swept::round_flux_z_over`] taken toward the centre. The end face's section is
/// Green's `½∮(x dz − z dx)` about the edge's end, along the round's trace in it: the two faces'
/// traces run straight through that point and add nothing.
fn side(s: f64) -> (f64, f64, f64, f64, f64) {
    let [w0, w1] = end_window(s);
    // Spans along v from the flush point out to the end, split where the end face starts to cut.
    let (near, far) = if s > 0.0 {
        ([0.0, w0], [w0, w1])
    } else {
        ([w1, 0.0], [w0, w1])
    };
    let arc = |v: f64| {
        let (c, c1, c2, d1, d2, _) = ball(s, v);
        let (e2, th) = crate::swept::arc_frame(d1, d2);
        (c, c1, c2, d1, e2, clipped(c, e2, th))
    };
    let mut flux = 0.0;
    let mut round = 0.0;
    for [a, b] in [near, far] {
        flux += crate::swept::integrate(
            |v| {
                let (c, c1, c2, d1, e2, range) = arc(v);
                range.map_or(0.0, |t| {
                    crate::swept::round_flux_z_over(R, sub(c, [0.0, 0.0, 10.0]), c1, c2, d1, e2, t)
                })
            },
            a,
            b,
        );
        round += crate::swept::integrate(
            |v| {
                let (_, c1, c2, d1, e2, range) = arc(v);
                range.map_or(0.0, |t| crate::swept::round_area_over(R, c1, c2, d1, e2, t))
            },
            a,
            b,
        );
    }
    // The saddle's band, from x = 0 to its contact u(y), for y from 0 out to ±10.
    let ends = if s > 0.0 { [0.0, 10.0] } else { [-10.0, 0.0] };
    let u = |y: f64| y * lean(s, y);
    let band_flux = crate::swept::integrate(|y| K * y * u(y).powi(2) / 2.0, ends[0], ends[1]);
    let saddle = crate::swept::integrate(
        |y| crate::swept::integrate(|x| (1.0 + K * K * (x * x + y * y)).sqrt(), 0.0, u(y)),
        ends[0],
        ends[1],
    );
    // The box's top, from x = 0 back to the top contact over the centre, for its y from 0 out
    // to ±10: `∫ |C_x| dC_y` along v, to where the top contact meets the end face.
    let at_face = if s > 0.0 { w1 } else { w0 };
    let top_span = if s > 0.0 {
        [0.0, at_face]
    } else {
        [at_face, 0.0]
    };
    let top = crate::swept::integrate(
        |v| {
            let (c, c1, ..) = ball(s, v);
            c[0].abs() * c1[1]
        },
        top_span[0],
        top_span[1],
    );
    // The end face's section: the round's trace in it over the window.
    let trace = |v: f64| {
        let (c, _, _, d1, e2, _) = arc(v);
        let t = ((s * 10.0 - c[1]) / (R * e2[1])).clamp(-1.0, 1.0).pasin();
        let (sn, co) = t.psin_cos();
        let p = add(c, scale(add(scale(d1, co), scale(e2, sn)), R));
        [p[0], p[2] - 10.0]
    };
    let cap = crate::swept::integrate(
        |v| {
            // A step well inside the window, which is some 1/500 long.
            let h = 1e-3 * (far[1] - far[0]);
            let f = |k: f64| trace(v + k * h);
            let (m2, m1, p1, p2) = (f(-2.0), f(-1.0), f(1.0), f(2.0));
            let d = [0, 1].map(|i| (m2[i] - 8.0 * m1[i] + 8.0 * p1[i] - p2[i]) / (12.0 * h));
            let p = trace(v);
            (p[0] * d[1] - p[1] * d[0]) / 2.0
        },
        far[0],
        far[1],
    )
    .abs();
    let volume = -flux - s * band_flux;
    (volume, top.abs(), saddle, cap, round)
}

/// The truth's sweep for the side `s`: the ball's centre from near the flush point out past the
/// end face, sampled in 1024 pieces.
fn sweep(s: f64) -> crate::swept::Sweep {
    let far = if s > 0.0 {
        end_window(s)[1]
    } else {
        end_window(s)[0]
    };
    let (a, b) = if s > 0.0 { (FLUSH, far) } else { (far, -FLUSH) };
    let spine = crate::swept::Spine::sample(
        |v| {
            let (c, c1, _, d1, d2, _) = ball(s, v);
            (c, c1, [d1, d2])
        },
        a,
        b,
        1024,
        false,
    );
    crate::swept::Sweep {
        spine,
        // The edge is no farther from the centre than R/cos(β/2), β under atan(0.21).
        section: crate::swept::Section::Round {
            radius: R,
            reach: 1.05 * R,
        },
        fill: s > 0.0,
    }
}

/// `fillets/convexity-flips-along-an-edge`: a box (−10, −10, 0) to (0, 10, 10) joined to the
/// saddle slab, their tops meeting along x = 0 in an edge that is convex for y < 0, flat at
/// y = 0 and concave for y > 0, filleted at r = 1. The ball touches both tops: on the convex
/// half inside the solid, its centre `r` under the box's top and `r` in from the saddle along its
/// normal, on the concave half outside, `r` over both; each centre solved station by station
/// ([`lean`]). At y = 0 the tops meet flush, the round narrows to nothing and carries on as the
/// other kind. At each end the round runs on past the edge and is cut by the end face. The round
/// is known point for point (the truth: one sweep a side, from 1/1000 off the flush point, where
/// it is far thinner than `ε`, and the end faces cutting it), its volume and area by the suite's
/// quadrature along the centre's path ([`side`]).
pub(super) fn convexity_flips_along_an_edge(rng: &mut Rng) -> Drawn {
    let boxed = axis_box([-10.0, -10.0, 0.0], [0.0, 10.0, 10.0]);
    let slab = saddle_slab();
    // The box and the slab share the face x = 0, 20 × 10, the saddle being 10 high there.
    let base_area = boxed.area() + slab.area() - 400.0;
    let base = Shape::bool(Op::Union, boxed, slab);
    // Both halves hold 2000: the saddle's twist integrates to nothing over y.
    let whole = 4000.0;
    let (v_convex, top_convex, saddle_convex, cap_convex, round_convex) = side(-1.0);
    let (v_concave, top_concave, saddle_concave, cap_concave, round_concave) = side(1.0);
    let volume = whole - v_convex + v_concave;
    let area = base_area - top_convex - top_concave - saddle_convex - saddle_concave - cap_convex
        + cap_concave
        + round_convex
        + round_concave;
    let truth = crate::swept::Truth {
        base: base.clone(),
        sweeps: vec![sweep(-1.0), sweep(1.0)],
        cut: vec![
            axis_box([-20.0, 10.0, -10.0], [20.0, 20.0, 30.0]).into(),
            axis_box([-20.0, -20.0, -10.0], [20.0, -10.0, 30.0]).into(),
        ],
        join: vec![],
    };
    // The edge named on its convex half or its concave half.
    let y0 = rng.range(2.0, 8.0)
        * if rng.next_u64().is_multiple_of(2) {
            -1.0
        } else {
            1.0
        };
    let exact = Exact {
        variant: Some("fillets/convexity-flips-along-an-edge"),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[0.0, y0, 10.0]],
            R,
            vec![],
        ))]),
        result_volume: Some(volume),
        result_area: Some(area),
        truth: Some(truth),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(a: Vec3, b: Vec3) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    fn norm(a: Vec3) -> f64 {
        dot(a, a).sqrt()
    }

    /// The slab's top is the saddle and holds 2000; its area is the saddle's over its plan,
    /// by the suite's quadrature, and the four sides and the floor, 800 between them.
    #[test]
    fn the_saddle_slab_meets_its_closed_forms() {
        let slab = saddle_slab();
        assert!((slab.volume() - 2000.0).abs() < 1e-9, "{}", slab.volume());
        let top = crate::swept::integrate2(
            |x, y| (1.0 + K * K * (x * x + y * y)).sqrt(),
            [0.0, 10.0],
            [-10.0, 10.0],
        );
        assert!(
            (slab.area() - (top + 800.0)).abs() < 1e-9,
            "{}",
            slab.area()
        );
        for (u, v) in [(0.2, 0.7), (0.9, 0.1), (0.5, 0.5)] {
            let (x, y) = (10.0 * u, 20.0 * v - 10.0);
            for dz in [-1e-9, 1e-9] {
                let inside =
                    crate::oracle::contains(&slab.clone().into(), [x, y, 10.0 + K * x * y + dz]);
                assert_eq!(inside, dz < 0.0, "{x} {y}");
            }
        }
    }

    /// Each ball touches both tops: its centre `R` from the box's top and `R` from its saddle
    /// contact along the saddle's normal there, its saddle contact on the slab's side of the
    /// edge and its top contact on the box's; through the flush point its contacts close on the
    /// edge. The centre's derivatives against wider differences.
    #[test]
    fn the_balls_touch_both_tops() {
        for s in [-1.0, 1.0] {
            for k in 1..=40 {
                let v = s * k as f64 * 0.26;
                let (c, c1, c2, d1, d2, p) = ball(s, v);
                assert!((c[2] - (10.0 + s * R)).abs() < 1e-14);
                let n = saddle_normal(p[0], p[1]);
                let off = sub(c, p);
                assert!((norm(off) - R).abs() < 1e-14, "{v}");
                assert!((dot(off, n) - s * R).abs() < 1e-14, "{v}");
                assert!(p[0] > 0.0 && c[0] < 0.0, "{v}: {p:?} {c:?}");
                assert!((norm(d1) - 1.0).abs() < 1e-15 && (norm(d2) - 1.0).abs() < 1e-14);
                let h = 1e-4;
                let (a, ..) = ball(s, v - h);
                let (b, ..) = ball(s, v + h);
                let (a1, ..) = (ball(s, v - h).1, ());
                let (b1, ..) = (ball(s, v + h).1, ());
                for i in 0..3 {
                    assert!((c1[i] - (b[i] - a[i]) / (2.0 * h)).abs() < 1e-8, "{v}");
                    assert!((c2[i] - (b1[i] - a1[i]) / (2.0 * h)).abs() < 1e-7, "{v}");
                }
            }
            let (c, .., p) = ball(s, 1e-9 * s);
            assert!(p[0].abs() < 1e-9 && c[0].abs() < 1e-9 && (c[2] - 10.0 - s * R).abs() < 1e-15);
        }
    }

    /// Each side's volume by the tube formula (Pappus–Guldin with the curvature's correction:
    /// Gray, *Tubes*, ch. 1), `∫ (A|C′| − M·C″/|C′|) dv`, each section in the plane square to the
    /// centre's path by rays from the centre past the ball to the box's top or the saddle
    /// (a quadric: the root of a quadratic), split at the edge and cut by the end faces: a method
    /// apart from the divergence theorem [`side`] uses.
    #[test]
    fn each_sides_volume_is_the_tube_formula() {
        for s in [-1.0, 1.0] {
            let to_faces = |c: Vec3, u: Vec3| {
                let top = (10.0 - c[2]) / u[2];
                let a = K * u[0] * u[1];
                let b = K * (c[0] * u[1] + c[1] * u[0]) - u[2];
                let cc = 10.0 + K * c[0] * c[1] - c[2];
                let disc = (b * b - 4.0 * a * cc).max(0.0).sqrt();
                let roots = [(-b - disc) / (2.0 * a), (-b + disc) / (2.0 * a)];
                let saddle = roots
                    .into_iter()
                    .filter(|t| *t > 0.0)
                    .fold(f64::INFINITY, f64::min);
                let top = if top > 0.0 { top } else { f64::INFINITY };
                (top, saddle)
            };
            let section = |v: f64| {
                let (c, c1, c2, d1, d2, _) = ball(s, v);
                let (e2, th) = crate::swept::arc_frame(d1, d2);
                let dir = |a: f64| {
                    let (sn, co) = a.psin_cos();
                    add(scale(d1, co), scale(e2, sn))
                };
                // The edge's direction: where the first face the ray meets changes.
                let (mut lo, mut hi) = (0.0, th);
                for _ in 0..60 {
                    let m = 0.5 * (lo + hi);
                    let (top, saddle) = to_faces(c, dir(m));
                    if top < saddle {
                        lo = m;
                    } else {
                        hi = m;
                    }
                }
                let split = 0.5 * (lo + hi);
                // Along the ray from R to the face, the part with |y| ≤ 10.
                let span = |a: f64| {
                    let u = dir(a);
                    let (top, saddle) = to_faces(c, u);
                    let far = top.min(saddle);
                    let (mut from, mut to) = (R, far);
                    if u[1] != 0.0 {
                        for end in [-10.0, 10.0] {
                            let t = (end - c[1]) / u[1];
                            if (end > 0.0) == (u[1] > 0.0) {
                                to = to.min(t);
                            } else {
                                from = from.max(t);
                            }
                        }
                    }
                    (from, to.max(from))
                };
                let mut area = 0.0;
                let mut moment = [0.0; 3];
                for (lo, hi) in [(0.0, split), (split, th)] {
                    area += crate::swept::gauss(
                        &|a| {
                            let (f, t) = span(a);
                            (t * t - f * f) / 2.0
                        },
                        lo,
                        hi,
                        4,
                    );
                    for (m, slot) in moment.iter_mut().enumerate() {
                        *slot += crate::swept::gauss(
                            &|a| {
                                let (f, t) = span(a);
                                (t.powi(3) - f.powi(3)) / 3.0 * dir(a)[m]
                            },
                            lo,
                            hi,
                            4,
                        );
                    }
                }
                let l = norm(c1);
                area * l - dot(moment, c2) / l
            };
            let [w0, w1] = end_window(s);
            let spans = if s > 0.0 {
                [[0.0, w0], [w0, w1]]
            } else {
                [[w1, 0.0], [w0, w1]]
            };
            let tube: f64 = spans
                .iter()
                .map(|[a, b]| crate::swept::gauss(&section, *a, *b, 256))
                .sum();
            let want = side(s).0;
            assert!((tube - want).abs() < 1e-8 * want, "{s}: {tube} {want}");
        }
    }

    /// Each side's areas against meshes: the round's arc as cut by the end face, the box's top
    /// and the saddle from the edge to their contacts, and the end face's section by the
    /// polygon of the round's trace in it.
    #[test]
    fn each_sides_areas_meet_their_meshes() {
        for s in [-1.0, 1.0] {
            let (_, top, saddle, cap, round) = side(s);
            let [w0, w1] = end_window(s);
            let spans = if s > 0.0 {
                [[FLUSH * 1e-3, w0], [w0, w1]]
            } else {
                [[w1, -FLUSH * 1e-3], [w0, w1]]
            };
            let arc = |v: f64, l: f64| {
                let (c, _, _, d1, d2, _) = ball(s, v);
                let (e2, th) = crate::swept::arc_frame(d1, d2);
                let [t0, t1] = clipped(c, e2, th).unwrap_or([0.0, 0.0]);
                let (sn, co) = (t0 + l * (t1 - t0)).psin_cos();
                add(c, scale(add(scale(d1, co), scale(e2, sn)), R))
            };
            let mesh: f64 = spans
                .iter()
                .map(|[a, b]| crate::swept::mesh_area(&arc, *a, *b, 2048, 64))
                .sum();
            assert!((mesh - round).abs() < 1e-8 * round, "{s}: {mesh} {round}");
            let ends = if s > 0.0 { [0.0, 10.0] } else { [-10.0, 0.0] };
            let on_saddle = |y: f64, l: f64| {
                let x = l * y * lean(s, y);
                [x, y, 10.0 + K * x * y]
            };
            let mesh = crate::swept::mesh_area(&on_saddle, ends[0], ends[1], 1024, 4);
            assert!(
                (mesh - saddle).abs() < 1e-8 * saddle,
                "{s}: {mesh} {saddle}"
            );
            // The box's top: the trapezoids under the top contact's curve, |y| ≤ 10, and the
            // cap: the shoelace sum of the trace's polygon closed through the edge's end.
            let along = |n: usize| {
                let [a, b] = if s > 0.0 { [0.0, w1] } else { [w0, 0.0] };
                (0..n)
                    .map(|i| {
                        let p = ball(s, a + (b - a) * i as f64 / n as f64).0;
                        let q = ball(s, a + (b - a) * (i + 1) as f64 / n as f64).0;
                        let (py, qy) = (p[1].clamp(-10.0, 10.0), q[1].clamp(-10.0, 10.0));
                        (p[0].abs() + q[0].abs()) / 2.0 * (qy - py)
                    })
                    .sum::<f64>()
            };
            let mesh = (4.0 * along(4096) - along(2048)) / 3.0;
            assert!((mesh - top).abs() < 1e-8 * top, "{s}: {mesh} {top}");
            let lace = |n: usize| {
                (0..n)
                    .map(|i| {
                        let t = |k: usize| {
                            let v = w0 + (w1 - w0) * k as f64 / n as f64;
                            let (c, _, _, d1, d2, _) = ball(s, v);
                            let (e2, _) = crate::swept::arc_frame(d1, d2);
                            let th = ((s * 10.0 - c[1]) / (R * e2[1])).pasin();
                            let (sn, co) = th.psin_cos();
                            let p = add(c, scale(add(scale(d1, co), scale(e2, sn)), R));
                            [p[0], p[2] - 10.0]
                        };
                        let (a, b) = (t(i), t(i + 1));
                        (a[0] * b[1] - b[0] * a[1]) / 2.0
                    })
                    .sum::<f64>()
                    .abs()
            };
            let mesh = (4.0 * lace(2048) - lace(1024)) / 3.0;
            assert!((mesh - cap).abs() < 1e-8 * cap, "{s}: {mesh} {cap}");
        }
    }

    /// The truth takes off (convex) or fills in (concave) what lies between the ball and the
    /// edge in the plane square to the centre's path, and keeps the ball's side as it was; past
    /// the end faces it holds nothing.
    #[test]
    fn the_truth_takes_and_fills_between_the_ball_and_the_edge() {
        let mut rng = Rng::new(3);
        let (_, _, exact) = convexity_flips_along_an_edge(&mut rng);
        let truth = exact.truth.expect("a truth");
        for s in [-1.0, 1.0] {
            for v in [0.5, 1.0, 3.0, 6.0, 9.5] {
                let (c, c1, ..) = ball(s, s * v);
                // The edge's point in the plane square to the path through the centre.
                let y = c[1] + (c[0] * c1[0] - (10.0 - c[2]) * c1[2]) / c1[1];
                let e = [0.0, y, 10.0];
                let to_c = sub(c, e);
                let gap = norm(to_c) - R;
                assert!(gap > 0.0, "{v}");
                let between = add(e, scale(to_c, 0.5 * gap / norm(to_c)));
                let in_ball = add(c, scale(to_c, -0.9 * R / norm(to_c)));
                assert_eq!(truth.contains(between), s > 0.0, "{s} {v}");
                assert_eq!(truth.contains(in_ball), s < 0.0, "{s} {v}");
            }
        }
        assert!(!truth.contains([0.01, 10.0005, 10.0005]));
        assert!(truth.contains([-1.0, 5.0, 9.0]) && !truth.contains([1.0, -5.0, 10.0]));
    }
}
