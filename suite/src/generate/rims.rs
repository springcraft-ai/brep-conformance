//! Rounds and chamfers of an elliptic prism's rim, a boss's elliptic foot and an elliptic hole's
//! rim: the blend's section swept along a closed outline whose offset is regular, measured by the
//! tube formula, where the outline's whole turn is 2π (Hopf's Umlaufsatz).

use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use std::f64::consts::SQRT_2;

/// The ellipse `(a cos t, b sin t)` about the origin.
#[derive(Clone, Copy, Debug)]
struct Ellipse {
    a: f64,
    b: f64,
}

impl Ellipse {
    /// The point at `t`, the derivative there, and the outward unit normal and its derivative.
    fn at(&self, t: f64) -> ([f64; 2], [f64; 2], [f64; 2], [f64; 2]) {
        let (s, c) = t.psin_cos();
        let (a, b) = (self.a, self.b);
        let n = [b * c, a * s];
        let n1 = [-b * s, a * c];
        let q = n[0].hypot(n[1]);
        let k = (n[0] * n1[0] + n[1] * n1[1]) / (q * q * q);
        (
            [a * c, b * s],
            [-a * s, b * c],
            [n[0] / q, n[1] / q],
            [n1[0] / q - n[0] * k, n1[1] / q - n[1] * k],
        )
    }

    /// The perimeter, by the suite's own quadrature.
    fn length(&self) -> f64 {
        crate::swept::integrate(
            |t| {
                let (s, c) = t.psin_cos();
                (self.a * s).hypot(self.b * c)
            },
            0.0,
            TAU,
        )
    }

    /// The ellipse as four quarter conics, counter-clockwise from (a, 0): each quarter is the
    /// rational quadratic with its apex at the corner of the bounding box and weight `1/√2`.
    fn outline(&self) -> Vec<Seg> {
        let (a, b) = (self.a, self.b);
        let w = 0.5f64.sqrt();
        let pts = [[a, 0.0], [0.0, b], [-a, 0.0], [0.0, -b]];
        let apex = [[a, b], [-a, b], [-a, -b], [a, -b]];
        (0..4)
            .map(|i| Seg::Conic {
                a: pts[i],
                apex: apex[i],
                b: pts[(i + 1) % 4],
                w,
            })
            .collect()
    }

    /// The least radius of curvature, at the ends of the major axis: `b²/a`.
    fn tightest(&self) -> f64 {
        self.b * self.b / self.a
    }
}

/// What a blend of `size` along a closed convex outline of length `len` takes (or fills), by the
/// tube formula `∫ (A − κ·M) ds` along the edge: the section `A` with its first moment `M` from the
/// edge toward the outline's inside, and `∫κ ds = 2π`. Seen from the material, `inward` is +1 where
/// the material lies inside the outline (a prism's rim) and −1 where it lies outside (a hole's
/// rim, a boss's foot). A round's section is the square spandrel, `A = r²(1 − π/4)` and
/// `M = r³(5/6 − π/4)`; a chamfer's the triangle, `A = d²/2` and `M = d³/6`.
fn swept(fillet: bool, size: f64, len: f64, inward: f64) -> f64 {
    let (a, m) = if fillet {
        (
            size * size * (1.0 - FRAC_PI_4),
            size.ppowi(3) * (5.0 / 6.0 - FRAC_PI_4),
        )
    } else {
        (size * size / 2.0, size.ppowi(3) / 6.0)
    };
    a * len - inward * TAU * m
}

/// The blend along the ellipse at height `z` as a truth on `base`: for a round, the ball's centre
/// `size` from the wall and from the floor or top, its contacts straight up or down and out to
/// the wall; for a chamfer, the edge and its two contacts `size` from it. `up` is +1 where the
/// other face is the top above the material (a rim) and −1 where it is a floor below (a foot);
/// `inward` as in [`swept`].
fn truth(
    e: Ellipse,
    z: f64,
    fillet: bool,
    size: f64,
    up: f64,
    inward: f64,
    base: Shape,
) -> crate::swept::Truth {
    let spine = crate::swept::Spine::sample(
        |t| {
            let (p, d, n, n1) = e.at(t);
            // Toward the material across the wall, and the wall's side of it.
            let (m, m1) = (
                [-inward * n[0], -inward * n[1]],
                [-inward * n1[0], -inward * n1[1]],
            );
            if fillet {
                let c = [p[0] + size * m[0], p[1] + size * m[1], z - up * size];
                let dc = [d[0] + size * m1[0], d[1] + size * m1[1], 0.0];
                (c, dc, [[0.0, 0.0, up], [-m[0], -m[1], 0.0]])
            } else {
                let sides = [[size * m[0], size * m[1], 0.0], [0.0, 0.0, -up * size]];
                ([p[0], p[1], z], [d[0], d[1], 0.0], sides)
            }
        },
        0.0,
        TAU,
        1024,
        true,
    );
    crate::swept::Truth {
        base,
        sweeps: vec![crate::swept::Sweep {
            spine,
            section: if fillet {
                crate::swept::Section::Round {
                    radius: size,
                    reach: size * SQRT_2 * 1.01,
                }
            } else {
                crate::swept::Section::Ruled
            },
            fill: up < 0.0,
        }],
        cut: vec![],
        join: vec![],
    }
}

fn elliptic_prism(e: Ellipse, z0: f64, h: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, z0]),
        profile: Profile {
            loops: vec![e.outline()],
        },
        height: h,
    }
}

/// An ellipse with `a` in [6, 12] and `b` from 0.4 to 0.8 of it.
fn draw_ellipse(r: &mut Rng) -> Ellipse {
    let a = r.range(6.0, 12.0);
    Ellipse {
        a,
        b: a * r.range(0.4, 0.8),
    }
}

/// An elliptic prism's top rim rounded or chamfered. The blend's section sweeps the ellipse, and
/// while the size stays within the least radius of curvature `b²/a` its inner offset is regular,
/// so the prism loses `A·L − 2π·M` and its area changes by `L·r(π/2 − 2) − π·r²(π − 3)` for a round
/// and `L·d(√2 − 2) + π·d²(1 − √2)` for a chamfer, L by quadrature. A chamfer is drawn at `b²/a` itself,
/// where the cut's lines meet in the centre of curvature at the ends of the major axis, and a hair
/// under it; the draw at `b²/a` is at the limit, judged by these closed forms if it builds.
pub(super) fn elliptic_prism_rim(r: &mut Rng) -> FeatureDraw {
    let e = draw_ellipse(r);
    let h = r.range(4.0, 8.0);
    let fillet = r.next_u64().is_multiple_of(2);
    let most = e.tightest().min(0.45 * h);
    let kind = r.next_u64() % 4;
    let at = kind == 0 && !fillet && e.tightest() < 0.45 * h;
    let size = match kind {
        0 if at => e.tightest(),
        1 if !fillet && e.tightest() < 0.45 * h => e.tightest() * (1.0 - 1e-6),
        _ => most * r.range(0.15, 0.9),
    };
    let len = e.length();
    let base = elliptic_prism(e, 0.0, h);
    let area0 = 2.0 * PI * e.a * e.b + len * h;
    let volume = PI * e.a * e.b * h - swept(fillet, size, len, 1.0);
    let area = area0
        + if fillet {
            len * size * (FRAC_PI_2 - 2.0) - PI * size * size * (PI - 3.0)
        } else {
            len * size * (SQRT_2 - 2.0) + PI * size * size * (1.0 - SQRT_2)
        };
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let truth = truth(e, h, fillet, size, 1.0, 1.0, base.clone().into());
    let t = r.range(0.0, TAU);
    let (p, ..) = e.at(t);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        truth: Some(truth),
        variant: Some("fillets/elliptic-and-spline-rims"),
        at_limit: at.then_some(AtLimit::Formed),
        ..Default::default()
    };
    (
        base.clone(),
        blend(act, vec![[p[0], p[1], h]], size, vec![]),
        base.into(),
        exact,
    )
}

/// An elliptic prism's rim chamfered past `b²/a` by 2·10⁻⁵ or more: the cut's lines would cross
/// past the centre of curvature at the ends of the major axis and fold, so the call must be
/// refused.
pub(super) fn elliptic_chamfer_past_the_curvature(r: &mut Rng) -> FeatureDraw {
    let a = r.range(8.0, 12.0);
    let e = Ellipse {
        a,
        b: a * r.range(0.4, 0.6),
    };
    let h = 3.0 * e.tightest();
    let size = e.tightest() + [2e-5, 1e-3, 0.05][(r.next_u64() % 3) as usize];
    let base = elliptic_prism(e, 0.0, h);
    let t = r.range(0.0, TAU);
    let (p, ..) = e.at(t);
    let exact = Exact {
        variant: Some("fillets/elliptic-and-spline-rims"),
        ..Default::default()
    };
    (
        base.clone(),
        blend(Act::Chamfer, vec![[p[0], p[1], h]], size, vec![]),
        base.into(),
        exact,
    )
}

/// The concave and the hole versions: an elliptic boss on a plate, its foot rounded or chamfered
/// (the blend fills, `A·L + 2π·M`), and an elliptic hole through a plate, its top rim rounded or
/// chamfered, a countersink (the blend takes `A·L + 2π·M`). Seen from the material the outline
/// turns the other way, so its offset is regular at any size.
pub(super) fn elliptic_foot_and_hole(r: &mut Rng) -> Drawn {
    let e = draw_ellipse(r);
    let fillet = r.next_u64().is_multiple_of(2);
    let hole = r.next_u64().is_multiple_of(2);
    let size = r.range(0.3, 2.0);
    let len = e.length();
    let (span, low) = (2.0 * e.a + 10.0, -4.0);
    let plate = axis_box([-span, -span, low], [span, span, 0.0]);
    let plate_v = 4.0 * span * span * -low;
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let t = r.range(0.0, TAU);
    let (p, ..) = e.at(t);
    let (base, volume, truth, at) = if hole {
        let well = elliptic_prism(e, low - 1.0, 1.0 - low + 1.0);
        let base = Shape::bool(Op::Difference, plate, well);
        let v = plate_v - PI * e.a * e.b * -low - swept(fillet, size, len, -1.0);
        let truth = truth(e, 0.0, fillet, size, 1.0, -1.0, base.clone());
        (base, v, truth, [p[0], p[1], 0.0])
    } else {
        let h = 6.0;
        let boss = elliptic_prism(e, 0.0, h);
        let base = Shape::bool(Op::Union, plate, boss);
        let v = plate_v + PI * e.a * e.b * h + swept(fillet, size, len, -1.0);
        let truth = truth(e, 0.0, fillet, size, -1.0, -1.0, base.clone());
        (base, v, truth, [p[0], p[1], 0.0])
    };
    let exact = Exact {
        result_volume: Some(volume),
        chain: Some(vec![Step::Act(blend(act, vec![at], size, vec![]))]),
        truth: Some(truth),
        variant: Some("fillets/elliptic-and-spline-rims"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tube formula against a jittered sample of each truth, about the edge, and the perimeter
    /// of a circle.
    #[test]
    fn elliptic_blends_take_and_fill_their_closed_forms() {
        let circle = Ellipse { a: 5.0, b: 5.0 };
        assert!((circle.length() - TAU * 5.0).abs() < 1e-12);
        let e = Ellipse { a: 8.0, b: 5.0 };
        let len = e.length();
        let mut jitter = Rng::new(12);
        // (fillet, size, up, inward): a rim round, a rim chamfer at b²/a, a foot round, a
        // countersink.
        for (fillet, size, up, inward) in [
            (true, 1.5, 1.0, 1.0),
            (false, e.tightest(), 1.0, 1.0),
            (true, 1.5, -1.0, -1.0),
            (false, 1.5, 1.0, -1.0),
        ] {
            // The material: inside the ellipse below z = 0 for a rim; outside it, below z = 0
            // for a hole, or above z = 0 for a boss over a floor below (flipped so the floor is z = 0).
            let base: Shape = match (up > 0.0, inward > 0.0) {
                (true, true) => elliptic_prism(e, -6.0, 6.0).into(),
                (true, false) => Shape::bool(
                    Op::Difference,
                    axis_box([-20.0, -20.0, -6.0], [20.0, 20.0, 0.0]),
                    elliptic_prism(e, -7.0, 8.0),
                ),
                _ => Shape::bool(
                    Op::Union,
                    axis_box([-20.0, -20.0, -6.0], [20.0, 20.0, 0.0]),
                    elliptic_prism(e, 0.0, 6.0),
                ),
            };
            let truth = truth(e, 0.0, fillet, size, up, inward, base.clone());
            // Sample a band about the ellipse in elliptic coordinates: (λ e(t), z), λ near 1.
            let (n0, n1, n2) = (12, 256, 12);
            let (l0, l1) = (1.0 - 1.2 * size / e.b, 1.0 + 1.2 * size / e.b);
            let (z0, z1) = (-1.2 * size, 1.2 * size);
            let mut got = 0.0;
            for i in 0..n0 {
                for j in 0..n1 {
                    for k in 0..n2 {
                        let l = l0 + (i as f64 + jitter.range(0.0, 1.0)) * (l1 - l0) / n0 as f64;
                        let t = (j as f64 + jitter.range(0.0, 1.0)) * TAU / n1 as f64;
                        let z = z0 + (k as f64 + jitter.range(0.0, 1.0)) * (z1 - z0) / n2 as f64;
                        let (p, ..) = e.at(t);
                        let q = [l * p[0], l * p[1], z];
                        if truth.contains(q) != crate::oracle::contains(&base, q) {
                            // The map's Jacobian is λ·a·b.
                            got += l * e.a * e.b;
                        }
                    }
                }
            }
            got *= (l1 - l0) * TAU * (z1 - z0) / (n0 * n1 * n2) as f64;
            let want = swept(fillet, size, len, inward);
            assert!(
                (got - want).abs() < 0.04 * want,
                "{fillet} {up} {inward}: {got} {want}"
            );
        }
    }
}
