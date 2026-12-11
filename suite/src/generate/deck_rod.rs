//! A leaning rod's foot round crossing from a flat floor onto a cylindrical deck. The floor is
//! flat for y ≤ 0 and rolls over for y ≥ 0 onto the cylinder of radius 10 about the line
//! y = 0, z = −10 along x, tangent to the flat along y = 0. A rod of radius 1.5 leans out of it
//! across that line, so its foot is two edges, one on the flat and one on the deck, meeting
//! tangentially: one chain. The ball rounding it touches the rod and the flat, then the rod and
//! the deck, its centre held `r` from both by the ball-path engine; the fill is the region it
//! leaves between itself and the edge, by the tube formula section by section.

use super::ballpath::{self, Param, Path, Segment, Side, Span, Surf, add, cross, dot, mul, sub};
use super::*;
use crate::portable::Portable;
use std::f64::consts::PI;
#[cfg(test)]
use std::f64::consts::TAU;

/// The deck's radius; the floor's half width in x, its reach back over the flat and on over the
/// deck, and its depth below the flat.
const DECK: f64 = 10.0;
const HALF: f64 = 8.0;
const BACK: f64 = 8.0;
const ON: f64 = 6.0;
const DEPTH: f64 = 3.0;
/// The rod's radius, where its axis meets the plane z = 0, and its ends along the axis.
const RHO: f64 = 1.5;
const AT: Vec3 = [0.0, 0.3, 0.0];
const BOTTOM: f64 = -2.0;
const TOP: f64 = 6.0;
/// The round's radius.
pub(super) const ROUND: f64 = 0.6;

/// The leans drawn: 10° along the deck's line (toward +x), onto the deck (+y), and back over
/// the flat (−y).
pub(super) const LEANS: [[f64; 2]; 3] = [[10.0, 0.0], [0.0, 10.0], [0.0, -10.0]];

/// The floor's top at `y`, and its slope.
pub(super) fn top(y: f64) -> (f64, f64) {
    if y <= 0.0 {
        (0.0, 0.0)
    } else {
        let w = (DECK * DECK - y * y).sqrt();
        (w - DECK, -y / w)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DeckRod {
    /// The rod's axis, a unit vector.
    pub k: Vec3,
    pub r: f64,
    /// Where the axis meets the plane z = 0.
    pub at: Vec3,
}

// The measures are worked in the tests, which keep the draws' table.
#[cfg_attr(not(test), allow(dead_code))]
impl DeckRod {
    pub(super) fn new(lean: [f64; 2], r: f64) -> DeckRod {
        let [ax, ay] = lean.map(|d: f64| d.to_radians().ptan());
        let k = [ax, ay, 1.0];
        let n = dot(k, k).sqrt();
        DeckRod {
            k: mul(k, 1.0 / n),
            r,
            at: AT,
        }
    }

    /// Two unit vectors square to the axis and to each other, the first toward −y.
    fn frame(&self) -> (Vec3, Vec3) {
        let d = [0.0, -1.0, 0.0];
        let e1 = sub(d, mul(self.k, dot(d, self.k)));
        let e1 = mul(e1, 1.0 / dot(e1, e1).sqrt());
        (e1, cross(self.k, e1))
    }

    fn rod(&self) -> Surf {
        Surf::Cyl {
            o: self.at,
            a: self.k,
            r: RHO,
        }
    }

    fn flat() -> Surf {
        Surf::Plane {
            o: [0.0; 3],
            n: [0.0, 0.0, 1.0],
        }
    }

    fn deck() -> Surf {
        Surf::Cyl {
            o: [0.0, 0.0, -DECK],
            a: [1.0, 0.0, 0.0],
            r: DECK,
        }
    }

    /// The floor as the ball sees it: the flat where the centre lies over y ≤ 0, the deck past.
    fn floor() -> Side {
        Side {
            parts: vec![
                (Self::flat(), Some(([0.0; 3], [0.0, -1.0, 0.0]))),
                (Self::deck(), None),
            ],
        }
    }

    /// The path of centres, by angle about the rod's axis from `e1`, split where the floor's
    /// contact passes from the flat to the deck and back.
    pub(super) fn path(&self) -> Path {
        let (e1, _) = self.frame();
        let r = self.r;
        // At angle −π the centre lies toward +y.
        let start = add(
            add(self.at, mul(e1, -(RHO + r))),
            mul(self.k, r / self.k[2]),
        );
        Path::build(
            &[Segment {
                a: Self::floor(),
                sa: r,
                b: Side::one(self.rod()),
                sb: r,
                param: Param::Turn {
                    o: self.at,
                    a: self.k,
                    x: e1,
                },
                t0: -PI,
                t1: PI,
            }],
            start,
        )
    }

    /// Where the ray `o + λu` from a centre first meets the solid past the ball: the flat (0),
    /// the deck (1) or the rod (2), with the solid's outward unit normal there.
    fn hit(&self, o: Vec3, u: Vec3) -> (f64, u32, Vec3) {
        let min = self.r * (1.0 - 1e-9);
        let mut best = (f64::INFINITY, u32::MAX, [0.0; 3]);
        let at = |l: f64| add(o, mul(u, l));
        if let Some(&l) = Self::flat().hits(o, u).first()
            && l >= min
            && at(l)[1] <= 0.0
        {
            best = (l, 0, [0.0, 0.0, 1.0]);
        }
        for (id, s) in [(1u32, Self::deck()), (2, self.rod())] {
            for l in s.hits(o, u) {
                if l >= min && l < best.0 && (id != 1 || at(l)[1] >= 0.0) {
                    best = (l, id, s.grad(at(l)));
                    break;
                }
            }
        }
        best
    }

    /// What a ray from a centre keeps: from the ball to the solid, and how fast its far end moves
    /// as the face there is pushed out along its normal.
    fn span(&self, o: Vec3, u: Vec3) -> Span {
        let (l, id, n) = self.hit(o, u);
        (self.r, l, id, 0.0, 1.0 / dot(u, n).abs())
    }

    /// What the round fills, and the area of the faces it covers, the strips on the floor and on
    /// the rod: the fill's growth as those faces are pushed out.
    pub(super) fn fill(&self, path: &Path, tol: f64) -> [f64; 2] {
        ballpath::volume_span(path, &|o, u| self.span(o, u), &|_, _| vec![], &[], tol)
    }

    /// Where the ruling `r'` from the axis at angle φ meets the floor's top, along the axis from
    /// the plane of `AT` square to it, and whether on the deck.
    fn foot_on(&self, rho: f64, phi: f64) -> (f64, bool) {
        let (e1, e2) = self.frame();
        let (s, c) = phi.psin_cos();
        let q = add(self.at, add(mul(e1, rho * c), mul(e2, rho * s)));
        let k = self.k;
        let flat = -q[2] / k[2];
        if q[1] + flat * k[1] <= 0.0 {
            return (flat, false);
        }
        // (q_y + s k_y)² + (q_z + D + s k_z)² = D², the upper root.
        let (qy, qz) = (q[1], q[2] + DECK);
        let a = k[1] * k[1] + k[2] * k[2];
        let b = 2.0 * (qy * k[1] + qz * k[2]);
        let c = qy * qy + qz * qz - DECK * DECK;
        let roots = ballpath::quadratic(a, b, c);
        (roots[roots.len() - 1], true)
    }

    /// `∫ f(φ) dφ` over the turn, split where the ruling's foot passes between flat and deck.
    fn round_turn(&self, rho: f64, f: &dyn Fn(f64) -> f64, tol: f64) -> f64 {
        let cuts = ballpath::breaks(&|p| u32::from(self.foot_on(rho, p).1), -PI, PI);
        cuts.windows(2)
            .map(|w| ballpath::adaptive(f, w[0], w[1], tol))
            .sum()
    }

    /// The rod above the floor: its volume, the disc square to the axis carried from the floor
    /// up to the cap; and its side, each ruling from the floor to the cap.
    pub(super) fn rod_above(&self, tol: f64) -> (f64, f64) {
        let len = |rho: f64, p: f64| TOP - self.foot_on(rho, p).0;
        let volume = ballpath::adaptive(
            &|rho| rho * self.round_turn(rho, &|p| len(rho, p), tol * 1e-2),
            0.0,
            RHO,
            tol,
        );
        let side = RHO * self.round_turn(RHO, &|p| len(RHO, p), tol);
        (volume, side)
    }

    /// The rod's foot on the floor's top, by the surface's element `√(1 + top′²)` over its plan:
    /// at each y the stretch of x inside the rod, `√disc / a` of the quadratic `|p − axis|² = ρ²`,
    /// with y run by `y₀ + (y₁ − y₀)(1 − cos θ)/2` so the square roots at the ends are smooth.
    pub(super) fn footprint(&self, tol: f64) -> f64 {
        let k = self.k;
        let disc = |y: f64| {
            let (z, _) = top(y);
            let d = [0.0, y - self.at[1], z - self.at[2]];
            let b0 = d[1] * d[1] + d[2] * d[2];
            let c0 = d[1] * k[1] + d[2] * k[2];
            let a = 1.0 - k[0] * k[0];
            let b = -2.0 * k[0] * c0;
            let c = b0 - c0 * c0 - RHO * RHO;
            (b * b - 4.0 * a * c, a)
        };
        let lo = crate::swept::brent(|y| disc(y).0, self.at[1] - 3.0, self.at[1], 1e-15)
            .expect("a back end");
        let hi = crate::swept::brent(|y| disc(y).0, self.at[1], self.at[1] + 3.0, 1e-15)
            .expect("a front end");
        let y = |th: f64| lo + (hi - lo) * (1.0 - th.pcos()) / 2.0;
        let f = |th: f64| {
            let yy = y(th);
            let (d, a) = disc(yy);
            let (_, slope) = top(yy);
            d.max(0.0).sqrt() / a * (1.0 + slope * slope).sqrt() * (hi - lo) / 2.0 * th.psin()
        };
        if hi <= 0.0 || lo >= 0.0 {
            return ballpath::adaptive(&f, 0.0, PI, tol);
        }
        let mid = (1.0 - 2.0 * (0.0 - lo) / (hi - lo)).pacos();
        ballpath::adaptive(&f, 0.0, mid, tol) + ballpath::adaptive(&f, mid, PI, tol)
    }

    /// The solid: the floor and the rod.
    pub(super) fn base(&self) -> Shape {
        let (y1, _) = top(ON);
        let start = (y1 + DECK).patan2(ON);
        let floor = Primitive::Extrude {
            frame: Frame {
                origin: [-HALF, 0.0, 0.0],
                x: [0.0, 1.0, 0.0],
                y: [0.0, 0.0, 1.0],
                z: [1.0, 0.0, 0.0],
            },
            profile: Profile {
                loops: vec![vec![
                    Seg::Line {
                        a: [-BACK, -DEPTH],
                        b: [ON, -DEPTH],
                    },
                    Seg::Line {
                        a: [ON, -DEPTH],
                        b: [ON, y1],
                    },
                    Seg::Arc {
                        center: [0.0, -DECK],
                        radius: DECK,
                        start,
                        sweep: PI / 2.0 - start,
                    },
                    Seg::Line {
                        a: [0.0, 0.0],
                        b: [-BACK, 0.0],
                    },
                    Seg::Line {
                        a: [-BACK, 0.0],
                        b: [-BACK, -DEPTH],
                    },
                ]],
            },
            height: 2.0 * HALF,
        };
        let rod = rod(
            add(self.at, mul(self.k, BOTTOM)),
            add(self.at, mul(self.k, TOP)),
            RHO,
        );
        Shape::bool(Op::Union, floor, rod)
    }

    /// The floor's volume and area in closed form: the flat's slab and the deck's, whose top
    /// `√(D² − y²) − D` integrates to `(y/2)√(D² − y²) + (D²/2) asin(y/D) − D y`, and whose arc is
    /// `D asin(y/D)` long.
    pub(super) fn floor_measures() -> (f64, f64) {
        let (z1, _) = top(ON);
        let w = (DECK * DECK - ON * ON).sqrt();
        let deck_top = ON / 2.0 * w + DECK * DECK / 2.0 * (ON / DECK).pasin() - DECK * ON;
        let end = BACK * DEPTH + deck_top + DEPTH * ON;
        let volume = 2.0 * HALF * end;
        let area = 2.0 * HALF * (BACK + ON)
            + 2.0 * HALF * BACK
            + 2.0 * HALF * DECK * (ON / DECK).pasin()
            + 2.0 * end
            + 2.0 * HALF * DEPTH
            + 2.0 * HALF * (z1 + DEPTH);
        (volume, area)
    }

    /// The result's volume and area, and the pieces: the solid's, the fill's, the strips', the
    /// round's.
    pub(super) fn measures(&self, tol: f64) -> ([f64; 2], [f64; 4]) {
        let path = self.path();
        let (fv, fa) = Self::floor_measures();
        let (rv, side) = self.rod_above(tol);
        let foot = self.footprint(tol);
        let [fill, strips] = self.fill(&path, tol);
        let round = ballpath::round_area(&path, self.r, tol);
        let base_v = fv + rv;
        let base_a = fa - foot + side + PI * RHO * RHO;
        (
            [base_v + fill, base_a - strips + round],
            [base_v, base_a, fill, strips],
        )
    }

    /// The suite's membership: the solid with the round's fill.
    pub(super) fn truth(&self) -> crate::swept::Truth {
        crate::swept::Truth {
            base: self.base(),
            sweeps: vec![crate::swept::Sweep {
                spine: self.path().spine(256, true),
                section: crate::swept::Section::Round {
                    radius: self.r,
                    reach: self.r * 2.5,
                },
                fill: true,
            }],
            cut: vec![],
            join: vec![],
        }
    }

    /// A point of the foot: on the ruling at angle `phi` about the axis.
    pub(super) fn foot_point(&self, phi: f64) -> Vec3 {
        let (e1, e2) = self.frame();
        let (s, c) = phi.psin_cos();
        let q = add(self.at, add(mul(e1, RHO * c), mul(e2, RHO * s)));
        add(q, mul(self.k, self.foot_on(RHO, phi).0))
    }
}

/// Each lean's result, volume and area, from the engine: the test recomputes them.
const DECK_FIGURES: [[f64; 2]; 3] = [
    [654.1344838256366, 650.0657749052936],
    [654.0999344002113, 650.217971412052],
    [654.1710407333562, 649.9460738310595],
];

/// `fillets/foot-across-a-flat-onto-a-deck`: a leaning rod's foot, which crosses from a flat
/// floor onto a cylindrical deck tangent to it, rounded in one call: the ball touches the rod
/// and the flat, then the rod and the deck, along the one tangent chain. Volume and area exact. The
/// leans are taken in turn.
pub(super) fn foot_across_a_flat_onto_a_deck(r: &mut Rng) -> Drawn {
    let k = r.turn(LEANS.len());
    let d = DeckRod::new(LEANS[k], ROUND);
    let base = d.base();
    // Name the foot on the flat (toward −y) or on the deck (toward +y).
    let phi = if r.next_u64().is_multiple_of(2) {
        r.range(-0.8, 0.8)
    } else {
        r.range(2.6, 3.6)
    };
    let exact = Exact {
        result_volume: Some(DECK_FIGURES[k][0]),
        result_area: Some(DECK_FIGURES[k][1]),
        chain: Some(vec![Step::Act(rolling::blend(
            Act::Fillet,
            vec![d.foot_point(phi)],
            d.r,
            vec![],
        ))]),
        truth: Some(d.truth()),
        variant: Some("fillets/foot-across-a-flat-onto-a-deck"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each lean's pieces against a separate script in the scratch notes: the rod above the floor
    /// and its side by 2D quadrature along its rulings, its foot and the two strips by Green's
    /// theorem round closed curves on the floor (`∮ −H(y) dx`, `H′` the surface's element) and
    /// on the unrolled rod, the round by a triangulated mesh extrapolated, and the fill by a
    /// jittered grid of cells 0.01 against the closing of the air by balls of radius r (a point
    /// is filled iff no centre at least r from the floor and the rod lies within r of it).
    #[test]
    fn the_pieces_meet_the_separate_working() {
        // [rod above, side, foot, floor strip + rod strip, round, fill]
        let want = [
            [
                42.599266358906,
                56.979989262401,
                7.196560136346,
                11.920337630836,
                9.823811875,
                0.734319,
            ],
            [
                42.599348886874,
                56.978820208446,
                7.135230219813,
                11.742216974698,
                9.737726948,
                0.699621,
            ],
            [
                42.607865697527,
                57.003250256273,
                7.262475042329,
                12.065592062964,
                9.892019079,
                0.762430,
            ],
        ];
        for (lean, w) in LEANS.iter().zip(want) {
            let d = DeckRod::new(*lean, ROUND);
            let path = d.path();
            let (v, side) = d.rod_above(1e-12);
            let [fill, strips] = d.fill(&path, 1e-12);
            let round = ballpath::round_area(&path, d.r, 1e-12);
            let got = [v, side, d.footprint(1e-12), strips, round, fill];
            for (i, tol) in [1e-10, 1e-10, 1e-10, 1e-10, 5e-8, 3e-4]
                .into_iter()
                .enumerate()
            {
                assert!(
                    (got[i] - w[i]).abs() < tol * w[i],
                    "{lean:?} piece {i}: {} against {}",
                    got[i],
                    w[i]
                );
            }
        }
    }

    /// The table is the engine's, again.
    #[test]
    fn the_figures_are_the_tables() {
        for (k, lean) in LEANS.iter().enumerate() {
            let d = DeckRod::new(*lean, ROUND);
            let ([v, a], _) = d.measures(1e-11);
            let [tv, ta] = DECK_FIGURES[k];
            assert!((v - tv).abs() < 1e-9 * tv, "{k}: {v} against {tv}");
            assert!((a - ta).abs() < 1e-9 * ta, "{k}: {a} against {ta}");
        }
    }

    /// The floor's closed forms against the shoelace formula over its profile, the deck's arc
    /// cut into many chords and the error extrapolated away.
    #[test]
    fn the_floor_keeps_its_profile() {
        let (v, a) = DeckRod::floor_measures();
        let (z1, _) = top(ON);
        let profile = |n: usize| {
            let mut pts = vec![[-BACK, -DEPTH], [ON, -DEPTH], [ON, z1]];
            for i in 1..n {
                let y = ON * (1.0 - i as f64 / n as f64);
                pts.push([y, top(y).0]);
            }
            pts.push([0.0, 0.0]);
            pts.push([-BACK, 0.0]);
            let m = pts.len();
            let (mut area, mut len) = (0.0, 0.0);
            for i in 0..m {
                let (p, q) = (pts[i], pts[(i + 1) % m]);
                area += (p[0] * q[1] - q[0] * p[1]) / 2.0;
                len += (q[0] - p[0]).hypot(q[1] - p[1]);
            }
            (area, len)
        };
        let ((a1, l1), (a2, l2)) = (profile(2000), profile(4000));
        let (end, perimeter) = ((4.0 * a2 - a1) / 3.0, (4.0 * l2 - l1) / 3.0);
        assert!((v - 2.0 * HALF * end).abs() < 1e-9, "{v} {end}");
        assert!(
            (a - (2.0 * end + 2.0 * HALF * perimeter)).abs() < 1e-9,
            "{a}"
        );
    }

    /// The truth fills the corner at the foot on the flat and on the deck, and leaves the air
    /// past the ball.
    #[test]
    fn the_truth_fills_the_foot() {
        for lean in LEANS {
            let d = DeckRod::new(lean, ROUND);
            let t = d.truth();
            for phi in [0.0, PI * 0.95, PI / 2.0] {
                let f = d.foot_point(phi);
                let (e1, e2) = d.frame();
                let (s, c) = phi.psin_cos();
                let out = add(mul(e1, c), mul(e2, s));
                // Just out from the rod and just above the floor, in the corner.
                let near = add(add(f, mul(out, 0.03)), [0.0, 0.0, 0.03]);
                assert!(t.contains(near), "{lean:?} {phi}");
                let far = add(add(f, mul(out, 1.2)), [0.0, 0.0, 1.2]);
                assert!(!t.contains(far), "{lean:?} {phi}");
            }
        }
    }

    #[test]
    fn the_family_draws_quickly() {
        let mut r = Rng::new(7);
        let start = std::time::Instant::now();
        for case in 0..3 {
            r.at_case(case);
            let (_, _, e) = foot_across_a_flat_onto_a_deck(&mut r);
            assert!(e.result_volume.unwrap() > 600.0);
        }
        assert!(start.elapsed().as_secs_f64() < 3.0);
    }

    #[test]
    #[ignore = "prints the figures for the table"]
    fn print_deck_figures() {
        for (k, lean) in LEANS.iter().enumerate() {
            let d = DeckRod::new(*lean, ROUND);
            let start = std::time::Instant::now();
            let (res, parts) = d.measures(1e-11);
            eprintln!(
                "deck {k} {lean:?}: [{:?}, {:?}] parts {parts:?} in {:.1}s",
                res[0],
                res[1],
                start.elapsed().as_secs_f64()
            );
        }
    }

    /// An upright rod on the flat alone: the fill turns the corner's section, the square less
    /// the quarter disc, its centroid `r(10 − 3π)/(12 − 3π)` out from the rod (Pappus); the
    /// strips are the annulus on the floor and the band on the rod; the round is the quarter
    /// torus, its arc's centroid `ρ + r − 2r/π` from the axis.
    #[test]
    fn an_upright_rod_on_the_flat_keeps_the_closed_forms() {
        let r = ROUND;
        let d = DeckRod {
            k: [0.0, 0.0, 1.0],
            r,
            at: [0.0, -4.0, 0.0],
        };
        let path = d.path();
        let [fill, strips] = d.fill(&path, 1e-12);
        let round = ballpath::round_area(&path, r, 1e-12);
        let bar = r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
        let want = TAU * (RHO + bar) * (1.0 - PI / 4.0) * r * r;
        assert!((fill - want).abs() < 1e-10, "fill {fill} against {want}");
        let want = PI * ((RHO + r).powi(2) - RHO * RHO) + TAU * RHO * r;
        assert!(
            (strips - want).abs() < 1e-10,
            "strips {strips} against {want}"
        );
        let want = PI * PI * r * (RHO + r) - TAU * r * r;
        assert!((round - want).abs() < 1e-10, "round {round} against {want}");
        let (v, side) = d.rod_above(1e-12);
        assert!((v - PI * RHO * RHO * TOP).abs() < 1e-10, "{v}");
        assert!((side - TAU * RHO * TOP).abs() < 1e-10, "{side}");
        assert!((d.footprint(1e-12) - PI * RHO * RHO).abs() < 1e-10);
    }
}
