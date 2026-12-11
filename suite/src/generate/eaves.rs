//! A house with rounded upright corners under a wider roof slab: its eaves, the concave loop where
//! the house meets the slab's underside, rounded, and the slab's lower rim rounded, in either
//! order. Where the gap between the walls and the slab's side is narrower than the two rounds'
//! reach, the second round rolls onto the first, of the other convexity, all the way round. The
//! section across a run is one profile worked in its plane; each straight run is that section
//! along the run and each corner a quarter turn of it about the corner's axis.

use super::*;
use std::f64::consts::FRAC_1_SQRT_2;

/// One house and roof, in the plane of a section: `s` out from the axis of a corner, `z` up from
/// the underside.
#[derive(Clone, Copy, Debug)]
pub(super) struct House {
    /// The house's plan, `w × d`, its corners rounded `rho`, from z = −`tall` to 0.
    pub w: f64,
    pub d: f64,
    pub rho: f64,
    pub tall: f64,
    /// The slab's outline is the house's grown by `gap`, from z = 0 to `thick`.
    pub gap: f64,
    pub thick: f64,
    /// The eaves' round and the rim's.
    pub r1: f64,
    pub r2: f64,
    pub eaves_first: bool,
}

impl House {
    /// The section before either round, counter-clockwise: the axis, the house's floor and wall,
    /// the underside out to the slab's side, the side and the top.
    fn sharp(&self) -> Vec<Seg> {
        let (rho, g) = (self.rho, self.gap);
        super::plane::sharp(&[
            [0.0, -self.tall],
            [rho, -self.tall],
            [rho, 0.0],
            [rho + g, 0.0],
            [rho + g, self.thick],
            [0.0, self.thick],
        ])
    }

    /// The section after both rounds, in the order drawn: the second finds its circle against
    /// the whole smooth run beside its corner, so it lands on the first where its contact would
    /// reach past the underside's flat. `None` where a round does not fit.
    pub(super) fn section(&self) -> Option<Vec<Seg>> {
        use super::plane::{ending_at, round};
        let (eave, rim) = ([self.rho, 0.0], [self.rho + self.gap, 0.0]);
        let (first, r1, second, r2) = if self.eaves_first {
            (eave, self.r1, rim, self.r2)
        } else {
            (rim, self.r2, eave, self.r1)
        };
        let lp = self.sharp();
        let a = round(&lp, ending_at(&lp, first), r1)?;
        // The second corner ends a segment of the first's result.
        let at = a.iter().position(|s| {
            let (_, e) = super::plane::ends(s);
            (e[0] - second[0]).abs() < 1e-9 && (e[1] - second[1]).abs() < 1e-9
        })?;
        round(&a, at, r2)
    }

    /// The core under the corners' axes, and the straight runs' length.
    fn core(&self) -> (f64, f64) {
        let (a, b) = (self.w - 2.0 * self.rho, self.d - 2.0 * self.rho);
        (a * b, 2.0 * (a + b))
    }

    /// Volume and area of the solid with the section `lp`: the core's prism, the section along
    /// the runs, and a quarter turn of it at each corner, by Pappus's centroid theorem: `V =
    /// K(T + H) + L·A + 2π·∫s dA`, and every boundary curve of the section but the axis gives
    /// `L·len + 2π·∫s dl`, with the core's top and floor.
    pub(super) fn measures(&self, lp: &[Seg]) -> (f64, f64) {
        let (k, l) = self.core();
        let whole = Profile {
            loops: vec![lp.to_vec()],
        };
        let volume = k * (self.thick + self.tall) + l * whole.area() + TAU * whole.moment();
        let mut area = 2.0 * k;
        for s in lp {
            let (p, q) = super::plane::ends(s);
            if p[0].abs() < 1e-12 && q[0].abs() < 1e-12 {
                continue;
            }
            let one = Profile {
                loops: vec![vec![s.clone()]],
            };
            area += l * one.perimeter() + TAU * one.x_length();
        }
        (volume, area)
    }

    /// The solid with the section `lp`, as primitives: the core's box, the section extruded along
    /// each run and turned a quarter about each corner's axis.
    pub(super) fn solid(&self, lp: &[Seg]) -> Shape {
        let (w, d, rho) = (self.w, self.d, self.rho);
        let profile = Profile {
            loops: vec![lp.to_vec()],
        };
        let up = [0.0, 0.0, 1.0];
        let mut out: Shape =
            axis_box([rho, rho, -self.tall], [w - rho, d - rho, self.thick]).into();
        // Each side by its outward normal, the corner where its run starts going along n × up,
        // and its length; the corners turn from one side's normal to the next.
        let sides: [([f64; 2], [f64; 2], f64); 4] = [
            ([0.0, -1.0], [w - rho, rho], w - 2.0 * rho),
            ([1.0, 0.0], [w - rho, d - rho], d - 2.0 * rho),
            ([0.0, 1.0], [rho, d - rho], w - 2.0 * rho),
            ([-1.0, 0.0], [rho, rho], d - 2.0 * rho),
        ];
        for &(n, o, len) in &sides {
            let t = [n[1], -n[0], 0.0];
            let run = Primitive::Extrude {
                frame: Frame {
                    origin: [o[0], o[1], 0.0],
                    x: [n[0], n[1], 0.0],
                    y: up,
                    z: t,
                },
                profile: profile.clone(),
                height: len,
            };
            out = Shape::bool(Op::Union, out, run);
            // The corner at this run's start turns from this side's normal to the next side's.
            let turn = Primitive::Revolve {
                frame: Frame {
                    origin: [o[0], o[1], 0.0],
                    x: [n[0], n[1], 0.0],
                    y: [-n[1], n[0], 0.0],
                    z: up,
                },
                profile: profile.clone(),
                angle: FRAC_PI_2,
            };
            out = Shape::bool(Op::Union, out, turn);
        }
        out
    }

    /// The house and the slab as drawn before any round: the house's corners rounded in its
    /// outline, or left sharp for a first call to round.
    fn parts(&self, sharp_corners: bool) -> Shape {
        let (w, d, rho, g) = (self.w, self.d, self.rho, self.gap);
        let house: Shape = if sharp_corners {
            axis_box([0.0, 0.0, -self.tall], [w, d, 0.0]).into()
        } else {
            prism(
                &rounded(&rect([0.0, 0.0], [w, d]), &[rho; 4]),
                -self.tall,
                self.tall,
            )
        };
        let slab = prism(
            &rounded(&rect([-g, -g], [w + g, d + g]), &[rho + g; 4]),
            0.0,
            self.thick,
        );
        Shape::bool(Op::Union, house, slab)
    }
}

fn prism(lp: &[Seg], z: f64, h: f64) -> Shape {
    Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, z]),
        profile: Profile {
            loops: vec![lp.to_vec()],
        },
        height: h,
    }
    .into()
}

/// `fillets/onto-an-earlier-round/prism`, its 3-D loop: a house `w × d`, 3 tall, its upright
/// corners rounded ρ, under a slab 2 thick grown by `gap`. The eaves are one tangent chain round
/// the rounded corners, and so is the slab's lower rim. One is rounded and then the other: where
/// `gap` is less than the two rounds' reach the second's contact would lie past the underside's
/// flat, on the first round, which curves the other way, so the ball rolls over onto it all
/// round; at `gap = r1 + r2` the two meet at the flat's ends, and past it they stay clear. Each
/// order is determined, and they differ. The house's corners are rounded in its outline or by a
/// first call on its four uprights, each run cut flush by the floor and the underside. The eaves
/// are named by one point, or by a point on every edge of their loop in one call, the same chain.
/// The gaps are taken in turn: meeting, clear, and under the reach twice as often.
pub(super) fn eaves_under_a_rolled_rim(rng: &mut Rng) -> Drawn {
    let reach = rng.turn(4);
    loop {
        let r1 = rng.range(0.6, 1.0);
        let r2 = rng.range(0.3, 0.5);
        let gap = match reach {
            0 => r1 + r2,
            1 => r1 + r2 + rng.range(0.2, 0.6),
            _ => r1 + r2 * rng.range(0.2, 0.9),
        };
        let house = House {
            w: rng.range(10.0, 14.0),
            d: rng.range(7.0, 10.0),
            rho: rng.range(0.8, 1.5),
            tall: 3.0,
            gap,
            thick: 2.0,
            r1,
            r2,
            eaves_first: rng.next_u64().is_multiple_of(2),
        };
        let corners_by_call = rng.next_u64().is_multiple_of(3);
        let every_edge = rng.next_u64().is_multiple_of(3);
        let Some(lp) = house.section() else {
            continue;
        };
        let (volume, area) = house.measures(&lp);
        let (w, d, rho) = (house.w, house.d, house.rho);
        let mut eave_points = vec![[w / 2.0, 0.0, 0.0]];
        if every_edge {
            eave_points.extend([[w, d / 2.0, 0.0], [w / 2.0, d, 0.0], [0.0, d / 2.0, 0.0]]);
            let k = rho * (1.0 - FRAC_1_SQRT_2);
            eave_points.extend([
                [w - k, k, 0.0],
                [w - k, d - k, 0.0],
                [k, d - k, 0.0],
                [k, k, 0.0],
            ]);
        }
        let eaves = Step::Act(super::rolling::blend(Act::Fillet, eave_points, r1, vec![]));
        let rim = Step::Act(super::rolling::blend(
            Act::Fillet,
            vec![[w / 2.0, -gap, 0.0]],
            r2,
            vec![],
        ));
        let mut steps = Vec::new();
        if corners_by_call {
            let mid = -house.tall / 2.0;
            steps.push(Step::Act(super::rolling::blend(
                Act::Fillet,
                vec![[0.0, 0.0, mid], [w, 0.0, mid], [w, d, mid], [0.0, d, mid]],
                rho,
                vec![],
            )));
        }
        if house.eaves_first {
            steps.extend([eaves, rim]);
        } else {
            steps.extend([rim, eaves]);
        }
        let exact = Exact {
            result_volume: Some(volume),
            result_area: Some(area),
            chain: Some(steps),
            variant: Some("fillets/onto-an-earlier-round/prism"),
            ..Default::default()
        };
        return (house.parts(corners_by_call), house.solid(&lp), exact);
    }
}

/// One eave alone and the rim beside it, in the plane of a section across them: `s` = 1 − y, so
/// the wall y = 0 stands at s = 1 and the slab's side at s = 1 + `gap`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lone {
    /// The house `w × d × tall` with sharp corners, the slab over it grown by `gap`, `thick`.
    pub w: f64,
    pub d: f64,
    pub tall: f64,
    pub gap: f64,
    pub thick: f64,
    pub r1: f64,
    pub r2: f64,
    pub eaves_first: bool,
}

impl Lone {
    fn house(&self) -> House {
        House {
            w: self.w,
            d: self.d,
            rho: 1.0,
            tall: self.tall,
            gap: self.gap,
            thick: self.thick,
            r1: self.r1,
            r2: self.r2,
            eaves_first: self.eaves_first,
        }
    }

    /// The sections before and after the rounds: over the eave, `(sharp, rounded)`, and past its
    /// ends, where there is only the slab. Eaves first, the rim keeps past the eave the circle it
    /// has over it, which crosses the underside at `u0` out from the wall; rim first, it is the
    /// plain round there.
    pub(super) fn sections(&self) -> Option<[Vec<Seg>; 4]> {
        let h = self.house();
        let over = h.section()?;
        let (g, t) = (self.gap, self.thick);
        let end_sharp = super::plane::sharp(&[[0.0, 0.0], [1.0 + g, 0.0], [1.0 + g, t], [0.0, t]]);
        let end = if self.eaves_first {
            // The rim's arc in the section over the eave is the one that ends on the side.
            let &Seg::Arc {
                center: c, radius, ..
            } = over.iter().find(|s| {
                let (_, e) = super::plane::ends(s);
                matches!(s, Seg::Arc { .. }) && (e[0] - 1.0 - g).abs() < 1e-9
            })?
            else {
                return None;
            };
            if c[1] <= 0.0 || c[1] > radius + 1e-9 {
                return None;
            }
            let half = (radius * radius - c[1] * c[1]).max(0.0).sqrt();
            let start = (-c[1]).patan2(half);
            vec![
                Seg::Line {
                    a: [0.0, 0.0],
                    b: [c[0] + half, 0.0],
                },
                Seg::Arc {
                    center: c,
                    radius,
                    start,
                    sweep: -start,
                },
                Seg::Line {
                    a: [1.0 + g, c[1]],
                    b: [1.0 + g, t],
                },
                Seg::Line {
                    a: [1.0 + g, t],
                    b: [0.0, t],
                },
                Seg::Line {
                    a: [0.0, t],
                    b: [0.0, 0.0],
                },
            ]
        } else {
            super::plane::round(
                &end_sharp,
                super::plane::ending_at(&end_sharp, [1.0 + g, 0.0]),
                self.r2,
            )?
        };
        Some([h.sharp(), over, end_sharp, end])
    }

    /// Volume and area. Only the strip y < 1 changes: over the eave (length `w`) its section, past
    /// each end (length `gap`) the slab's, and the end faces of the eave's part at x = 0 and `w`,
    /// where the section past the end lies inside the one over the eave, so the face there is
    /// their difference; at the slab's ends the face is the section past the end. So `V = V0 +
    /// w·ΔA_over + 2g·ΔA_end` and `A = A0 + w·ΔP_over + 2g·ΔP_end + 2·ΔA_over`.
    pub(super) fn measures(&self, s: &[Vec<Seg>; 4]) -> (f64, f64) {
        let (w, d, g, t, tall) = (self.w, self.d, self.gap, self.thick, self.tall);
        let v0 = w * d * tall + (w + 2.0 * g) * (d + 2.0 * g) * t;
        let a0 = 2.0 * (w + 2.0 * g) * (d + 2.0 * g)
            + 2.0 * (w + d + 4.0 * g) * t
            + 2.0 * (w + d) * tall;
        let m = |lp: &Vec<Seg>| {
            let p = Profile {
                loops: vec![lp.clone()],
            };
            (p.area(), p.perimeter())
        };
        let [(a_s, p_s), (a_o, p_o), (a_e0, p_e0), (a_e, p_e)] =
            [&s[0], &s[1], &s[2], &s[3]].map(m);
        let (da_over, da_end) = (a_o - a_s, a_e - a_e0);
        (
            v0 + w * da_over + 2.0 * g * da_end,
            a0 + w * (p_o - p_s) + 2.0 * g * (p_e - p_e0) + 2.0 * da_over,
        )
    }

    /// The solid: the house and slab beyond y = 1, and the strip y < 1 as its sections, the one
    /// over the eave along x ∈ [0, w] and the slab's past each end.
    pub(super) fn solid(&self, s: &[Vec<Seg>; 4]) -> Shape {
        let (w, d, g, t, tall) = (self.w, self.d, self.gap, self.thick, self.tall);
        let mut out = Shape::bool(
            Op::Union,
            axis_box([0.0, 1.0, -tall], [w, d, 0.0]),
            axis_box([-g, 1.0, 0.0], [w + g, d + g, t]),
        );
        for (x, len, lp) in [(w, w, &s[1]), (0.0, g, &s[3]), (w + g, g, &s[3])] {
            let piece = Primitive::Extrude {
                frame: Frame {
                    origin: [x, 1.0, 0.0],
                    x: [0.0, -1.0, 0.0],
                    y: [0.0, 0.0, 1.0],
                    z: [-1.0, 0.0, 0.0],
                },
                profile: Profile {
                    loops: vec![lp.clone()],
                },
                height: len,
            };
            out = Shape::bool(Op::Union, out, piece);
        }
        out
    }
}

/// `fillets/onto-an-earlier-round/prism`, one eave alone: a house with sharp uprights under a
/// wider slab, the eave along one wall rounded, cut flush at its ends by the end walls' planes,
/// and the slab's lower rim on that side rounded, in either order. Where the gap is under the two
/// rounds' reach the second lands on the first. Eaves first, past the eave's flat end the round the
/// rim's ball touches ends at a convex sharp edge, which a ball inside the solid cannot ride, so
/// the rim runs straight on with the section it has over the eave, out to the slab's ends, cut
/// there by the faces it meets: past the eave only the part above the underside is taken. Every
/// fourth case has the gap past the two rounds' reach.
pub(super) fn rim_onto_a_lone_eave(rng: &mut Rng) -> Drawn {
    let clear = rng.turn(4) == 0;
    loop {
        let r1 = rng.range(0.6, 1.0);
        let r2 = rng.range(0.3, 0.5);
        let gap = if clear {
            r1 + r2 + rng.range(0.2, 0.6)
        } else {
            r1 + r2 * rng.range(0.25, 0.75)
        };
        let lone = Lone {
            w: rng.range(10.0, 14.0),
            d: rng.range(7.0, 10.0),
            tall: 3.0,
            gap,
            thick: 2.0,
            r1,
            r2,
            eaves_first: rng.next_u64().is_multiple_of(2),
        };
        let Some(s) = lone.sections() else {
            continue;
        };
        let (volume, area) = lone.measures(&s);
        let w = lone.w;
        let eave = Step::Act(super::rolling::blend(
            Act::Fillet,
            vec![[w / 2.0, 0.0, 0.0]],
            r1,
            vec![],
        ));
        let rim = Step::Act(super::rolling::blend(
            Act::Fillet,
            vec![[w / 2.0, -gap, 0.0]],
            r2,
            vec![],
        ));
        let steps = if lone.eaves_first {
            vec![eave, rim]
        } else {
            vec![rim, eave]
        };
        let (g, t) = (gap, lone.thick);
        let base = Shape::bool(
            Op::Union,
            axis_box([0.0, 0.0, -lone.tall], [w, lone.d, 0.0]),
            axis_box([-g, -g, 0.0], [w + g, lone.d + g, t]),
        );
        let exact = Exact {
            result_volume: Some(volume),
            result_area: Some(area),
            chain: Some(steps),
            variant: Some("fillets/onto-an-earlier-round/prism"),
            ..Default::default()
        };
        return (base, lone.solid(&s), exact);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle;
    use crate::swept::integrate;

    /// ∫ f over [a, b] in `x = m − h·cos t`, which takes out a square root at either end.
    fn ends(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
        let (m, h) = ((a + b) / 2.0, (b - a) / 2.0);
        integrate(|t| f(m - h * t.cos()) * h * t.sin(), 0.0, PI)
    }

    /// The section's outer reach at height `z` and the heights where it changes curve, from the
    /// two circles alone: the eave's about `(r1, z_e)` and the rim's about `(g − r2, z_r)` out from
    /// the wall, tangent to each other where the second lands on the first. Worked here without
    /// the plane module, for the landing draws.
    fn reach(h: &House, z: f64) -> (f64, [f64; 3]) {
        let (r1, r2, g) = (h.r1, h.r2, h.gap);
        let q = g - r2 - r1;
        let lift = ((r1 + r2) * (r1 + r2) - q * q).sqrt();
        let (e, c) = if h.eaves_first {
            ([r1, -r1], [g - r2, -r1 + lift])
        } else {
            ([r1, r2 - lift], [g - r2, r2])
        };
        let t = r1 / (r1 + r2);
        let p = [e[0] + t * (c[0] - e[0]), e[1] + t * (c[1] - e[1])];
        let out = if z >= c[1] {
            g
        } else if z >= p[1] {
            c[0] + (r2 * r2 - (z - c[1]) * (z - c[1])).max(0.0).sqrt()
        } else if z >= e[1] {
            e[0] - (r1 * r1 - (z - e[1]) * (z - e[1])).max(0.0).sqrt()
        } else {
            0.0
        };
        (h.rho + out, [e[1], p[1], c[1]])
    }

    fn landing(rng: &mut Rng) -> House {
        let (r1, r2) = (rng.range(0.6, 1.0), rng.range(0.3, 0.5));
        House {
            w: rng.range(10.0, 14.0),
            d: rng.range(7.0, 10.0),
            rho: rng.range(0.8, 1.5),
            tall: 3.0,
            gap: r1 + r2 * rng.range(0.2, 0.9),
            thick: 2.0,
            r1,
            r2,
            eaves_first: rng.next_u64().is_multiple_of(2),
        }
    }

    /// For draws where the second round lands on the first, the volume taken slice by slice: at
    /// height `z` the plan is the core grown by the section's reach `s(z)`, of area
    /// `K + L·s + π·s²`, integrated piece by piece between the heights where `s` changes curve.
    #[test]
    fn landing_sections_meet_their_slices() {
        let mut rng = Rng::new(17);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..200 {
            let h = landing(&mut rng);
            let Some(lp) = h.section() else {
                panic!("{h:?}: {:?}", h.sharp());
            };
            let (v, _) = h.measures(&lp);
            let (k, l) = h.core();
            let plan = |z: f64| {
                let s = reach(&h, z).0;
                k + l * s + PI * s * s
            };
            let (_, knots) = reach(&h, 0.0);
            let mut cuts = vec![-h.tall, h.thick];
            cuts.extend(knots);
            cuts.sort_by(f64::total_cmp);
            let got: f64 = cuts.windows(2).map(|c| ends(plan, c[0], c[1])).sum();
            assert!((got - v).abs() < 1e-10 * v, "{h:?}: {got} {v}");
            seen.insert(h.eaves_first);
        }
        assert_eq!(seen.len(), 2);
    }

    /// The shape holds what the section says: a point's distance in plan from the core is its
    /// `s`, and it is held where the section holds `(s, z)`, about the corners and along the runs.
    #[test]
    fn the_shape_is_the_section_turned_and_run() {
        let mut rng = Rng::new(21);
        let mut checked = 0;
        for _ in 0..12 {
            let h = landing(&mut rng);
            let lp = h.section().unwrap();
            let want = h.solid(&lp);
            let profile = Profile {
                loops: vec![lp.clone()],
            };
            let (lo, hi) = ([h.rho, h.rho], [h.w - h.rho, h.d - h.rho]);
            let held = |p: Vec3| {
                let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
                let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
                let s = dx.hypot(dy);
                profile.contains([s, p[2]])
            };
            let mut sampler = Rng::new(5);
            for _ in 0..400 {
                let p = [
                    sampler.range(-1.5, h.w + 1.5),
                    sampler.range(-1.5, h.d + 1.5),
                    sampler.range(-h.tall - 0.5, h.thick + 0.5),
                ];
                let near = [[1e-6, 0.0, 0.0], [0.0, 1e-6, 0.0], [0.0, 0.0, 1e-6]]
                    .iter()
                    .flat_map(|d| {
                        [1.0, -1.0].map(|k| [p[0] + k * d[0], p[1] + k * d[1], p[2] + k * d[2]])
                    })
                    .all(|q| held(q) == held(p));
                if near {
                    assert_eq!(oracle::contains(&want, p), held(p), "{p:?} {h:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 4000, "{checked}");
    }

    /// The spec's worked figures from an independent script: house 12 × 8, ρ = 1, under a slab
    /// grown 0.9, eaves 0.75 and rim 0.4, either order.
    #[test]
    fn the_spec_s_worked_figures() {
        for (first, v, a) in [
            (true, 553.306444341, 448.443914455),
            (false, 552.288853523, 448.288389875),
        ] {
            let h = House {
                w: 12.0,
                d: 8.0,
                rho: 1.0,
                tall: 3.0,
                gap: 0.9,
                thick: 2.0,
                r1: 0.75,
                r2: 0.4,
                eaves_first: first,
            };
            let lp = h.section().unwrap();
            let (gv, ga) = h.measures(&lp);
            assert!((gv - v).abs() < 1e-8, "{first}: {gv} {v}");
            assert!((ga - a).abs() < 1e-8, "{first}: {ga} {a}");
        }
    }

    fn lone(rng: &mut Rng) -> Lone {
        let (r1, r2) = (rng.range(0.6, 1.0), rng.range(0.3, 0.5));
        Lone {
            w: rng.range(10.0, 14.0),
            d: rng.range(7.0, 10.0),
            tall: 3.0,
            gap: if rng.next_u64().is_multiple_of(4) {
                r1 + r2 + rng.range(0.2, 0.6)
            } else {
                r1 + r2 * rng.range(0.25, 0.75)
            },
            thick: 2.0,
            r1,
            r2,
            eaves_first: rng.next_u64().is_multiple_of(2),
        }
    }

    /// The lone eave's volume from its two circles alone, in `u` out from the wall: the eave's
    /// about `e`, the rim's about `c`, tangent at `p` where one lands on the other, or apart. Eaves
    /// first, the removal under the rim's lower arc above the underside (along the whole slab) and
    /// above the eave's arc below it (along the eave), against the eave's spandrel; rim first, the
    /// rim's spandrel along the slab and the eave's fill under it, between the wall, the eave's
    /// arc and the underside or the rim's arc. Each by quadrature.
    fn lone_volume(l: &Lone) -> f64 {
        let (r1, r2, g, w) = (l.r1, l.r2, l.gap, l.w);
        let (s1, s2) = (r1 * r1 * (1.0 - PI / 4.0), r2 * r2 * (1.0 - PI / 4.0));
        let v0 = w * l.d * l.tall + (w + 2.0 * g) * (l.d + 2.0 * g) * l.thick;
        let q = g - r1 - r2;
        let lands = q < 0.0;
        let lift = if lands {
            ((r1 + r2) * (r1 + r2) - q * q).sqrt()
        } else {
            0.0
        };
        let circle = |c: [f64; 2], r: f64, u: f64, up: bool| {
            let h = (r * r - (u - c[0]) * (u - c[0])).max(0.0).sqrt();
            if up { c[1] + h } else { c[1] - h }
        };
        if l.eaves_first {
            let (e, c) = if lands {
                ([r1, -r1], [g - r2, -r1 + lift])
            } else {
                ([r1, -r1], [g - r2, r2])
            };
            let pu = if lands {
                e[0] + r1 / (r1 + r2) * (c[0] - e[0])
            } else {
                g - r2
            };
            let u0 = c[0] + (r2 * r2 - c[1] * c[1]).sqrt();
            let low = |u: f64| circle(c, r2, u, false);
            let a_up = ends(|u| low(u).max(0.0), u0, g);
            let top_of_fill = |u: f64| if u < r1 { circle(e, r1, u, true) } else { 0.0 };
            let below = |u: f64| (low(u).min(0.0) - top_of_fill(u)).max(0.0);
            // Below the underside the removal runs from the landing out past the rim's arc's
            // crossing to the eave's end, split where either changes.
            let mut knots = [pu, u0.max(pu), r1.max(pu)];
            knots.sort_by(f64::total_cmp);
            let a_dn: f64 = knots.windows(2).map(|k| ends(below, k[0], k[1])).sum();
            v0 + s1 * w - (a_up + a_dn) * w - 2.0 * g * a_up
        } else {
            let (e, c) = if lands {
                ([r1, r2 - lift], [g - r2, r2])
            } else {
                ([r1, -r1], [g - r2, r2])
            };
            let pu = if lands {
                c[0] + r2 / (r1 + r2) * (e[0] - c[0])
            } else {
                r1
            };
            let top = |u: f64| {
                if u <= c[0] {
                    0.0
                } else {
                    circle(c, r2, u, false)
                }
            };
            let fill = |u: f64| (top(u) - circle(e, r1, u, true)).max(0.0);
            let f = if pu > c[0] {
                ends(fill, 0.0, c[0]) + ends(fill, c[0], pu)
            } else {
                ends(fill, 0.0, pu)
            };
            v0 - s2 * (w + 2.0 * g) + f * w
        }
    }

    /// The lone eave's measures by sections against its circles worked by quadrature, over draws
    /// where one round lands on the other and where they stay clear, in both orders.
    #[test]
    fn a_lone_eave_meets_its_circles() {
        let mut rng = Rng::new(29);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..200 {
            let l = lone(&mut rng);
            let s = l.sections().unwrap();
            let (v, _) = l.measures(&s);
            let got = lone_volume(&l);
            assert!((got - v).abs() < 1e-10 * v, "{l:?}: {got} {v}");
            seen.insert((l.eaves_first, l.gap < l.r1 + l.r2));
        }
        assert_eq!(seen.len(), 4);
    }

    /// The lone eave's shape holds what its sections say: over the eave the first, past its ends
    /// the second, and the house and slab beyond the strip.
    #[test]
    fn a_lone_eave_s_shape_is_its_sections() {
        let mut rng = Rng::new(31);
        let mut checked = 0;
        for _ in 0..12 {
            let l = lone(&mut rng);
            let s = l.sections().unwrap();
            let want = l.solid(&s);
            let [_, over, _, end] = &s;
            let (over, end) = (
                Profile {
                    loops: vec![over.clone()],
                },
                Profile {
                    loops: vec![end.clone()],
                },
            );
            let (w, d, g) = (l.w, l.d, l.gap);
            let held = |p: Vec3| {
                if p[0] < -g || p[0] > w + g || p[1] > d + g || p[2] < -l.tall || p[2] > l.thick {
                    return false;
                }
                let inside = (0.0..=w).contains(&p[0]);
                if p[1] >= 1.0 {
                    return p[2] >= 0.0 || (inside && p[1] <= d);
                }
                let q = [1.0 - p[1], p[2]];
                if inside {
                    over.contains(q)
                } else {
                    end.contains(q)
                }
            };
            let mut sampler = Rng::new(7);
            for _ in 0..600 {
                let p = [
                    sampler.range(-1.5, w + 1.5),
                    sampler.range(-1.5, 2.0),
                    sampler.range(-1.0, 0.8),
                ];
                let near = [[1e-6, 0.0, 0.0], [0.0, 1e-6, 0.0], [0.0, 0.0, 1e-6]]
                    .iter()
                    .flat_map(|d| {
                        [1.0, -1.0].map(|k| [p[0] + k * d[0], p[1] + k * d[1], p[2] + k * d[2]])
                    })
                    .all(|q| held(q) == held(p));
                if near {
                    assert_eq!(oracle::contains(&want, p), held(p), "{p:?} {l:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 6000, "{checked}");
    }

    /// The spec's worked figures for the lone eave from an independent script: house 12 × 8,
    /// gap 0.9, eave 0.75 and rim 0.4, either order.
    #[test]
    fn a_lone_eave_s_worked_figures() {
        for (first, v, a) in [
            (true, 559.56466376, 479.185756162),
            (false, 559.25267632, 479.092929733),
        ] {
            let l = Lone {
                w: 12.0,
                d: 8.0,
                tall: 3.0,
                gap: 0.9,
                thick: 2.0,
                r1: 0.75,
                r2: 0.4,
                eaves_first: first,
            };
            let s = l.sections().unwrap();
            let (gv, ga) = l.measures(&s);
            assert!((gv - v).abs() < 1e-7, "{first}: {gv} {v}");
            assert!((ga - a).abs() < 1e-7, "{first}: {ga} {a}");
        }
    }
}
