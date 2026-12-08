//! A round that dies out where its two faces become tangent at the end of its edge: two cylinders
//! of one radius crossing square to each other, both tangent to the plane x = 0 at the origin.

use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use crate::swept;

/// The cylinders' radius.
const A: f64 = 5.0;
/// The block the cylinders are cut from: x from −6, y in [−12, 6], z in [−6, 12].
const LO: Vec3 = [-6.0, -12.0, -6.0];
const HI_YZ: [f64; 2] = [6.0, 12.0];

/// The round of radius `r` along the edge where two cylinders of radius `A` meet: `w` about the
/// line x = A, y = 0 along z, and `t` about the line x = A, z = 0 along y, the solid outside both
/// on the side y < 0, z > 0. They cross in the quarter ellipse `(A + A cos θ, A sin θ, −A sin θ)`,
/// θ from π at the origin, where both are tangent to each other and to the plane x = 0, to 3π/2 on
/// the plane x = A, and on to 2π, where both are tangent to the plane x = 2A. The ball's centre
/// runs where the cylinders of radius `ρ = A + r` about the same axes meet,
/// `c(ψ) = (A + ρ cos ψ, ρ sin ψ, −ρ sin ψ)`; it touches `w` along `(−cos ψ, −sin ψ, 0)` and `t`
/// along `(−cos ψ, 0, sin ψ)`, both square to `c′`, and the angle between them closes to nothing
/// at ψ = π (and 2π): there the round dies out to the point where the cylinders touch.
#[derive(Clone, Copy, Debug)]
pub(super) struct Crossed {
    pub r: f64,
}

impl Crossed {
    /// The centre and its first two derivatives at `psi`, and the unit directions to `w`'s and
    /// `t`'s contacts.
    pub(super) fn spine(&self, psi: f64) -> (Vec3, Vec3, Vec3, [Vec3; 2]) {
        let rho = A + self.r;
        let (s, c) = psi.psin_cos();
        (
            [A + rho * c, rho * s, -rho * s],
            [-rho * s, rho * c, -rho * c],
            [-rho * c, -rho * s, rho * s],
            [[-c, -s, 0.0], [-c, 0.0, s]],
        )
    }

    /// What the round takes from π to `hi`, by the divergence theorem with the field (0, 0, z),
    /// whose divergence is 1. The region between the ball's sweep and the edge is bounded by the
    /// round, the strips of `w` and `t` between their contacts and the edge, and the end plane
    /// x = A where the edge is cut there. `w` and the end plane stand upright and carry no flux.
    /// The round's outward normal points to the ball's centre, so it carries less the flux
    /// [`swept::round_flux_z`] gives. On `t`, at its angle α, the point `(A + A cos α, y, −A sin α)`
    /// with the outward normal `(−cos α, 0, sin α)` toward its axis, `z n_z = −A sin² α`, and the
    /// strip runs from the contact, `y = ρ sin α`, to the edge, `y = A sin α`, `−r sin α` long:
    /// `A² r ∫ sin³ α dα`, which is `A² r [cos³α/3 − cos α]`.
    pub(super) fn taken(&self, hi: f64) -> f64 {
        let r = self.r;
        let round = swept::integrate(
            |psi| {
                let (c, d1, d2, [m0, m1]) = self.spine(psi);
                swept::round_flux_z(r, c, d1, d2, m0, m1)
            },
            PI,
            hi,
        );
        let g = |a: f64| {
            let c = a.pcos();
            c * c * c / 3.0 - c
        };
        -round + A * A * r * (g(hi) - g(PI))
    }

    /// The round's own area from π to `hi`.
    pub(super) fn round_area(&self, hi: f64) -> f64 {
        swept::round_area(
            self.r,
            |psi| {
                let (_, d1, d2, [m0, m1]) = self.spine(psi);
                (d1, d2, m0, m1)
            },
            PI,
            hi,
        )
    }

    /// The strips the round takes from `w` and from `t`, from π to `hi`: on `w` at angle θ the
    /// contact stands at `z = −ρ sin θ` and the edge at `−A sin θ`, so `A·r·∫(−sin θ) dθ`, and `t`
    /// mirrors it.
    pub(super) fn strips(&self, hi: f64) -> f64 {
        2.0 * A * self.r * (-hi.pcos() - 1.0)
    }

    fn truth(&self, base: Shape, hi: f64, fill: bool) -> swept::Truth {
        let spine = swept::Spine::sample(
            |psi| {
                let (c, d, _, s) = self.spine(psi);
                (c, d, s)
            },
            PI,
            hi,
            1024,
            false,
        );
        swept::Truth {
            base,
            sweeps: vec![swept::Sweep {
                spine,
                // The farthest point of a section is on the edge, under r√2 from the centre.
                section: swept::Section::Round {
                    radius: self.r,
                    reach: self.r * std::f64::consts::SQRT_2 * 1.01,
                },
                fill,
            }],
            cut: vec![],
            join: vec![],
        }
    }
}

/// The two cylinders and the slabs beside them that, cut from the block, leave its part past
/// x = 0 outside both: `w`'s cylinder with the box over x in [0, 2A], y ≥ 0, and `t`'s with the
/// box under it, z ≤ 0.
fn cutters() -> Shape {
    let w = Primitive::Cylinder {
        frame: Frame::at([A, 0.0, LO[2] - 1.0]),
        radius: A,
        height: HI_YZ[1] - LO[2] + 2.0,
    };
    let t = rod([A, LO[1] - 1.0, 0.0], [A, HI_YZ[0] + 1.0, 0.0], A);
    let w_box = axis_box(
        [0.0, 0.0, LO[2] - 1.0],
        [2.0 * A, HI_YZ[0] + 1.0, HI_YZ[1] + 1.0],
    );
    let t_box = axis_box(
        [0.0, LO[1] - 1.0, LO[2] - 1.0],
        [2.0 * A, HI_YZ[0] + 1.0, 0.0],
    );
    Shape::bool(
        Op::Union,
        Shape::bool(Op::Union, w, w_box),
        Shape::bool(Op::Union, t, t_box),
    )
}

/// The solid with the convex edge (the block less the cutters), or with the concave one (the
/// block's part in the cutters), for the edge to its tangent end alone (the block to x = A, the
/// edge cut there) or to both (the block to x = 2A + 6, both ends tangent); its volume and area.
///
/// The convex solid holds the block, less over x in [0, X] the cutters, `18² − (12 − q)²` a unit
/// length with `q = √(2Ax − x²)`, so `∫(12 − q)² dx` there with `∫q dx` a quarter or a half disc
/// and `∫q² dx` `2A³/3` or `4A³/3`. Its faces: the block's square ends and long sides, the side
/// y = −12 and the top z = 12 past x = 0 `∫(12 − q) dx`, the face x = 0 (and x = 2A) the square
/// less the quadrant `12²`, the end x = A `(12 − A)²`, and each cylinder: on `w` at angle θ from
/// z = A|sin θ| to 12, `A∫(12 − A|sin θ|) dθ`. The concave solid is the rest of the block over x
/// in [0, X]: what the convex one lacks there, and the faces of the cutters in the block.
fn crossed_base(convex: bool, both: bool) -> (Shape, f64, f64) {
    let (x_hi, len) = if both {
        (2.0 * A + 6.0, 2.0 * A)
    } else {
        (A, A)
    };
    let block = axis_box(LO, [x_hi, HI_YZ[0], HI_YZ[1]]);
    let side = HI_YZ[0] - LO[1];
    // ∫q dx and ∫q² dx over [0, len].
    let (q1, q2) = if both {
        (PI * A * A / 2.0, 4.0 * A.ppowi(3) / 3.0)
    } else {
        (PI * A * A / 4.0, 2.0 * A.ppowi(3) / 3.0)
    };
    let kept = 144.0 * len - 24.0 * q1 + q2;
    // Each cylinder's face past the edge, and the strip of the side y = −12 (or top z = 12).
    let (arc, sin_sum) = if both { (PI, 2.0) } else { (FRAC_PI_2, 1.0) };
    let cyl = A * (12.0 * arc - A * sin_sum);
    let strip = 12.0 * len - q1;
    let quadrant_face = side * side - 144.0;
    if convex {
        let before = side * side * 6.0;
        let after = if both { side * side * 6.0 } else { 0.0 };
        let v = before + kept + after;
        // The ends x = −6 (and x = 2A + 6); the four long sides over x < 0 (and x > 2A); the two
        // past x = 0; the face x = 0 (and x = 2A); the end x = A; the cylinders.
        let ends = side * side * if both { 2.0 } else { 1.0 };
        let long = 4.0 * side * 6.0 * if both { 2.0 } else { 1.0 };
        let flats = quadrant_face * if both { 2.0 } else { 1.0 };
        let end = if both { 0.0 } else { (12.0 - A) * (12.0 - A) };
        let a = ends + long + 2.0 * strip + flats + end + 2.0 * cyl;
        (Shape::bool(Op::Difference, block, cutters()), v, a)
    } else {
        let v = side * side * len - kept;
        // The faces x = 0 and x = X (less the quadrant where it is the convex solid's), the long
        // sides y = 6 and z = −6 whole, y = −12 and z = 12 from the cylinders' traces, and the
        // cylinders.
        let near_end = quadrant_face;
        let far_end = if both {
            quadrant_face
        } else {
            side * side - (12.0 - A) * (12.0 - A)
        };
        let whole = 2.0 * side * len;
        let partial = 2.0 * (6.0 * len + q1);
        let a = near_end + far_end + whole + partial + 2.0 * cyl;
        let piece = axis_box([0.0, LO[1], LO[2]], [len, HI_YZ[0], HI_YZ[1]]);
        (Shape::bool(Op::Intersection, piece, cutters()), v, a)
    }
}

/// The result's volume and area: the convex solid less what the round takes, or the concave one
/// with it filled. Either loses the strips on both cylinders and gains the round's face; where the
/// edge is cut by the end x = A, the convex solid's end loses the round's square section there,
/// `(1 − π/4)r²`, and the concave solid's fill ends on it as a new face.
pub(super) fn crossed_result(r: f64, convex: bool, both: bool) -> (f64, f64) {
    let c = Crossed { r };
    let hi = if both { TAU } else { 1.5 * PI };
    let (_, v, a) = crossed_base(convex, both);
    let swept = c.taken(hi);
    let end = if both { 0.0 } else { r * r * (1.0 - FRAC_PI_4) };
    let face = c.round_area(hi) - c.strips(hi);
    if convex {
        (v - swept, a + face - end)
    } else {
        (v + swept, a + face + end)
    }
}

/// A round that dies out where its two faces become tangent at the end of its edge: the edge where
/// two cylinders of radius 5 cross, square to each other and both tangent to the plane x = 0 at
/// the origin, rounded `r` (2, or 1 to 2.5). The convex solid is the block x ≥ −6, y in [−12, 6],
/// z in [−6, 12] that keeps past x = 0 only what lies outside both cylinders on the side y < 0,
/// z > 0; the concave one is the block's part within the cylinders and the slabs beside them, the
/// space round the first. The block ends at x = 5, cutting the edge square to it on the way, or
/// runs on to x = 16, past x = 10 where the cylinders touch again and the round dies out at both
/// ends. The ball's centres follow a quarter (or half) ellipse in closed form; the volume is the
/// divergence theorem over the region between the ball's sweep and the edge, the area the round's
/// face by the canal surface's element, less the strips on the cylinders.
pub(super) fn round_dying_where_its_faces_touch(r: &mut Rng) -> Drawn {
    let convex = r.next_u64().is_multiple_of(2);
    let both = r.next_u64().is_multiple_of(2);
    let rad = if r.next_u64().is_multiple_of(2) {
        2.0
    } else {
        r.range(1.0, 2.5)
    };
    let (base, ..) = crossed_base(convex, both);
    let (volume, area) = crossed_result(rad, convex, both);
    let hi = if both { TAU } else { 1.5 * PI };
    let truth = Crossed { r: rad }.truth(base.clone(), hi, !convex);
    // A point of the edge, clear of its ends.
    let th = PI + r.range(0.3, 0.7) * (hi - PI);
    let (s, c) = th.psin_cos();
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[A + A * c, A * s, -A * s]],
            rad,
            vec![],
        ))]),
        truth: Some(truth),
        variant: Some("fillets/dies-out-where-its-faces-touch"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(what: &str, got: f64, want: f64, tol: f64) {
        assert!(
            (got - want).abs() <= tol * want.abs().max(1.0),
            "{what}: {got} against {want}"
        );
    }

    /// The centre lies `A + r` from both axes, and the directions to the contacts point at them.
    #[test]
    fn the_ball_touches_both_cylinders() {
        let c = Crossed { r: 2.0 };
        for k in 1..20 {
            let psi = PI + PI * k as f64 / 20.0;
            let (p, d, _, [m0, m1]) = c.spine(psi);
            near("w", (p[0] - A).hypot(p[1]), A + 2.0, 1e-14);
            near("t", (p[0] - A).hypot(p[2]), A + 2.0, 1e-14);
            let q0 = [p[0] + 2.0 * m0[0], p[1] + 2.0 * m0[1]];
            near("on w", (q0[0] - A).hypot(q0[1]), A, 1e-14);
            let along = |m: Vec3| m[0] * d[0] + m[1] * d[1] + m[2] * d[2];
            near("square", along(m0), 0.0, 1e-14);
            near("square", along(m1), 0.0, 1e-14);
        }
    }

    /// The volume and the round's area against an independent working, a script in the scratch
    /// notes mirrored here: the tube formula with each section square to the centres' path, its
    /// area and first moment by the shoelace formula over a fine polygon of the ball's arc and
    /// the two cylinders' traces (found by root-finding), Richardson-extrapolated; and the round's
    /// area by a triangulated mesh. They agree to 3e-11.
    #[test]
    fn the_dying_round_keeps_the_worked_volume_and_area() {
        for (r, v, a) in [
            (1.0, 0.668_154_856_691, 8.806_758_177_666),
            (2.0, 2.641_163_027_643, 17.931_108_536_607),
            (3.0, 5.871_839_914_176, 27.373_051_076_736),
        ] {
            let c = Crossed { r };
            near("volume", c.taken(1.5 * PI), v, 3e-11);
            near("area", c.round_area(1.5 * PI), a, 3e-11);
            // The far half mirrors the near one in the plane x = A.
            near("both", c.taken(TAU), 2.0 * v, 3e-11);
            near("both area", c.round_area(TAU), 2.0 * a, 3e-11);
        }
    }

    /// The bases in closed form, and the convex and concave solids filling the block between
    /// them: their volumes add to the block's, their areas to the block's and twice the faces
    /// they share (the cylinders and the face x = 0, and x = 2A).
    #[test]
    fn the_bases_are_complements() {
        for both in [false, true] {
            let (_, vc, ac) = crossed_base(true, both);
            let (_, vk, ak) = crossed_base(false, both);
            let len = if both { 2.0 * A + 12.0 } else { A + 6.0 };
            near("volume", vc + vk, 324.0 * len, 1e-14);
            let block = 2.0 * (324.0 + 2.0 * 18.0 * len);
            let (cyl, flats) = if both {
                (60.0 * PI - 50.0, 360.0)
            } else {
                (30.0 * PI - 25.0, 180.0)
            };
            near("area", ac + ak, block + 2.0 * (2.0 * cyl + flats), 1e-14);
        }
        let (_, v, a) = crossed_base(true, false);
        near("worked volume", v, 2747.0 + 1.0 / 3.0 - 150.0 * PI, 1e-14);
        near("worked area", a, 1055.0 + 47.5 * PI, 1e-14);
    }

    /// The truth takes just past the ball's arc and leaves the ball.
    #[test]
    fn the_truth_holds_the_ball_and_not_the_spandrel() {
        for convex in [true, false] {
            let (base, ..) = crossed_base(convex, false);
            let c = Crossed { r: 2.0 };
            let truth = c.truth(base, 1.5 * PI, !convex);
            for k in 1..10 {
                let (p, _, _, [m0, m1]) = c.spine(PI + FRAC_PI_2 * k as f64 / 10.0);
                let mid = [0, 1, 2].map(|i| m0[i] + m1[i]);
                let n = (mid[0] * mid[0] + mid[1] * mid[1] + mid[2] * mid[2]).sqrt();
                let at = |f: f64| [0, 1, 2].map(|i| p[i] + mid[i] / n * f);
                assert_eq!(truth.contains(at(1.9)), convex);
                assert_eq!(truth.contains(at(2.1)), !convex);
            }
        }
    }
}
