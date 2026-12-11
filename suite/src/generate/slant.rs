//! Rounds where a cylinder meets a plane slant to its axis: the foot of a leaning cylinder on a
//! plate, the rim of a leaning hole through a plate, and the rim of a cylinder cut by a slant
//! plane. The ball's centre runs on the meeting of the cylinder and the plane each offset by the
//! radius, an ellipse in closed form; the round's volume is the tube formula over its section,
//! found in polar coordinates about the centre.

use super::rolling::blend;
use super::*;
use crate::portable::Portable;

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

/// A cylinder of radius `big` about the line through the origin along unit `axis` (with `e1`,
/// `e2` completing a right-handed frame), meeting the plane through `at` with unit normal
/// `normal` in a closed edge, rounded `r`. The ball's centre is `r` from the cylinder, outside it
/// where `out_cyl` is +1 and inside where −1, and `r` from the plane on the side `out_plane`
/// (+1 along the normal). Where `fill` the round fills a concave edge, else it takes a convex one.
#[derive(Clone, Copy, Debug)]
pub(super) struct PlaneCylinder {
    pub big: f64,
    pub axis: Vec3,
    pub e1: Vec3,
    pub e2: Vec3,
    pub at: Vec3,
    pub normal: Vec3,
    pub r: f64,
    pub out_cyl: f64,
    pub out_plane: f64,
    pub fill: bool,
}

impl PlaneCylinder {
    fn radial(&self, t: f64) -> (Vec3, Vec3, Vec3) {
        let (s, c) = t.psin_cos();
        (
            add(mul(self.e1, c), mul(self.e2, s)),
            add(mul(self.e1, -s), mul(self.e2, c)),
            add(mul(self.e1, -c), mul(self.e2, -s)),
        )
    }

    /// The point at angle `t` round the axis, `rho` from it, on the plane offset by `off`, and its
    /// first two derivatives in `t`: along the axis by `(off − n·(ρu − at))/(n·a)`.
    fn on(&self, t: f64, rho: f64, off: f64) -> (Vec3, Vec3, Vec3) {
        let (u, u1, u2) = self.radial(t);
        let na = dot(self.normal, self.axis);
        let s = (off - dot(self.normal, sub(mul(u, rho), self.at))) / na;
        let s1 = -rho * dot(self.normal, u1) / na;
        let s2 = -rho * dot(self.normal, u2) / na;
        (
            add(mul(u, rho), mul(self.axis, s)),
            add(mul(u1, rho), mul(self.axis, s1)),
            add(mul(u2, rho), mul(self.axis, s2)),
        )
    }

    /// The ball's centre at `t`, its first two derivatives, and the unit directions to its
    /// contacts on the plane and on the cylinder.
    pub(super) fn spine(&self, t: f64) -> (Vec3, Vec3, Vec3, [Vec3; 2]) {
        let rho = self.big + self.out_cyl * self.r;
        let (c, c1, c2) = self.on(t, rho, self.out_plane * self.r);
        let (u, ..) = self.radial(t);
        (
            c,
            c1,
            c2,
            [mul(self.normal, -self.out_plane), mul(u, -self.out_cyl)],
        )
    }

    /// The section at `t` and its first moment about the centre, by rays from the ball's centre
    /// to the plane or to the cylinder, split at the direction of the edge in the plane square to
    /// the spine; and the edge's distance from the centre, the section's reach.
    pub(super) fn section(&self, t: f64) -> (f64, Vec3, f64) {
        let (c, c1, _, [d1, d2]) = self.spine(t);
        let tan = unit(c1);
        let k = dot(d1, d2);
        let e2 = unit(sub(d2, mul(d1, k)));
        let theta = k.pacos();
        let dir = |a: f64| {
            let (s, co) = a.psin_cos();
            add(mul(d1, co), mul(e2, s))
        };
        let edge = |p: f64| self.on(p, self.big, 0.0).0;
        let p = crate::swept::brent(|p| dot(sub(edge(p), c), tan), t - 0.6, t + 0.6, 1e-15)
            .expect("the plane square to the spine meets the edge");
        let foot = sub(edge(p), c);
        let split = dot(foot, e2).patan2(dot(foot, d1));
        let perp = |v: Vec3| sub(v, mul(self.axis, dot(v, self.axis)));
        let pc = perp(c);
        let r = self.r;
        let (mut area, mut moment) = (0.0, [0.0; 3]);
        for (lo, hi, plane) in [(0.0, split, true), (split, theta, false)] {
            let len = |a: f64| {
                let u = dir(a);
                if plane {
                    return dot(self.normal, sub(self.at, c)) / dot(self.normal, u);
                }
                let pu = perp(u);
                let (aa, bb) = (dot(pu, pu), dot(pc, pu));
                let cc = dot(pc, pc) - self.big * self.big;
                let root = (bb * bb - aa * cc).max(0.0).sqrt();
                if self.out_cyl > 0.0 {
                    (-bb - root) / aa
                } else {
                    (-bb + root) / aa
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

    /// The round's volume, the tube formula once round the edge.
    pub(super) fn swept_volume(&self) -> f64 {
        crate::swept::tube_volume(
            |t| {
                let (_, d1, d2, _) = self.spine(t);
                let (a, m, _) = self.section(t);
                (d1, d2, a, m)
            },
            0.0,
            TAU,
        )
    }

    /// The round's area, the ball's arc between its contacts swept once round the edge.
    pub(super) fn round_area(&self) -> f64 {
        crate::swept::round_area(
            self.r,
            |t| {
                let (_, c1, c2, [d1, d2]) = self.spine(t);
                (c1, c2, d1, d2)
            },
            0.0,
            TAU,
        )
    }

    /// The area the round takes from the base's faces: on the plane the band between the edge
    /// and the ellipse its contacts trace, `π|ρ² − R²|/|n·a|` for `ρ` the contacts' distance from
    /// the axis; on the cylinder `∫R|s_c − s_e| dt`, the contacts' run along the axis less the
    /// edge's, `(±r ∓ r n·u)/(n·a)` at `t`.
    pub(super) fn faces_taken(&self) -> f64 {
        let na = dot(self.normal, self.axis);
        let rho = self.big + self.out_cyl * self.r;
        let band = PI * (rho * rho - self.big * self.big).abs() / na.abs();
        let run = crate::swept::integrate(
            |t| {
                let (u, ..) = self.radial(t);
                (self.out_plane * self.r - self.out_cyl * self.r * dot(self.normal, u)) / na
            },
            0.0,
            TAU,
        );
        band + self.big * run.abs()
    }

    /// The farthest the section reaches from the centre, the edge, over 64 places round it.
    fn reach(&self) -> f64 {
        (0..64)
            .map(|i| self.section(i as f64 * TAU / 64.0).2)
            .fold(0.0, f64::max)
    }

    fn truth(&self, base: Shape) -> crate::swept::Truth {
        let spine = crate::swept::Spine::sample(
            |t| {
                let (c, d1, _, s) = self.spine(t);
                (c, d1, s)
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
                section: crate::swept::Section::Round {
                    radius: self.r,
                    reach: self.reach() * 1.05,
                },
                fill: self.fill,
            }],
            cut: vec![],
            join: vec![],
        }
    }

    /// A point of the edge.
    fn edge_point(&self, t: f64) -> Vec3 {
        self.on(t, self.big, 0.0).0
    }
}

/// The frame of a cylinder leaning `lean` from upright toward +x.
fn leaning(lean: f64) -> (Vec3, Vec3, Vec3) {
    let (s, c) = lean.psin_cos();
    ([s, 0.0, c], [c, 0.0, -s], [0.0, 1.0, 0.0])
}

/// The largest round on a cylinder of radius `big` leaning `lean` on a plate whose sections
/// square to the ball's centre curve keep `1 − κN·(E − C) ≥ 1/2` at the edge `E`, the farthest
/// point of each section from the centre `C`. That factor is the tube formula's Jacobian there
/// (A. Gray, *Tubes*, 2nd ed., Birkhäuser, 2004, ch. 1); where it reaches zero the planes square
/// to the centre curve cross inside the section and the round's sections overlap. It is least on
/// the acute side, where the centre curve (an ellipse of semi-axes `ρ/cos λ` and `ρ`, `ρ = R + r`)
/// bends with radius `ρ cos λ` toward the axis, and the edge lies `r cot(π/4 − λ/2)` toward the
/// axis from the centre, in the wedge of angle `π/2 − λ`: so `r cot β ≤ ½ (R + r) cos λ`.
fn largest_round(big: f64, lean: f64) -> f64 {
    let cot = 1.0 / (FRAC_PI_4 - lean / 2.0).ptan();
    let c = lean.pcos();
    0.5 * big * c / (cot - 0.5 * c)
}

/// A cylinder leaning 5° to 60° on a plate, as a boss (its foot rounded, the ball outside it and
/// over the plate, filling) or as a hole through the plate (its rim rounded, the ball in the plate
/// outside the hole, taking). The cylinder's radius is 2 to 4 and the round 0.3 to 1, scaled down
/// where the lean is steep so that its sections do not overlap ([`largest_round`]). The boss
/// stands on the plate from its axis's crossing of the plate's top, `πR²h` above it for an axis
/// `h` long, the slant cut through a point of the axis gaining on one side what it loses on the
/// other; the hole takes `πR²T/cos α` from a plate `T` thick (Cavalieri). The area is the
/// base's, less what the round takes from the plate and the cylinder, plus the round's. The rod and
/// the hole are taken in turn.
pub(super) fn leaning_cylinder_foot(r: &mut Rng) -> Drawn {
    let lean = r.range(5.0, 60.0).to_radians();
    let big = r.range(2.0, 4.0);
    let rad = r.range(0.3, 1.0) * largest_round(big, lean).min(1.0);
    let hole = r.turn(2) == 1;
    let (axis, e1, e2) = leaning(lean);
    let (sl, cl) = lean.psin_cos();
    let span = big / cl + 10.0;
    let pc = PlaneCylinder {
        big,
        axis,
        e1,
        e2,
        at: [0.0; 3],
        normal: [0.0, 0.0, 1.0],
        r: rad,
        out_cyl: 1.0,
        out_plane: if hole { -1.0 } else { 1.0 },
        fill: !hole,
    };
    let swept = pc.swept_volume();
    let (base, volume, area) = if hole {
        let thick = 6.0;
        let plate = axis_box([-span, -span, -thick], [span, span, 0.0]);
        let down = (thick + big * sl + 1.0) / cl;
        let up = (big * sl + 1.0) / cl;
        let well = rod(mul(axis, -down), mul(axis, up), big);
        let v = 4.0 * span * span * thick - PI * big * big * thick / cl - swept;
        let a = 8.0 * span * (span + thick) - TAU * big * big / cl + TAU * big * thick / cl;
        (Shape::bool(Op::Difference, plate, well), v, a)
    } else {
        let thick = 2.0 * big * sl + 3.0;
        let plate = axis_box([-span, -span, -thick], [span, span, 0.0]);
        let low = -(big * sl + 1.5) / cl;
        let h = big * sl / cl + 6.0;
        let post = rod(mul(axis, low), mul(axis, h), big);
        let v = 4.0 * span * span * thick + PI * big * big * h + swept;
        let a = 8.0 * span * (span + thick) - PI * big * big / cl + TAU * big * h + PI * big * big;
        (Shape::bool(Op::Union, plate, post), v, a)
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area - pc.faces_taken() + pc.round_area()),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![pc.edge_point(r.range(0.0, TAU))],
            rad,
            vec![],
        ))]),
        truth: Some(pc.truth(base.clone())),
        variant: Some("fillets/leaning-cylinder-foot"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// An upright cylinder of radius 3 to 6 cut by a plane through (0, 0, H) tilted 5° to 45° toward
/// +x, its slant rim, an ellipse, rounded 0.3 to 1: the ball inside the cylinder and under the
/// plane, taking. The cut through a point of the axis leaves `πR²H`.
pub(super) fn slant_cut_cylinder_rim(r: &mut Rng) -> Drawn {
    let tilt = r.range(5.0, 45.0).to_radians();
    let big = r.range(3.0, 6.0);
    let rad = r.range(0.3, 1.0);
    let h = 10.0;
    let (st, ct) = tilt.psin_cos();
    let normal = [st, 0.0, ct];
    let pc = PlaneCylinder {
        big,
        axis: [0.0, 0.0, 1.0],
        e1: [1.0, 0.0, 0.0],
        e2: [0.0, 1.0, 0.0],
        at: [0.0, 0.0, h],
        normal,
        r: rad,
        out_cyl: -1.0,
        out_plane: -1.0,
        fill: false,
    };
    let drum = Primitive::Cylinder {
        frame: Frame::at([0.0; 3]),
        radius: big,
        height: h + big * st / ct + 2.0,
    };
    // The half-space past the plane: a box on it, its frame's z along the normal.
    let w = 4.0 * big;
    let above = Primitive::Box {
        frame: Frame {
            origin: [-w * ct, -w, h + w * st],
            x: [ct, 0.0, -st],
            y: [0.0, 1.0, 0.0],
            z: normal,
        },
        size: [2.0 * w, 2.0 * w, w],
    };
    let base = Shape::bool(Op::Difference, drum, above);
    let volume = PI * big * big * h - pc.swept_volume();
    // The floor, the side up to the slant plane through the axis at H, and the ellipse there.
    let area = PI * big * big * (1.0 + 1.0 / ct) + TAU * big * h;
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area - pc.faces_taken() + pc.round_area()),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![pc.edge_point(r.range(0.0, TAU))],
            rad,
            vec![],
        ))]),
        truth: Some(pc.truth(base.clone())),
        variant: Some("fillets/slant-cut-cylinder-rim"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the plane square to the axis the rim is a circle and the round a ring's sector:
    /// Pappus, `2π(ρA ∓ M)`. Slant, the truth takes or fills what the tube formula counts, by a
    /// jittered sample about the edge.
    #[test]
    fn plane_cylinder_rounds_meet_their_closed_forms() {
        let a = 1.0 - FRAC_PI_4;
        let m = 5.0 / 6.0 - FRAC_PI_4;
        for (out_cyl, out_plane, fill) in
            [(1.0, 1.0, true), (1.0, -1.0, false), (-1.0, -1.0, false)]
        {
            let pc = PlaneCylinder {
                big: 3.0,
                axis: [0.0, 0.0, 1.0],
                e1: [1.0, 0.0, 0.0],
                e2: [0.0, 1.0, 0.0],
                at: [0.0; 3],
                normal: [0.0, 0.0, 1.0],
                r: 1.0,
                out_cyl,
                out_plane,
                fill,
            };
            let want = TAU * (3.0 * a + out_cyl * m);
            let got = pc.swept_volume();
            assert!((got - want).abs() < 1e-9, "{out_cyl} {got} {want}");
            // Its area, Pappus on the quarter arc, and the band and strip it takes.
            let rho = 3.0 + out_cyl;
            let want = TAU * (rho * FRAC_PI_2 - out_cyl);
            assert!((pc.round_area() - want).abs() < 1e-9, "{out_cyl}");
            let want = PI * (rho * rho - 9.0).abs() + TAU * 3.0;
            assert!((pc.faces_taken() - want).abs() < 1e-9, "{out_cyl}");
        }
        // A boss leaning 40° on a plate, the rim of a hole leaning 40°, and a cylinder cut 30°
        // slant: the round's volume against a jittered sample of what the truth flips.
        let mut jitter = Rng::new(4);
        let (axis, e1, e2) = leaning(40f64.to_radians());
        let lean = |out_plane: f64, fill: bool| PlaneCylinder {
            big: 3.0,
            axis,
            e1,
            e2,
            at: [0.0; 3],
            normal: [0.0, 0.0, 1.0],
            r: 1.0,
            out_cyl: 1.0,
            out_plane,
            fill,
        };
        let slab = axis_box([-12.0, -12.0, -8.0], [12.0, 12.0, 0.0]);
        let post = rod(mul(axis, -6.0), mul(axis, 12.0), 3.0);
        let (st, ct) = 30f64.to_radians().psin_cos();
        let slant = PlaneCylinder {
            big: 3.0,
            axis: [0.0, 0.0, 1.0],
            e1: [1.0, 0.0, 0.0],
            e2: [0.0, 1.0, 0.0],
            at: [0.0; 3],
            normal: [st, 0.0, ct],
            r: 1.0,
            out_cyl: -1.0,
            out_plane: -1.0,
            fill: false,
        };
        let cut = Shape::bool(
            Op::Difference,
            Primitive::Cylinder {
                frame: Frame::at([0.0, 0.0, -8.0]),
                radius: 3.0,
                height: 12.0,
            },
            Primitive::Box {
                frame: Frame {
                    origin: [-12.0 * ct, -12.0, 12.0 * st],
                    x: [ct, 0.0, -st],
                    y: [0.0, 1.0, 0.0],
                    z: [st, 0.0, ct],
                },
                size: [24.0, 24.0, 12.0],
            },
        );
        for (pc, base) in [
            (
                lean(1.0, true),
                Shape::bool(Op::Union, slab.clone(), post.clone()),
            ),
            (lean(-1.0, false), Shape::bool(Op::Difference, slab, post)),
            (slant, cut),
        ] {
            let truth = pc.truth(base.clone());
            // A box round the edge, which stays within 3/cos 40° + 2 of the axis and 2.5 of z = 0
            // (of the slant plane, within 3·tan 30° + 2).
            let (lo, hi) = ([-6.5, -5.0, -3.5], [6.5, 5.0, 3.5]);
            let n = [64, 48, 32];
            let cell: f64 = (0..3).map(|i| (hi[i] - lo[i]) / n[i] as f64).product();
            let mut got = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for l in 0..n[2] {
                        let q = [i, j, l].map(|x| x as f64 + jitter.range(0.0, 1.0));
                        let q = [0, 1, 2].map(|d| lo[d] + q[d] * (hi[d] - lo[d]) / n[d] as f64);
                        if truth.contains(q) != crate::oracle::contains(&base, q) {
                            got += cell;
                        }
                    }
                }
            }
            let want = pc.swept_volume();
            assert!(
                (got - want).abs() < 0.05 * want,
                "{}: {got} {want}",
                pc.out_plane
            );
            // The round's area against a mesh of its surface, the ball's arc between its
            // contacts at each of 2048 places round the edge.
            let mesh = super::super::curved::tests::arc_mesh(pc.r, |t| pc.spine(t), 0.0, TAU, 2048);
            let want = pc.round_area();
            assert!((mesh - want).abs() < 1e-3 * want, "{mesh} {want}");
        }
    }

    /// [`largest_round`] against the tube formula's Jacobian found round the edge: at its round
    /// the least, over 720 places, of `1 − κN·(E − C)` at the edge's foot in the plane square to
    /// the centre curve is 1/2, on the boss and in the hole alike.
    #[test]
    fn a_leaning_rounds_sections_keep_clear_of_each_other() {
        for (lean, big) in [(20.0f64, 2.0), (45.0, 3.0), (60.0, 2.0), (60.0, 4.0)] {
            let lean = lean.to_radians();
            let (axis, e1, e2) = leaning(lean);
            for out_plane in [1.0, -1.0] {
                let pc = PlaneCylinder {
                    big,
                    axis,
                    e1,
                    e2,
                    at: [0.0; 3],
                    normal: [0.0, 0.0, 1.0],
                    r: largest_round(big, lean),
                    out_cyl: 1.0,
                    out_plane,
                    fill: out_plane > 0.0,
                };
                let least = (0..720)
                    .map(|i| {
                        let t = i as f64 * TAU / 720.0;
                        let (c, c1, c2, _) = pc.spine(t);
                        let tan = unit(c1);
                        let p = crate::swept::brent(
                            |p| dot(sub(pc.edge_point(p), c), tan),
                            t - 0.6,
                            t + 0.6,
                            1e-15,
                        )
                        .expect("a foot");
                        let bend = mul(sub(c2, mul(tan, dot(c2, tan))), 1.0 / dot(c1, c1));
                        1.0 - dot(bend, sub(pc.edge_point(p), c))
                    })
                    .fold(f64::INFINITY, f64::min);
                assert!((least - 0.5).abs() < 1e-9, "{lean} {big} {least}");
            }
        }
    }

    /// Steep leans once drew a round whose sections overlapped, and the plane square to the
    /// centre curve missed the edge near its place: seeds 1 to 32 of the family now draw.
    #[test]
    fn leaning_cylinder_feet_draw_on_every_seed() {
        for seed in 1..=32 {
            let mut rng = Rng::new(seed ^ fnv("fillet-leaning-cylinder-foot"));
            for case in 0..6 {
                rng.at_case(case);
                leaning_cylinder_foot(&mut rng);
            }
        }
    }
}
