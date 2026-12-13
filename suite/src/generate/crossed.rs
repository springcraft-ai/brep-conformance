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
    /// contact stands at `z = −ρ sin θ` and the edge at `−A sin θ`, `−r sin θ` apart (sin θ is
    /// negative past π), so `A·r·∫(−sin θ) dθ = A·r(cos hi + 1)`, and `t` mirrors it.
    pub(super) fn strips(&self, hi: f64) -> f64 {
        2.0 * A * self.r * (hi.pcos() + 1.0)
    }

    /// The ball's sweep from `lo` to `hi`, taking or filling.
    fn sweep(&self, lo: f64, hi: f64, pieces: usize, fill: bool) -> swept::Sweep {
        let spine = swept::Spine::sample(
            |psi| {
                let (c, d, _, s) = self.spine(psi);
                (c, d, s)
            },
            lo,
            hi,
            pieces,
            false,
        );
        swept::Sweep {
            spine,
            // The farthest point of a section is on the edge, under r√2 from the centre.
            section: swept::Section::Round {
                radius: self.r,
                reach: self.r * std::f64::consts::SQRT_2 * 1.01,
            },
            fill,
        }
    }

    fn truth(&self, base: Shape, hi: f64, fill: bool) -> swept::Truth {
        swept::Truth {
            base,
            sweeps: vec![self.sweep(PI, hi, 1024, fill)],
            cut: vec![],
            join: vec![],
        }
    }

    /// The section the round takes (or fills) at `psi`, in the plane square to the centre's path,
    /// and its first moment about the centre, in polar coordinates about the centre: each ray
    /// between the ball's two contacts runs from the ball to `w` or to `t`, split at the direction
    /// of the edge's point in the plane. The ray `c + λu` leaves the material where
    /// `(x − A)² + y² = A²` (on `w`) or `(x − A)² + z² = A²` (on `t`), at the nearer root.
    pub(super) fn section(&self, psi: f64) -> (f64, Vec3) {
        let (c, d, _, [m0, m1]) = self.spine(psi);
        let n = |v: Vec3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let dt = |a: Vec3, b: Vec3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let t = d.map(|x| x / n(d));
        let k = dt(m0, m1);
        let off = [0, 1, 2].map(|i| m1[i] - k * m0[i]);
        let e2 = off.map(|x| x / n(off));
        let theta = n(off).patan2(k);
        let edge = |th: f64| {
            let (s, co) = th.psin_cos();
            [A + A * co, A * s, -A * s]
        };
        let at = swept::brent(
            |th| dt([0, 1, 2].map(|i| edge(th)[i] - c[i]), t),
            psi - 0.7,
            psi + 0.7,
            1e-15,
        )
        .expect("the edge crosses the plane");
        let to_edge = [0, 1, 2].map(|i| edge(at)[i] - c[i]);
        let split = dt(to_edge, e2).patan2(dt(to_edge, m0));
        let dir = |a: f64| {
            let (s, co) = a.psin_cos();
            [0, 1, 2].map(|i| co * m0[i] + s * e2[i])
        };
        let len = |a: f64, k: usize| {
            let u = dir(a);
            let (px, pk) = (c[0] - A, c[k]);
            let qa = u[0] * u[0] + u[k] * u[k];
            let qb = px * u[0] + pk * u[k];
            let qc = px * px + pk * pk - A * A;
            (-qb - (qb * qb - qa * qc).max(0.0).sqrt()) / qa
        };
        let r = self.r;
        let (mut area, mut moment) = (0.0, [0.0; 3]);
        for (lo, hi, k) in [(0.0, split, 1), (split, theta, 2)] {
            area += swept::gauss(&|a: f64| (len(a, k).ppowi(2) - r * r) / 2.0, lo, hi, 4);
            for (m, slot) in moment.iter_mut().enumerate() {
                *slot += swept::gauss(
                    &|a: f64| (len(a, k).ppowi(3) - r * r * r) / 3.0 * dir(a)[m],
                    lo,
                    hi,
                    4,
                );
            }
        }
        (area, moment)
    }

    /// What the round takes from `lo` to `hi`, by the tube formula over [`Crossed::section`].
    pub(super) fn tube(&self, lo: f64, hi: f64, panels: usize) -> f64 {
        swept::gauss(
            &|psi: f64| {
                let (_, d1, d2, _) = self.spine(psi);
                let (a, m) = self.section(psi);
                let speed = (d1[0] * d1[0] + d1[1] * d1[1] + d1[2] * d1[2]).sqrt();
                a * speed - (m[0] * d2[0] + m[1] * d2[1] + m[2] * d2[2]) / speed
            },
            lo,
            hi,
            panels,
        )
    }
}

/// The edge's length from its tangent end at θ = π to `th`: `A∫√(sin²θ + 2cos²θ) dθ`.
fn edge_length(th: f64) -> f64 {
    swept::gauss(
        &|t: f64| {
            let (s, c) = t.psin_cos();
            A * (s * s + 2.0 * c * c).sqrt()
        },
        PI,
        th,
        8,
    )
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
/// face by the canal surface's element, less the strips on the cylinders. The convex and the
/// concave, each to one end and to both, are taken in turn.
pub(super) fn round_dying_where_its_faces_touch(r: &mut Rng) -> Drawn {
    let [side, ends] = r.turns([2, 2]);
    let (convex, both) = (side == 0, ends == 1);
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

/// The pieces the variable round's limits are drawn in, along the centre's path.
const PIECES: usize = 16;

/// The angle about `w`'s axis of the centre of the ball whose radius `r` the edge point at angle
/// `phi` sets. The contract stands that ball abreast of its chain point: its centre
/// `(A + a cos θ, a sin θ, −a sin θ)`, with `a = A + r`, lies in the plane square to the edge at
/// `phi`, whose tangent is along `(−sin φ, cos φ, −cos φ)`. So
/// `2 cos φ sin θ − sin φ cos θ = (A / a) sin φ cos φ`, solved on the branch near `phi`.
fn abreast(phi: f64, r: f64) -> f64 {
    let (s, c) = phi.psin_cos();
    let delta = s.patan2(2.0 * c);
    // `delta` comes back in (−π, π]; the edge runs from π on, so take its turn nearest `phi`.
    let delta = delta + TAU * ((phi - delta) / TAU).round();
    delta + (A / (A + r) * s * c / (2.0 * c).hypot(s)).pasin()
}

/// [`round_dying_where_its_faces_touch`] by `fillet_variable`, its radius changing evenly with
/// length along the edge from 1 to 2.5 (or 2.5 to 1), named from the tangent end or from the
/// other. The contract fixes where the round meets each face: along the line where the foot of
/// the ball's centre falls, the ball whose radius `r` the edge point at angle φ sets standing
/// abreast of that point, its centre in the plane square to the edge there and `r` from both
/// cylinders, `(A + (A + r) cos θ, (A + r) sin θ, −(A + r) sin θ)` with θ from [`abreast`]. So it
/// meets `w` at `(A + A cos θ, A sin θ, −(A + r) sin θ)` and `t` at
/// `(A + A cos θ, (A + r) sin θ, −A sin θ)`, tangentially. The surface between is open within limits: at each point the result lies
/// between the edge rounded at the least and at the greatest radius the ball has within 2.5 (the
/// larger radius) along the edge. The limits are drawn in pieces along the centre's path, each
/// rounded at the least and at the greatest radius within 2.5 of the piece, and 0.25 more for the
/// pieces' own planes; the volumes bound the result's by the tube formula over each piece at
/// those radii. The convex and the concave, to one end and to both, growing and shrinking, are
/// taken in turn.
pub(super) fn variable_round_dying_where_its_faces_touch(r: &mut Rng) -> Drawn {
    let [side, ends, way] = r.turns([2, 2, 2]);
    let (convex, both, grows) = (side == 0, ends == 1, way == 0);
    let from_tangent = r.next_u64().is_multiple_of(2);
    let radii = if grows { [1.0, 2.5] } else { [2.5, 1.0] };
    let (base, base_v, _) = crossed_base(convex, both);
    let (sound, from) = variable_dying(base.clone(), base_v, convex, both, radii, from_tangent);
    let th = PI + r.range(0.3, 0.7) * (if both { PI } else { FRAC_PI_2 });
    let (s, c) = th.psin_cos();
    let feature = Feature {
        act: Act::FilletVariable,
        points: vec![[A + A * c, A * s, -A * s], from],
        size: radii[0],
        pull: None,
        radii: vec![radii[1]],
        matrix: None,
    };
    let exact = Exact {
        chain: Some(vec![Step::Act(feature)]),
        sound: Some(sound),
        variant: Some("fillets/dies-out-where-its-faces-touch"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The variable round's sound limits, and the point naming its `from` end.
pub(super) fn variable_dying(
    base: Shape,
    base_v: f64,
    convex: bool,
    both: bool,
    [r_from, r_to]: [f64; 2],
    from_tangent: bool,
) -> (Sound, Vec3) {
    let hi = if both { TAU } else { 1.5 * PI };
    let total = edge_length(hi);
    let from = if from_tangent {
        [0.0; 3]
    } else if both {
        [2.0 * A, 0.0, 0.0]
    } else {
        [A, -A, A]
    };
    // The radius at length `l` from the tangent end at θ = π.
    let radius = |l: f64| {
        let f = if from_tangent {
            l / total
        } else {
            1.0 - l / total
        };
        r_from + (r_to - r_from) * f.clamp(0.0, 1.0)
    };
    let reach = r_from.max(r_to) + 0.25;
    let side = if convex { 1.0 } else { -1.0 };
    let mut contacts = Vec::new();
    for k in 1..12 {
        let phi = PI + (hi - PI) * k as f64 / 12.0;
        let r = radius(edge_length(phi));
        let rho = A + r;
        let (s, c) = abreast(phi, r).psin_cos();
        contacts.push(([A + A * c, A * s, -rho * s], [-c * side, -s * side, 0.0]));
        contacts.push(([A + A * c, rho * s, -A * s], [-c * side, 0.0, s * side]));
    }
    let (mut least_taken, mut most_taken) = (0.0, 0.0);
    let (mut small, mut large) = (Vec::new(), Vec::new());
    for i in 0..PIECES {
        let lo = PI + (hi - PI) * i as f64 / PIECES as f64;
        let up = PI + (hi - PI) * (i + 1) as f64 / PIECES as f64;
        let (a, b) = (
            radius((edge_length(lo) - reach).max(0.0)),
            radius((edge_length(up) + reach).min(total)),
        );
        let (rmin, rmax) = (a.min(b), a.max(b));
        least_taken += Crossed { r: rmin }.tube(lo, up, 4);
        most_taken += Crossed { r: rmax }.tube(lo, up, 4);
        small.push(Crossed { r: rmin }.sweep(lo, up, 64, !convex));
        large.push(Crossed { r: rmax }.sweep(lo, up, 64, !convex));
    }
    let limit = |sweeps: Vec<swept::Sweep>| {
        Box::new(swept::Truth {
            base: base.clone(),
            sweeps,
            cut: vec![],
            join: vec![],
        })
    };
    // The convex round takes more at the larger radius, so every result holds what the larger
    // leaves; the concave one fills more, and every result holds what the smaller fills.
    let (inner, outer, least, most) = if convex {
        (
            limit(large),
            limit(small),
            base_v - most_taken,
            base_v - least_taken,
        )
    } else {
        (
            limit(small),
            limit(large),
            base_v + least_taken,
            base_v + most_taken,
        )
    };
    let sound = Sound {
        least,
        most,
        betti: [1, 0, 0],
        contacts,
        limits: Some(Limits::Swept { inner, outer }),
        ..Default::default()
    };
    (sound, from)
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
        // The variable round's larger limit, by the same working.
        near(
            "r 2.5",
            Crossed { r: 2.5 }.taken(1.5 * PI),
            4.102_241_919,
            1e-9,
        );
    }

    /// The strips the round takes from the cylinders, by quadrature over the unrolled face `w`:
    /// at each angle about `w`'s axis, the ruling from the edge to the contact, which is the foot
    /// on `w` of the ball's centre (its angle about the axis and its own z). Both strips are
    /// positive and grow with the edge's length.
    #[test]
    fn the_strips_are_the_rulings_between_edge_and_contact() {
        for r in [1.0, 2.0, 2.5] {
            let c = Crossed { r };
            for hi in [1.5 * PI, TAU] {
                let ruling = |psi: f64| {
                    let (p, ..) = c.spine(psi);
                    let th = p[1].patan2(p[0] - A);
                    let edge = -A * th.psin();
                    (p[2] - edge).abs()
                };
                // The centre's angle about the axis is its own parameter, so dθ = dψ.
                let quad = A * swept::integrate(ruling, PI, hi);
                near("strip", c.strips(hi), 2.0 * quad, 1e-12);
                assert!(c.strips(hi) > 0.0);
            }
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

    /// The tube formula over the polar sections agrees with the divergence theorem's volume.
    #[test]
    fn the_sections_meet_the_flux() {
        for r in [1.0, 2.0, 2.5] {
            let c = Crossed { r };
            let tube = c.tube(PI, 1.25 * PI, 16) + c.tube(1.25 * PI, 1.5 * PI, 16);
            near("tube", tube, c.taken(1.5 * PI), 1e-10);
        }
    }

    /// The variable round's limits: its least and most volumes lie between the exact rounds' at 1
    /// and at 2.5, apart; the contacts lie on the cylinders.
    #[test]
    fn the_variable_rounds_limits_hold() {
        for (convex, both) in [(true, false), (false, false), (true, true), (false, true)] {
            for from_tangent in [true, false] {
                let (base, v, _) = crossed_base(convex, both);
                let (s, _) = variable_dying(base, v, convex, both, [1.0, 2.5], from_tangent);
                let a = crossed_result(1.0, convex, both).0;
                let b = crossed_result(2.5, convex, both).0;
                let (lo, hi) = (a.min(b), a.max(b));
                assert!(lo <= s.least && s.least < s.most && s.most <= hi);
                for (p, _) in &s.contacts {
                    let on_w = (p[0] - A).hypot(p[1]);
                    let on_t = (p[0] - A).hypot(p[2]);
                    assert!((on_w - A).abs() < 1e-12 || (on_t - A).abs() < 1e-12);
                }
            }
        }
    }

    /// The ball a chain point sets stands abreast of it: its centre lies in the plane square to the
    /// edge there, `A + r` from both axes, and at the edge point itself where the radius is nil.
    #[test]
    fn the_ball_stands_abreast_of_its_chain_point() {
        for r in [1.0, 1.7, 2.5] {
            for k in 0..=40 {
                let phi = PI + PI * k as f64 / 40.0;
                let th = abreast(phi, r);
                assert!((th - phi).abs() < FRAC_PI_2, "branch at {phi}: {th}");
                let a = A + r;
                let (s, c) = th.psin_cos();
                let centre = [A + a * c, a * s, -a * s];
                near("w", (centre[0] - A).hypot(centre[1]), a, 1e-14);
                near("t", (centre[0] - A).hypot(centre[2]), a, 1e-14);
                let (sp, cp) = phi.psin_cos();
                let edge = [A + A * cp, A * sp, -A * sp];
                let along = [-sp, cp, -cp];
                let off: f64 = (0..3).map(|i| (centre[i] - edge[i]) * along[i]).sum();
                near("square", off, 0.0, 1e-13);
            }
            // At the tangent end and at the far end the plane is the edge's own symmetry plane.
            near("start", abreast(PI, r), PI, 1e-15);
            near("end", abreast(TAU, r), TAU, 1e-15);
            near("half", abreast(1.5 * PI, r), 1.5 * PI, 1e-15);
        }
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
