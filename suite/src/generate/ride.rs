//! Rounds whose ball rides a rim, or may not: a concave root round whose underside ends at a
//! waist whose edge meets the root's end, where the ball rides nothing and the round runs straight
//! on, and the convex rim of a step that ends in a cusp, where the ball cannot ride and the round
//! runs straight on; and a floor round riding a hole's rim in a leaning hole and in a turned wall.

use super::curved::HoleRim;
use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use std::f64::consts::SQRT_2;

/// The radius of the waists that narrow the plate, and half the length of the edge between them.
const WAIST: f64 = 5.0;
const HALF: f64 = 15.0;

/// A plate `h` thick from `z0`: an end on x in [−30, 0], y in [−20, 20], and a bridge on to x = 40
/// for |y| ≤ 10, its two reflex corners rounded by the waists of radius 5 about (5, ±15). Each
/// waist leaves the end's inner side x = 0 along its tangent at y = ±15, so the bridge is
/// `30 − 2√(x(10 − x))` wide at x in [0, 5]. With `bridge_only`, the bridge alone, from x = 0.
fn waisted_plate(z0: f64, h: f64, bridge_only: bool) -> Primitive {
    let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
    let waist = |cy: f64, start: f64| Seg::Arc {
        center: [WAIST, cy],
        radius: WAIST,
        start,
        sweep: -FRAC_PI_2,
    };
    let mut lp = vec![
        waist(-HALF, PI),
        line([WAIST, -10.0], [40.0, -10.0]),
        line([40.0, -10.0], [40.0, 10.0]),
        line([40.0, 10.0], [WAIST, 10.0]),
        waist(HALF, -FRAC_PI_2),
    ];
    if bridge_only {
        lp.push(line([0.0, HALF], [0.0, -HALF]));
    } else {
        lp.extend([
            line([0.0, HALF], [0.0, 20.0]),
            line([0.0, 20.0], [-30.0, 20.0]),
            line([-30.0, 20.0], [-30.0, -20.0]),
            line([-30.0, -20.0], [0.0, -20.0]),
            line([0.0, -20.0], [0.0, -HALF]),
        ]);
    }
    Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, z0]),
        profile: Profile { loops: vec![lp] },
        height: h,
    }
}

/// `∫₀^r w(x)·L(x) dx`, `w = r − √(x(2r − x))` the height of a plain round's spandrel at `x` from
/// the wall and `L = 30 − 2√(x(10 − x))` the bridge's width there: what a straight round of the
/// edge x = 0 takes or fills before the waists cut it back. With `x = r(1 − cos θ)` both roots are
/// smooth to the ends.
pub(super) fn cut_back_round(r: f64) -> f64 {
    crate::swept::integrate(
        |t| {
            let (s, c) = t.psin_cos();
            let x = r * (1.0 - c);
            let width = 2.0 * HALF - 2.0 * (x * (2.0 * WAIST - x)).sqrt();
            (r - r * s) * width * r * s
        },
        0.0,
        FRAC_PI_2,
    )
}

/// The underside's strip that the run-on root round covers: `∫₀^r L(x) dx`, with `x = r(1 − cos θ)`
/// so that the root in `L` is smooth to the ends.
fn run_on_strip(r: f64) -> f64 {
    crate::swept::integrate(
        |t| {
            let (s, c) = t.psin_cos();
            let x = r * (1.0 - c);
            (2.0 * HALF - 2.0 * (x * (2.0 * WAIST - x)).sqrt()) * r * s
        },
        0.0,
        FRAC_PI_2,
    )
}

/// The run-on root round's own area: its quarter cylinder, `r·dθ` round the arc times the bridge's
/// width `L(x)` where the arc stands, `x = r(1 − cos θ)` out from the lug's side.
fn run_on_round_area(r: f64) -> f64 {
    crate::swept::integrate(
        |t| {
            let x = r * (1.0 - t.pcos());
            (2.0 * HALF - 2.0 * (x * (2.0 * WAIST - x)).sqrt()) * r
        },
        0.0,
        FRAC_PI_2,
    )
}

/// The face a waist's cylinder gains below the underside where it cuts the run-on round back: the
/// spandrel's height `w(x) = r − √(x(2r − x))` along the waist's arc, `x = 5(1 − cos α)` out from
/// the lug's side, to where `x = r`.
fn run_on_cap(r: f64) -> f64 {
    crate::swept::integrate(
        |a| {
            let x = WAIST * (1.0 - a.pcos());
            (r - (x * (2.0 * r - x)).max(0.0).sqrt()) * WAIST
        },
        0.0,
        (1.0 - r / WAIST).pacos(),
    )
}

/// The draft's lug: a plate z in [0, 10] waisted by cylinders of radius 5 about (5, ±15), with a
/// lug x in [−30, 0], z in [−10, 0] under its end. The lug's side meets the bridge's underside in
/// a concave edge from y = −15 to 15, which ends at (0, ±15, 0), where each waist's convex bottom
/// edge meets it: the convexity changes at that vertex and the chain stops. Rounded 2. For
/// |y| > 11 the underside under the ball has ended at the waist's bottom edge, but that edge meets
/// the vertex where the chain ends, and by the contract the ball rides no edge that meets there: at
/// that vertex the corner table decides, and with one named edge the round runs straight on and is
/// cut by the face at its end, the waist's cylinder. The round fills the plain spandrel under the
/// bridge, cut back by the waists: [`cut_back_round`]. Before the round the solid holds
/// 32500 − 125π, its faces 7500 + 25π: the plate's `2·(2050 − 12.5π) + 10·(200 + 5π)` and the
/// lug's 3800, less the 1200 they share twice. The round takes a strip `r` high and 30 wide from
/// the lug's side and [`run_on_strip`] from the underside, and adds its own area and a cap on each
/// waist.
pub(super) fn tangent_run_on(r: &mut Rng) -> Drawn {
    let rad = 2.0;
    let base = Shape::bool(
        Op::Union,
        waisted_plate(0.0, 10.0, false),
        axis_box([-30.0, -20.0, -10.0], [0.0, 20.0, 0.0]),
    );
    let spandrel = Shape::bool(
        Op::Difference,
        axis_box([0.0, -21.0, -rad], [rad, 21.0, 0.0]),
        rod([rad, -22.0, -rad], [rad, 22.0, -rad], rad),
    );
    // The bridge's plan, below the underside, holds what the waists leave of the spandrel.
    let fill = Shape::bool(Op::Intersection, spandrel, waisted_plate(-rad, rad, true));
    let want = Shape::bool(Op::Union, base.clone(), fill);
    let volume = 32500.0 - 125.0 * PI + cut_back_round(rad);
    let area = 7500.0 + 25.0 * PI - 2.0 * HALF * rad - run_on_strip(rad)
        + run_on_round_area(rad)
        + 2.0 * run_on_cap(rad);
    let y = r.range(-10.0, 10.0);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[0.0, y, 0.0]],
            rad,
            vec![],
        ))]),
        variant: Some("fillets/tangent-run-on-into-other-convexity"),
        ..Default::default()
    };
    (base, want, exact)
}

/// The same plate with its end cut down to z = 5: the step's wall x = 0 meets the bridge's top in a
/// convex rim from y = −15 to 15, which meets each waist's top arc at (0, ±15, 10) in a cusp, so
/// they are not one chain. Rounded 2, the ball is inside the material and cannot reach the waist's
/// convex top edge, so it rides nothing: the round runs straight on and the waists cut it back. The
/// result is the solid less the round's straight spandrel; before the round it holds
/// 14500 − 125π, its faces 5700 + 25π: the low plate's `2·(2050 − 12.5π) + 5·(200 + 5π)` and the
/// bridge's `2·(850 − 12.5π) + 5·(120 + 5π)`, less the bridge's plan they share twice. As for the
/// lug, the round takes a strip `r` high and 30 wide from the step's wall and [`run_on_strip`]
/// from the top, adds its own area, and takes a cap from each waist.
pub(super) fn rim_round_ending_at_a_cusp(r: &mut Rng) -> Drawn {
    let rad = 2.0;
    let base = Shape::bool(
        Op::Union,
        waisted_plate(0.0, 5.0, false),
        waisted_plate(5.0, 5.0, true),
    );
    let spandrel = Shape::bool(
        Op::Difference,
        axis_box([-1.0, -21.0, 10.0 - rad], [rad, 21.0, 11.0]),
        rod([rad, -22.0, 10.0 - rad], [rad, 22.0, 10.0 - rad], rad),
    );
    let want = Shape::bool(Op::Difference, base.clone(), spandrel);
    let volume = 14500.0 - 125.0 * PI - cut_back_round(rad);
    let area = 5700.0 + 25.0 * PI - 2.0 * HALF * rad - run_on_strip(rad) + run_on_round_area(rad)
        - 2.0 * run_on_cap(rad);
    let y = r.range(-10.0, 10.0);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[0.0, y, 10.0]],
            rad,
            vec![],
        ))]),
        variant: Some("fillets/rim-round-ending-at-a-cusp"),
        ..Default::default()
    };
    (base, want, exact)
}

/// The hole of `rides-a-hole-rim` leaning down through the wall at `lean` in the xz plane: a
/// cylinder of radius 2.5 along `(cos lean, 0, −sin lean)` through (12, 6, high), which meets the
/// wall's face x = 12 in an ellipse 2.5 across and `2.5/cos lean` tall, its lowest point still 0.75
/// above the floor. Leaning down, the hole's side falls away under the ball's cap past the face, so
/// the ball touches the rim alone. The plate and wall lose `3π·2.5²/cos lean` to it (Cavalieri, the
/// ellipse through the wall's thickness); the mirror's rod adds `π·2.5²` times its length past the
/// face, since a cylinder cut slant by a plane through a point of its axis loses on one side what
/// it gains on the other. The faces hold the plate and wall's 1134 (the block's 720), less the
/// hole's mouths and with its side (the rod's side past the face and its end), less the strips the
/// round takes from the floor and the wall and the section it fills (takes) at each end, with the
/// round's own area. The hole's case is `fillets/rides-a-hole-rim`, the rod's, where `mirror`,
/// `fillets/rides-a-rod-root`; the two leans are taken in turn.
pub(super) fn rides_a_leaning_hole_rim(r: &mut Rng, mirror: bool) -> Drawn {
    let lean = [5.0f64, 8.0][r.turn(2)].to_radians();
    let (s, c) = lean.psin_cos();
    let hole = 2.5;
    let tall = hole / c;
    let rim = HoleRim {
        wall: 12.0,
        r: 1.5,
        hole,
        tall,
        mid: 6.0,
        high: 0.75 + tall,
    };
    let len = 12.0;
    let swept = rim.swept_volume(len);
    let axis = [c, 0.0, -s];
    let at = |x: f64| {
        let k = (x - 12.0) / c;
        [12.0 + k * axis[0], 6.0, rim.high + k * axis[2]]
    };
    // Past the face the ball's wedge may reach into the hole (or rod), which the round leaves
    // as it was: the truth keeps it so.
    let ends = 2.0 * rim.r * rim.r * (1.0 - FRAC_PI_4);
    let round = rim.round_area(len) - rim.faces_taken(len);
    let (base, volume, keep, area) = if mirror {
        let rod = rod(at(9.0), at(17.0), hole);
        let block = axis_box([0.0; 3], [12.0, 12.0, 9.0]);
        let v = 1296.0 + PI * hole * hole * 5.0 / c - swept;
        let a = 720.0 + PI * hole * hole * (1.0 - 1.0 / c) + TAU * hole * 5.0 / c + round - ends;
        let keep = Shape::bool(Op::Difference, rod.clone(), block.clone());
        (Shape::bool(Op::Union, block, rod), v, keep, a)
    } else {
        // Past the wall on both sides, the end discs clear of its faces and of the plate.
        let rod = rod(at(8.5), at(15.5), hole);
        let plate = axis_box([0.0, 0.0, -4.0], [24.0, 12.0, 0.0]);
        let wall = axis_box([12.0, 0.0, 0.0], [15.0, 12.0, 9.0]);
        let v = 1476.0 - 3.0 * PI * hole * hole / c + swept;
        let a = 1134.0 - TAU * hole * hole / c + TAU * hole * 3.0 / c + round + ends;
        let keep = Shape::bool(Op::Intersection, rod.clone(), wall.clone());
        (
            Shape::bool(Op::Difference, Shape::bool(Op::Union, plate, wall), rod),
            v,
            keep,
            a,
        )
    };
    let mut truth = rim.truth(base.clone(), len, !mirror);
    if mirror {
        truth.join.push(keep);
    } else {
        truth.cut.push(keep);
    }
    let y = if r.next_u64().is_multiple_of(2) {
        r.range(0.5, 3.0)
    } else {
        r.range(9.0, 11.5)
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[12.0, y, 0.0]],
            rim.r,
            vec![],
        ))]),
        truth: Some(truth),
        variant: Some(if mirror {
            "fillets/rides-a-rod-root"
        } else {
            "fillets/rides-a-hole-rim"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mul(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: Vec3) -> Vec3 {
    mul(a, 1.0 / dot(a, a).sqrt())
}

/// A floor round of radius `r` along the foot of a turned wall, the cylinder of radius `wall`
/// about z standing on the floor z = 0, which a round hole (or, mirrored, a rod) of radius `hole`
/// along x about the line y = 0, z = `high` pierces on both sides. Outside the wall (a boss on a
/// plate) the ball fills the concave foot; inside it (`inside`, a drum with a rod through it) it
/// takes off the convex rim. Away from the hole the ball's centre runs `r` from the wall and the
/// floor; where its contact on the wall would fall in the hole it rides the rim, the curve where
/// the hole meets the wall, its centre `r` from the floor and `r` from the rim's nearest point.
#[derive(Clone, Copy, Debug)]
pub(super) struct TurnedRim {
    pub wall: f64,
    pub r: f64,
    pub hole: f64,
    pub high: f64,
    pub inside: bool,
}

impl TurnedRim {
    /// The rim on the side x > 0 at `s`, from its lowest point at s = 0, and its first two
    /// derivatives: `(√(wall² − hole² sin² s), hole·sin s, high − hole·cos s)`.
    fn rim(&self, s: f64) -> (Vec3, Vec3, Vec3) {
        let (sn, cs) = s.psin_cos();
        let (h, w) = (self.hole, self.wall);
        let x = (w * w - h * h * sn * sn).sqrt();
        let x1 = -h * h * sn * cs / x;
        let x2 = -(h * h * (cs * cs - sn * sn) + x1 * x1) / x;
        (
            [x, h * sn, self.high - h * cs],
            [x1, h * cs, h * sn],
            [x2, -h * sn, h * cs],
        )
    }

    /// The rim's point nearest `p`, by Newton's method on `(p − Q)·Q′ = 0` from the point's own
    /// angle about the hole's axis; the rim's tangent there; and the gradient of the foot's
    /// parameter in `p`, `Q′/(|Q′|² − (p − Q)·Q″)`.
    fn foot(&self, p: Vec3) -> (Vec3, Vec3, Vec3) {
        let mut s = p[1].patan2(self.high - p[2]);
        for _ in 0..60 {
            let (q, d, dd) = self.rim(s);
            let e = sub(p, q);
            let step = dot(e, d) / (dot(e, dd) - dot(d, d));
            s -= step;
            if step.abs() < 1e-15 {
                break;
            }
        }
        let (q, d, dd) = self.rim(s);
        (q, d, mul(d, 1.0 / (dot(d, d) - dot(sub(p, q), dd))))
    }

    /// Half the angle about z over which the ball rides each rim: where the wall's contact at the
    /// ball's height lies in the hole.
    pub(super) fn half_span(&self) -> f64 {
        let dz = self.high - self.r;
        ((self.hole * self.hole - dz * dz).sqrt() / self.wall).pasin()
    }

    /// The ball's centre's distance from the axis at `phi` within the ride of the rim at x > 0,
    /// and its first two derivatives in `phi`. The centre `c = ρu + r ẑ`, `u = (cos φ, sin φ, 0)`,
    /// lies `r` from the rim: ρ by Brent's method. Then, with `e` the unit vector from the rim to
    /// the centre and `H = (I − e eᵀ − Q′ ∇sᵀ)/r` the Hessian of the distance to the rim,
    /// differentiating `|c − Q| = r` once and twice gives `ρ′ = −ρ (e·u⊥)/(e·u)` and
    /// `ρ″ = ρ − (c′ᵀ H c′ + 2ρ′ e·u⊥)/(e·u)`.
    pub(super) fn centre(&self, phi: f64) -> (f64, f64, f64) {
        let (sn, cs) = phi.psin_cos();
        let u = [cs, sn, 0.0];
        let v = [-sn, cs, 0.0];
        let at = |rho: f64| [rho * cs, rho * sn, self.r];
        let gap = |rho: f64| {
            let c = at(rho);
            let (q, ..) = self.foot(c);
            dot(sub(c, q), sub(c, q)).sqrt() - self.r
        };
        let (lo, hi) = if self.inside {
            (self.wall - self.r, self.wall)
        } else {
            (self.wall, self.wall + self.r)
        };
        let rho = crate::swept::brent(gap, lo, hi, 1e-15).expect("the riding ball has a centre");
        let c = at(rho);
        let (q, tangent, grad) = self.foot(c);
        let e = mul(sub(c, q), 1.0 / self.r);
        let (eu, ev) = (dot(e, u), dot(e, v));
        let rho1 = -rho * ev / eu;
        let c1 = add(mul(u, rho1), mul(v, rho));
        let hc = (dot(c1, c1) - dot(e, c1).powi(2) - dot(tangent, c1) * dot(grad, c1)) / self.r;
        (rho, rho1, rho - (hc + 2.0 * rho1 * ev) / eu)
    }

    /// The ball's centre at `phi` within the ride of the rim at x > 0 (or of its mirror at x < 0,
    /// for `phi` near π), its first two derivatives, and the unit directions to its contacts: down
    /// to the floor and to the rim.
    fn spine(&self, phi: f64) -> (Vec3, Vec3, Vec3, [Vec3; 2]) {
        let down = [0.0, 0.0, -1.0];
        let (sn, cs) = phi.psin_cos();
        let near = cs > 0.0;
        // Both rims are the one at x > 0 turned by π; the angle from the nearer one's middle.
        let local = if near {
            sn.patan2(cs)
        } else {
            (-sn).patan2(-cs)
        };
        let (u, v) = ([cs, sn, 0.0], [-sn, cs, 0.0]);
        if local.abs() >= self.half_span() {
            let rho = self.wall + if self.inside { -self.r } else { self.r };
            let c = add(mul(u, rho), [0.0, 0.0, self.r]);
            let towards = if self.inside { u } else { mul(u, -1.0) };
            return (c, mul(v, rho), mul(u, -rho), [down, towards]);
        }
        let (rho, rho1, rho2) = self.centre(local);
        let c = add(mul(u, rho), [0.0, 0.0, self.r]);
        let c1 = add(mul(u, rho1), mul(v, rho));
        let c2 = add(mul(u, rho2 - rho), mul(v, 2.0 * rho1));
        // The rim's point turned with the centre.
        let (ls, lc) = local.psin_cos();
        let back = [rho * lc, rho * ls, self.r];
        let (q, ..) = self.foot(back);
        let q = if near { q } else { [-q[0], -q[1], q[2]] };
        (c, c1, c2, [down, unit(sub(q, c))])
    }

    /// The section the round fills (or takes) at `phi` within a ride, and its first moment about
    /// the centre, in polar coordinates about the centre in the plane square to the spine: each
    /// ray from the ball runs to the floor or to the wall below the rim, split at the direction of
    /// the foot, where the plane meets the circle the wall stands on. Also the foot's distance.
    pub(super) fn section(&self, phi: f64) -> (f64, Vec3, f64) {
        let (c, c1, _, [d1, d2]) = self.spine(phi);
        let t = unit(c1);
        let k = dot(d1, d2);
        let e2 = unit(sub(d2, mul(d1, k)));
        let theta = k.pacos();
        let dir = |a: f64| {
            let (s, co) = a.psin_cos();
            add(mul(d1, co), mul(e2, s))
        };
        let w = self.wall;
        let on_circle = |psi: f64| [w * psi.pcos(), w * psi.psin(), 0.0];
        let psi = crate::swept::brent(
            |psi| dot(sub(on_circle(psi), c), t),
            phi - 0.5,
            phi + 0.5,
            1e-15,
        )
        .expect("the plane square to the spine meets the foot");
        let foot = sub(on_circle(psi), c);
        let edge = dot(foot, e2).patan2(dot(foot, d1));
        let r = self.r;
        let (mut area, mut moment) = (0.0, [0.0; 3]);
        for (lo, hi, floor) in [(0.0, edge, true), (edge, theta, false)] {
            let len = |a: f64| {
                let u = dir(a);
                if floor {
                    return -c[2] / u[2];
                }
                // |c + l u|² = w² in the plane z = 0's directions.
                let (aa, bb) = (u[0] * u[0] + u[1] * u[1], c[0] * u[0] + c[1] * u[1]);
                let cc = c[0] * c[0] + c[1] * c[1] - w * w;
                let root = (bb * bb - aa * cc).max(0.0).sqrt();
                if self.inside {
                    (-bb + root) / aa
                } else {
                    (-bb - root) / aa
                }
            };
            area += crate::swept::integrate(|a| (len(a).powi(2) - r * r) / 2.0, lo, hi);
            for (m, slot) in moment.iter_mut().enumerate() {
                *slot += crate::swept::integrate(
                    |a| (len(a).powi(3) - r * r * r) / 3.0 * dir(a)[m],
                    lo,
                    hi,
                );
            }
        }
        (area, moment, dot(foot, foot).sqrt())
    }

    /// What the round fills (or takes) all round: the turned spandrel, `(wall ± M/A)·A` a radian,
    /// away from the rims, and the tube formula over each ride, by symmetry four times its half.
    pub(super) fn swept_volume(&self) -> f64 {
        let h = self.half_span();
        let a = self.r * self.r * (1.0 - FRAC_PI_4);
        let m = self.r.ppowi(3) * (5.0 / 6.0 - FRAC_PI_4);
        let side = if self.inside { -1.0 } else { 1.0 };
        let plain = (TAU - 4.0 * h) * (self.wall * a + side * m);
        let ride = crate::swept::tube_volume(
            |phi| {
                let (_, d1, d2, _) = self.spine(phi);
                let (a, m, _) = self.section(phi);
                (d1, d2, a, m)
            },
            0.0,
            h,
        );
        plain + 4.0 * ride
    }

    /// The round's area less what it takes from the floor and the wall, all round. Away from
    /// the rims the ball's quarter arc turns about z, `r(ρπ/2 ∓ r)` a radian for its centre `ρ`
    /// from the axis (Pappus), and the floor loses the band between the wall and the contacts,
    /// `|ρ² − wall²|/2` a radian, and the wall a strip `r` tall. Over each ride the ball's arc from
    /// the floor to the rim is swept, the floor's band runs to the contact under the centre and the
    /// wall's strip to the rim, its lowest `high − √(hole² − wall² sin² φ)` above the floor; by
    /// symmetry four times the half.
    pub(super) fn round_less_taken(&self) -> f64 {
        let (h, r, w) = (self.half_span(), self.r, self.wall);
        let side = if self.inside { -1.0 } else { 1.0 };
        let rho = w + side * r;
        let plain = r * (rho * FRAC_PI_2 - side * r) - (rho * rho - w * w).abs() / 2.0 - r * w;
        let round = crate::swept::round_area(
            r,
            |phi| {
                let (_, d1, d2, [a, b]) = self.spine(phi);
                (d1, d2, a, b)
            },
            0.0,
            h,
        );
        let taken = crate::swept::integrate(
            |phi| {
                let rho = self.centre(phi).0;
                let under = self.high - (self.hole.powi(2) - (w * phi.psin()).powi(2)).sqrt();
                (rho * rho - w * w).abs() / 2.0 + w * under
            },
            0.0,
            h,
        );
        (TAU - 4.0 * h) * plain + 4.0 * (round - taken)
    }

    /// The area of one of the hole's mouths in the wall, `∫ wall·2√(hole² − wall² sin² φ) dφ`,
    /// with `wall·sin φ = hole·sin t`; and the area of the hole's side within the drum,
    /// `∫ hole·2√(wall² − hole² sin² ψ) dψ` round it.
    pub(super) fn mouth_and_bore(&self) -> (f64, f64) {
        let (h, w) = (self.hole, self.wall);
        let mouth = crate::swept::integrate(
            |t| {
                let (s, c) = t.psin_cos();
                let phi = (h * s / w).pasin();
                2.0 * h * h * c * c / phi.pcos()
            },
            -FRAC_PI_2,
            FRAC_PI_2,
        );
        let bore = crate::swept::integrate(
            |psi| 2.0 * h * (w * w - (h * psi.psin()).powi(2)).sqrt(),
            0.0,
            TAU,
        );
        (mouth, bore)
    }

    /// The hole's (or rod's) part in the drum: `∫ 2√(wall² − y²)·2√(hole² − y²) dy` over the
    /// hole's width, with y = hole·sin θ.
    pub(super) fn through(&self) -> f64 {
        let (h, w) = (self.hole, self.wall);
        crate::swept::integrate(
            |t| {
                let (s, c) = t.psin_cos();
                4.0 * (w * w - h * h * s * s).sqrt() * h * c * h * c
            },
            -FRAC_PI_2,
            FRAC_PI_2,
        )
    }

    /// The truth on `base`, the hole's air in the wall (or the rod outside it), `keep`, held as
    /// the base has it: the ball's wedge may reach past the rim into it, which the round leaves as
    /// it was.
    fn truth(&self, base: Shape, keep: &Shape) -> crate::swept::Truth {
        let spine = crate::swept::Spine::sample(
            |phi| {
                let (c, d1, _, s) = self.spine(phi);
                (c, d1, s)
            },
            0.0,
            TAU,
            2048,
            true,
        );
        crate::swept::Truth {
            base,
            sweeps: vec![crate::swept::Sweep {
                spine,
                section: crate::swept::Section::Round {
                    radius: self.r,
                    reach: self.r * SQRT_2 * 1.05,
                },
                fill: !self.inside,
            }],
            cut: if self.inside {
                vec![]
            } else {
                vec![keep.clone()]
            },
            join: if self.inside {
                vec![keep.clone()]
            } else {
                vec![]
            },
        }
    }
}

/// The hole's air in the drum, or, mirrored, the rod's part outside it.
fn bar_and_drum(rim: &TurnedRim) -> Shape {
    let drum = Primitive::Cylinder {
        frame: Frame::at([0.0; 3]),
        radius: rim.wall,
        height: 9.0,
    };
    let bar = rod([-12.0, 0.0, rim.high], [12.0, 0.0, rim.high], rim.hole);
    let op = if rim.inside {
        Op::Difference
    } else {
        Op::Intersection
    };
    Shape::bool(op, bar, drum)
}

/// `rides-a-hole-rim` on a turned wall: a boss of radius 8 and 9 tall on a plate 24 × 24 × 4, a
/// hole of radius 2.5 along x through it about z = 3.25, its lowest point 0.75 above the floor, the
/// boss's foot rounded 1.5; or its mirror, a drum of radius 8 and 9 tall with a rod of the hole's
/// size through it from x = −12 to 12, the drum's bottom rim rounded alike. The ball rides each of
/// the two rims; the volume is the turned spandrel away from them and the tube formula along them.
/// The hole's case is `fillets/rides-a-hole-rim`, the drum's with the rod, where `inside`,
/// `fillets/rides-a-rod-root`.
pub(super) fn rides_a_hole_rim_turned(r: &mut Rng, inside: bool) -> Drawn {
    let rim = TurnedRim {
        wall: 8.0,
        r: 1.5,
        hole: 2.5,
        high: 3.25,
        inside,
    };
    let swept = rim.swept_volume();
    let drum = Primitive::Cylinder {
        frame: Frame::at([0.0; 3]),
        radius: rim.wall,
        height: 9.0,
    };
    let bar = rod([-12.0, 0.0, rim.high], [12.0, 0.0, rim.high], rim.hole);
    let drum_v = PI * 64.0 * 9.0;
    // The faces: the drum's 272π and the rod's side outside it and its ends, or the plate and
    // boss's 1536 + 144π with the hole's side in it; either less the hole's two mouths.
    let (mouth, bore) = rim.mouth_and_bore();
    let round = rim.round_less_taken() - 2.0 * mouth;
    let (base, volume, area) = if inside {
        let v = drum_v + PI * rim.hole * rim.hole * 24.0 - rim.through() - swept;
        let a = 272.0 * PI + TAU * rim.hole * (24.0 + rim.hole) - bore + round;
        (Shape::bool(Op::Union, drum, bar), v, a)
    } else {
        let plate = axis_box([-12.0, -12.0, -4.0], [12.0, 12.0, 0.0]);
        let v = 2304.0 + drum_v - rim.through() + swept;
        let a = 1536.0 + 144.0 * PI + bore + round;
        (
            Shape::bool(Op::Difference, Shape::bool(Op::Union, plate, drum), bar),
            v,
            a,
        )
    };
    let truth = rim.truth(base.clone(), &bar_and_drum(&rim));
    let phi = r.range(0.8, 2.3)
        + if r.next_u64().is_multiple_of(2) {
            PI
        } else {
            0.0
        };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[8.0 * phi.pcos(), 8.0 * phi.psin(), 0.0]],
            rim.r,
            vec![],
        ))]),
        truth: Some(truth),
        variant: Some(if inside {
            "fillets/rides-a-rod-root"
        } else {
            "fillets/rides-a-hole-rim"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An ellipse a hair from a circle rides as the circle does, its centre's derivatives meet
    /// differences, and a leaning hole's ball stays inside the hole past the wall's face.
    #[test]
    fn a_leaning_holes_rim_rides_as_worked() {
        let near = HoleRim {
            wall: 12.0,
            r: 1.5,
            hole: 2.5,
            tall: 2.5 * (1.0 + 1e-12),
            mid: 6.0,
            high: 3.25,
        };
        let v = near.swept_volume(12.0);
        assert!((v - 5.385299).abs() < 1e-6, "{v}");
        let lean = 8f64.to_radians();
        let tall = 2.5 / lean.pcos();
        let rim = HoleRim {
            tall,
            high: 0.75 + tall,
            ..near
        };
        let h = 1e-5;
        for y in [5.0, 6.0, 6.9, 7.6] {
            let (_, a1, a2) = rim.centre_x(y);
            let (b, b1, _) = rim.centre_x(y + h);
            let (c, c1, _) = rim.centre_x(y - h);
            assert!(((b - c) / (2.0 * h) - a1).abs() < 1e-8, "{y}");
            assert!(((b1 - c1) / (2.0 * h) - a2).abs() < 1e-6, "{y}");
            // The contact on the rim is r away and square to the spine.
            let (centre, d1, _, [_, to_rim]) = rim.spine(y);
            assert!(dot(to_rim, d1).abs() < 1e-12, "{y}");
            let q = rim.rim_point(y);
            let gap = sub(q, centre);
            assert!((dot(gap, gap) - 2.25).abs() < 1e-12, "{y}");
            // The ball's cap past the face lies in the hole: every point of it within 2.5 of the
            // hole's axis through (12, 6, high) along (cos, 0, −sin).
            let axis = [lean.pcos(), 0.0, -lean.psin()];
            for i in 0..=20 {
                for j in 0..40 {
                    let (st, ct) = (i as f64 * FRAC_PI_2 / 20.0).psin_cos();
                    let (sp, cp) = (j as f64 * TAU / 40.0).psin_cos();
                    let p = [
                        centre[0] + 1.5 * st,
                        centre[1] + 1.5 * ct * cp,
                        centre[2] + 1.5 * ct * sp,
                    ];
                    if p[0] <= 12.0 {
                        continue;
                    }
                    let d = sub(p, [12.0, 6.0, rim.high]);
                    let along = dot(d, axis);
                    let off = sub(d, axis.map(|a| a * along));
                    assert!(dot(off, off).sqrt() < 2.5 + 1e-9, "{y} {p:?}");
                }
            }
        }
    }

    /// The draft's figures: a round run on past the waists fills 22.582335 under the lug, and the
    /// step's round takes as much.
    #[test]
    fn the_lug_and_the_step_keep_the_worked_figures() {
        let on = cut_back_round(2.0);
        assert!((on - 22.582335).abs() < 1e-6, "{on}");
        assert!((32500.0 - 125.0 * PI + on - 32129.883253).abs() < 1e-6);
        assert!((14500.0 - 125.0 * PI - on - 14084.718583).abs() < 1e-6);
    }

    /// The run-on lug round's area terms against a count of cells: the underside's strip over a
    /// grid in (x, y), the round over a grid in (θ, y), each cell kept where the bridge's plan
    /// holds it, and each waist's cap over a grid in (arc length, z) under the spandrel's height.
    /// They agree to 2·10⁻⁵ of each term, and the case's area adds them up.
    #[test]
    fn the_run_on_lug_rounds_area_meets_a_count_of_cells() {
        let r = 2.0;
        let width = |x: f64| 2.0 * HALF - 2.0 * (x * (2.0 * WAIST - x)).max(0.0).sqrt();
        let n = 1500;
        let count = |inside: &dyn Fn(f64, f64) -> bool, du: f64, dv: f64| -> f64 {
            let mut k = 0usize;
            for i in 0..n {
                for j in 0..n {
                    if inside((i as f64 + 0.5) * du, (j as f64 + 0.5) * dv) {
                        k += 1;
                    }
                }
            }
            k as f64 * du * dv
        };
        let side = 2.0 * HALF;
        let strip = count(
            &|x, y| (y - HALF).abs() <= width(x) / 2.0,
            r / n as f64,
            side / n as f64,
        );
        let round = count(
            &|s, y| (y - HALF).abs() <= width(r * (1.0 - (s / r).pcos())) / 2.0,
            r * FRAC_PI_2 / n as f64,
            side / n as f64,
        );
        let top = WAIST * (1.0 - r / WAIST).pacos();
        let cap = count(
            &|s, z| {
                let x = WAIST * (1.0 - (s / WAIST).pcos());
                z <= r - (x * (2.0 * r - x)).max(0.0).sqrt()
            },
            top / n as f64,
            r / n as f64,
        );
        for (counted, formed) in [
            (strip, run_on_strip(r)),
            (round, run_on_round_area(r)),
            (cap, run_on_cap(r)),
        ] {
            assert!(
                (counted - formed).abs() < 2e-5 * formed,
                "{counted} {formed}"
            );
        }
        let Exact {
            result_area: Some(area),
            result_volume: Some(volume),
            ..
        } = tangent_run_on(&mut Rng::new(1)).2
        else {
            panic!("the case states its measures");
        };
        let sum = 7500.0 + 25.0 * PI - side * r - strip + round + 2.0 * cap;
        assert!((area - sum).abs() < 1e-3, "{area} {sum}");
        assert!((volume - (32500.0 - 125.0 * PI + cut_back_round(r))).abs() < 1e-9);
    }

    /// The run-on lug round's shape fills what its volume counts, by a jittered grid about the
    /// root: each point the base does not hold counts where the expected shape holds it.
    #[test]
    fn the_run_on_lug_rounds_shape_fills_its_volume() {
        let (base, want, _) = tangent_run_on(&mut Rng::new(1));
        let mut rng = Rng::new(5);
        let (nx, ny, nz) = (40, 320, 40);
        let cell = (2.0 / nx as f64) * (32.0 / ny as f64) * (2.0 / nz as f64);
        let mut filled = 0.0;
        for i in 0..nx {
            for j in 0..ny {
                for k in 0..nz {
                    let p = [
                        (i as f64 + rng.range(0.0, 1.0)) * 2.0 / nx as f64,
                        -16.0 + (j as f64 + rng.range(0.0, 1.0)) * 32.0 / ny as f64,
                        -2.0 + (k as f64 + rng.range(0.0, 1.0)) * 2.0 / nz as f64,
                    ];
                    if crate::oracle::contains(&want, p) && !crate::oracle::contains(&base, p) {
                        filled += cell;
                    }
                }
            }
        }
        let on = cut_back_round(2.0);
        assert!((filled - on).abs() < 0.01 * on, "{filled} {on}");
    }

    /// The step's round's area against its shapes: the base's faces from the protocol's own
    /// measures of its two plates, less the bridge's plan they share twice, and each change by a
    /// count of cells on the face it is on, each cell's middle nudged into the material and kept
    /// where the base holds it and the expected shape does not (the wall's strip, the top's, the
    /// cap on the waist about (5, 15), the other its mirror) or where the base holds it (the
    /// round's arc over the bridge's plan). They agree to 2·10⁻³, a part in 3·10⁶ of the area.
    #[test]
    fn the_steps_round_area_meets_its_shapes_and_a_count_of_cells() {
        let (base, want, exact) = rim_round_ending_at_a_cusp(&mut Rng::new(3));
        let r = 2.0;
        let (low, bridge) = (
            waisted_plate(0.0, 5.0, false),
            waisted_plate(5.0, 5.0, true),
        );
        let base_area = low.area() + bridge.area() - 2.0 * bridge.volume() / 5.0;
        let n = 1000;
        let eps = 1e-9;
        // Over a grid of `u` in [0, u1] and `v` in [v0, v1], the cells whose middle `at` maps to a
        // point `keep` holds.
        let count =
            |at: &dyn Fn(f64, f64) -> Vec3, keep: &dyn Fn(Vec3) -> bool, u1: f64, v: [f64; 2]| {
                let (du, dv) = (u1 / n as f64, (v[1] - v[0]) / n as f64);
                let mut k = 0usize;
                for i in 0..n {
                    for j in 0..n {
                        if keep(at((i as f64 + 0.5) * du, v[0] + (j as f64 + 0.5) * dv)) {
                            k += 1;
                        }
                    }
                }
                k as f64 * du * dv
            };
        let taken =
            |p: Vec3| crate::oracle::contains(&base, p) && !crate::oracle::contains(&want, p);
        let held = |p: Vec3| crate::oracle::contains(&base, p);
        let wall = count(&|z, y| [eps, y, 10.0 - z], &taken, r, [-HALF, HALF]);
        let top = count(&|x, y| [x, y, 10.0 - eps], &taken, r, [-HALF, HALF]);
        // The arc about (r, 10 − r) from the wall (θ = 0) to the top, by its length.
        let round = count(
            &|s, y| {
                let (sn, cs) = (s / r).psin_cos();
                let k = r - eps;
                [r - k * cs, y, 10.0 - r + k * sn]
            },
            &held,
            r * FRAC_PI_2,
            [-HALF, HALF],
        );
        // The waist about (5, 15), by its length from where it leaves the wall, z down from the top.
        let cap = count(
            &|s, z| {
                let (sn, cs) = (s / WAIST).psin_cos();
                let k = WAIST + eps;
                [WAIST - k * cs, HALF - k * sn, 10.0 - z]
            },
            &taken,
            WAIST * (1.0 - r / WAIST).pacos() + 0.1,
            [0.0, r],
        );
        let sum = base_area - wall - top + round - 2.0 * cap;
        let area = exact.result_area.expect("the case states its area");
        assert!(
            (area - sum).abs() < 2e-3,
            "{area} {sum}: {wall} {top} {round} {cap}"
        );
        assert!((5700.0 + 25.0 * PI - base_area).abs() < 1e-9, "{base_area}");
    }

    /// The waisted plate's volume, and the step's and lug's, from the profile's own area.
    #[test]
    fn the_waisted_plates_hold_their_closed_forms() {
        let full = waisted_plate(0.0, 10.0, false).volume();
        assert!((full - (20500.0 - 125.0 * PI)).abs() < 1e-9, "{full}");
        let bridge = waisted_plate(5.0, 5.0, true).volume();
        let low = waisted_plate(0.0, 5.0, false).volume();
        assert!((bridge + low - (14500.0 - 125.0 * PI)).abs() < 1e-9);
    }

    /// A turned wall's ride: the swept arc's area against a mesh of the ball's arcs along it,
    /// and the hole's mouth a little over the disc it projects to, its bore a little under the
    /// tube through the drum's width.
    #[test]
    fn a_turned_walls_ride_has_its_meshed_area() {
        for inside in [false, true] {
            let rim = TurnedRim {
                wall: 8.0,
                r: 1.5,
                hole: 2.5,
                high: 3.25,
                inside,
            };
            let h = rim.half_span();
            let round = crate::swept::round_area(
                1.5,
                |phi| {
                    let (_, d1, d2, [a, b]) = rim.spine(phi);
                    (d1, d2, a, b)
                },
                0.0,
                h,
            );
            let mesh =
                super::super::curved::tests::arc_mesh(1.5, |phi| rim.spine(phi), -h, h, 2000);
            assert!((mesh - 2.0 * round).abs() < 1e-4 * mesh, "{mesh} {round}");
            let (mouth, bore) = rim.mouth_and_bore();
            let disc = PI * 6.25;
            assert!(mouth > disc && mouth < 1.02 * disc, "{mouth}");
            assert!(
                bore < TAU * 2.5 * 16.0 && bore > 0.97 * TAU * 2.5 * 16.0,
                "{bore}"
            );
        }
    }

    /// A turned wall's rim: the centre's derivatives meet differences, the contact on the rim is
    /// `r` away and square to the spine, the ball's part past the wall lies in the hole (or rod),
    /// and the truth fills about one rim what the volume counts there.
    #[test]
    fn a_turned_walls_hole_rim_rides_as_worked() {
        for inside in [false, true] {
            let rim = TurnedRim {
                wall: 8.0,
                r: 1.5,
                hole: 2.5,
                high: 3.25,
                inside,
            };
            let span = rim.half_span();
            let h = 1e-5;
            for phi in [0.0, 0.3 * span, 0.7 * span, 0.95 * span] {
                let (_, a1, a2) = rim.centre(phi);
                let (b, b1, _) = rim.centre(phi + h);
                let (c, c1, _) = rim.centre(phi - h);
                assert!(((b - c) / (2.0 * h) - a1).abs() < 1e-7, "{phi} {inside}");
                assert!(((b1 - c1) / (2.0 * h) - a2).abs() < 1e-5, "{phi} {inside}");
                for turn in [0.0, PI] {
                    let (centre, d1, _, [_, to_rim]) = rim.spine(phi + turn);
                    assert!(dot(to_rim, unit(d1)).abs() < 1e-10, "{phi}");
                    let (_, _, reach) = rim.section(phi + turn);
                    assert!(reach < rim.r * SQRT_2 * 1.05, "{reach}");
                    // Points of the ball past the wall lie in the hole's tube.
                    for i in 0..=24 {
                        for j in 0..48 {
                            let (st, ct) = (i as f64 * PI / 24.0).psin_cos();
                            let (sp, cp) = (j as f64 * TAU / 48.0).psin_cos();
                            let p = add(centre, mul([st * cp, st * sp, ct], 1.5));
                            let out = p[0].hypot(p[1]) > 8.0;
                            if out == inside && p[2] > 0.0 {
                                let off = p[1].hypot(p[2] - 3.25);
                                assert!(off < 2.5 + 1e-9, "{phi} {inside} {p:?}");
                            }
                        }
                    }
                }
            }
            // The fill (or cut) about the rim at x > 0, out to 0.1 past the ride, by a jittered
            // sample in cylindrical coordinates, against the ride's tube formula and the turned
            // spandrel over the rest.
            let drum = Primitive::Cylinder {
                frame: Frame::at([0.0; 3]),
                radius: 8.0,
                height: 9.0,
            };
            let bar = rod([-12.0, 0.0, 3.25], [12.0, 0.0, 3.25], 2.5);
            let base = if inside {
                Shape::bool(Op::Union, drum, bar)
            } else {
                let plate = axis_box([-12.0, -12.0, -4.0], [12.0, 12.0, 0.0]);
                Shape::bool(Op::Difference, Shape::bool(Op::Union, plate, drum), bar)
            };
            let truth = rim.truth(base.clone(), &bar_and_drum(&rim));
            let wide = span + 0.1;
            let ride = crate::swept::tube_volume(
                |phi| {
                    let (_, d1, d2, _) = rim.spine(phi);
                    let (a, m, _) = rim.section(phi);
                    (d1, d2, a, m)
                },
                0.0,
                span,
            );
            let a = 2.25 * (1.0 - FRAC_PI_4);
            let m = 3.375 * (5.0 / 6.0 - FRAC_PI_4);
            let side = if inside { -1.0 } else { 1.0 };
            let want = 2.0 * ride + 0.2 * (8.0 * a + side * m);
            let mut jitter = Rng::new(6);
            let (n0, n1, n2) = (16, 64, 16);
            let (r0, r1) = (8.0 - 1.6, 8.0 + 1.6);
            let mut got = 0.0;
            for i in 0..n0 {
                for j in 0..n1 {
                    for k in 0..n2 {
                        let rho = r0 + (i as f64 + jitter.range(0.0, 1.0)) * (r1 - r0) / n0 as f64;
                        let phi =
                            -wide + (j as f64 + jitter.range(0.0, 1.0)) * 2.0 * wide / n1 as f64;
                        let z = (k as f64 + jitter.range(0.0, 1.0)) * 1.6 / n2 as f64;
                        let p = [rho * phi.pcos(), rho * phi.psin(), z];
                        let solid = crate::oracle::contains(&base, p);
                        if truth.contains(p) != solid {
                            got += rho;
                        }
                    }
                }
            }
            got *= (r1 - r0) * 2.0 * wide * 1.6 / (n0 * n1 * n2) as f64;
            assert!((got - want).abs() < 0.05 * want, "{inside} {got} {want}");
        }
    }
}
