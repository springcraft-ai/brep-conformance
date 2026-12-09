//! Rims that all but run on: a plate whose plan runs from one arc into a tighter one at a slight
//! kink, and a box whose top loop turns slight corners, each rim rounded with every edge named.
//! The contract's chain rule has no angular tolerance: an edge carries a chain on only where it
//! leaves in the direction the last one arrived, so any kink ends the chain and the corner table
//! sets the corner. Bent inward the two runs cross and are trimmed against each other; bent outward
//! the ball rolls round the concave upright. A kernel that takes a kink below its own tolerance for
//! tangent and runs on through it differs from that by about the swing's own volume, θ·S·x̄, which
//! is far below the volume bound at the kinks drawn there.

use super::*;
use crate::portable::Portable;
use crate::swept::integrate;

/// The section `S = r²(1 − π/4)` of a round at a right-angled edge and its centroid's depth
/// `x̄ = r(10 − 3π)/(12 − 3π)` from either face.
fn section(r: f64) -> (f64, f64) {
    (
        r * r * (1.0 - FRAC_PI_4),
        r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI),
    )
}

/// At a sharp corner where a rim turns by `turn` between two named convex edges of planes: what
/// the corner takes back from the two runs' sum, each run measured to the corner, and what it adds
/// to the area. Crossing (the upright convex), each run is cut by the plane halving the corner,
/// at `y·tan(turn/2)` short of the corner at depth `y`: `−2 tan(turn/2)·S·x̄` and
/// `(3 − π)r²·tan(turn/2)` (a strip of the top shared, each quarter cylinder cut short). Swinging
/// (the upright concave), the section turns about the upright by `turn`, Pappus's
/// `turn·S·x̄`, the horn torus's `turn·r²(π/2 − 1)` less the top's sector `turn·r²/2`.
pub(super) fn corner(r: f64, turn: f64, crossing: bool) -> (f64, f64) {
    let (s, xb) = section(r);
    if crossing {
        let t = (turn / 2.0).ptan();
        (-2.0 * t * s * xb, (3.0 - PI) * r * r * t)
    } else {
        (turn * s * xb, turn * r * r * (PI - 3.0) / 2.0)
    }
}

/// The removal a round of radius `r` makes along the convex top edge from `a` to `b` of a prism
/// `h` tall, the solid to the edge's left: the strip `r` wide and `r` deep less the rod of centres.
fn strip(a: [f64; 2], b: [f64; 2], h: f64, r: f64) -> Shape {
    let len = (b[0] - a[0]).phypot(b[1] - a[1]);
    let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let n = [-u[1], u[0]];
    let box_ = Primitive::Box {
        frame: Frame {
            origin: [a[0], a[1], h - r],
            x: [u[0], u[1], 0.0],
            y: [n[0], n[1], 0.0],
            z: [0.0, 0.0, 1.0],
        },
        size: [len, r, r],
    };
    let c = [n[0] * r, n[1] * r];
    let line = rod(
        [a[0] + c[0] - u[0], a[1] + c[1] - u[1], h - r],
        [b[0] + c[0] + u[0], b[1] + c[1] + u[1], h - r],
        r,
    );
    Shape::bool(Op::Difference, box_, line)
}

/// The upright wedge about `o` between the directions at angles `a0` and `a1`, `a0` to `a1`
/// counter-clockwise and less than a half turn: two half-spaces through the axis.
fn wedge(o: [f64; 2], a0: f64, a1: f64) -> Shape {
    let (s0, c0) = a0.psin_cos();
    let (s1, c1) = a1.psin_cos();
    let up = [0.0, 0.0, 1.0];
    Shape::bool(
        Op::Intersection,
        halfspace([o[0], o[1], 0.0], [-s0, c0, 0.0], up),
        halfspace([o[0], o[1], 0.0], [s1, -c1, 0.0], up),
    )
}

/// The removal at a swing round the concave upright at `o`, between the solid's directions at
/// angles `a0` and `a1` about it: the can of radius and height `r` in that wedge less the horn
/// torus about the upright.
fn swing(o: [f64; 2], a0: f64, a1: f64, h: f64, r: f64) -> Shape {
    let can = Primitive::Cylinder {
        frame: Frame::at([o[0], o[1], h - r]),
        radius: r,
        height: r,
    };
    let horn = Primitive::Revolve {
        frame: Frame::at([o[0], o[1], h - r]),
        profile: Profile {
            loops: vec![circle([r, 0.0], r, true)],
        },
        angle: TAU,
    };
    Shape::bool(
        Op::Difference,
        Shape::bool(Op::Intersection, can, wedge(o, a0, a1)),
        horn,
    )
}

/// The removal along a convex arc rim about `c` of radius `big`, from angle `a0` to `a1`, the
/// solid inside: the ring `r` wide and deep in the wedge, less the torus of centres.
fn ring(c: [f64; 2], big: f64, a0: f64, a1: f64, h: f64, r: f64) -> Shape {
    let disc = |radius: f64| Primitive::Cylinder {
        frame: Frame::at([c[0], c[1], h - r]),
        radius,
        height: r,
    };
    let band = Shape::bool(Op::Difference, disc(big), disc(big - r));
    let tube = Primitive::Torus {
        frame: Frame::at([c[0], c[1], h - r]),
        major: big - r,
        minor: r,
    };
    Shape::bool(
        Op::Difference,
        Shape::bool(Op::Intersection, band, wedge(c, a0, a1)),
        tube,
    )
}

/// A plate `h` tall: out from the origin at `start` to the arc `big` about it, round to `turn`,
/// on along the arc `small` leaving there at a kink of `kink`, inward or outward, through
/// `sweep`, and straight back to that arc's centre and to the origin.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bent {
    pub big: f64,
    pub small: f64,
    pub start: f64,
    pub turn: f64,
    pub sweep: f64,
    pub kink: f64,
    pub inward: bool,
    pub h: f64,
    pub r: f64,
}

impl Bent {
    /// The kink's vertex, the small arc's centre, and the angle of the vertex about it.
    pub(super) fn joint(&self) -> ([f64; 2], [f64; 2], f64) {
        let (s, c) = self.turn.psin_cos();
        let v = [self.big * c, self.big * s];
        // The small arc's tangent there, the big one's turned by the kink, and its centre to the
        // left of it, toward the plate.
        let k = if self.inward { self.kink } else { -self.kink };
        let a = self.turn + k;
        let (sa, ca) = a.psin_cos();
        let c2 = [v[0] - self.small * ca, v[1] - self.small * sa];
        (v, c2, a)
    }

    pub(super) fn outline(&self) -> Vec<Seg> {
        let (v, c2, a2) = self.joint();
        let (ss, cs) = self.start.psin_cos();
        let s0 = [self.big * cs, self.big * ss];
        let (se, ce) = (a2 + self.sweep).psin_cos();
        let q = [c2[0] + self.small * ce, c2[1] + self.small * se];
        let _ = v;
        vec![
            Seg::Line {
                a: [0.0, 0.0],
                b: s0,
            },
            Seg::Arc {
                center: [0.0, 0.0],
                radius: self.big,
                start: self.start,
                sweep: self.turn - self.start,
            },
            Seg::Arc {
                center: c2,
                radius: self.small,
                start: a2,
                sweep: self.sweep,
            },
            Seg::Line { a: q, b: c2 },
            Seg::Line {
                a: c2,
                b: [0.0, 0.0],
            },
        ]
    }

    fn plate(&self) -> Primitive {
        Primitive::Extrude {
            frame: Frame::at([0.0; 3]),
            profile: Profile {
                loops: vec![self.outline()],
            },
            height: self.h,
        }
    }

    /// The plate's volume and area before the round.
    fn bare(&self) -> (f64, f64) {
        let p = Profile {
            loops: vec![self.outline()],
        };
        (p.area() * self.h, 2.0 * p.area() + p.perimeter() * self.h)
    }

    /// One arc's run, by Pappus: removed `S·(R − x̄)·φ`; the top loses `φ·r(R − r/2)`, the wall
    /// `φ·R·r`, and the round has `φ·r((R − r)π/2 + r)`. A face that cuts the run at an end loses
    /// the section `S` besides, which the caller takes.
    fn run(&self, radius: f64, phi: f64) -> (f64, f64) {
        let r = self.r;
        let (s, xb) = section(r);
        (
            s * (radius - xb) * phi,
            -phi * r * (radius - r / 2.0) - phi * radius * r
                + phi * r * ((radius - r) * FRAC_PI_2 + r),
        )
    }

    /// Both rims named: the result's volume and area. Between the arcs the crossing is the
    /// overlap of the two runs' zones in the wedge of angle θ between their meridians at the
    /// kink; with walls that curve the overlap differs from the plane corner's by under 1e-9 of
    /// that term, below 1e-13 mm³ at every kink drawn (the test integrates it), so the plane's
    /// closed form stands for it.
    pub(super) fn both(&self) -> (f64, f64) {
        let (v0, a0) = self.bare();
        let (v1, a1) = self.run(self.big, self.turn - self.start);
        let (v2, a2) = self.run(self.small, self.sweep);
        let (vc, ac) = corner(self.r, self.kink, self.inward);
        // Each rim's far end meets an unnamed edge alone, runs on and is cut flush by the radial
        // wall there, which loses the section.
        let (s, _) = section(self.r);
        (v0 - v1 - v2 - vc, a0 + a1 + a2 + ac - 2.0 * s)
    }

    /// The big arc's rim alone named: it runs on past the kink, a torus about the origin, and is
    /// cut by the small arc's cylinder continued. At radius ρ = R − u, depth u, the run reaches
    /// round to `φ(ρ)`, where the circle of ρ about the origin leaves the small arc's disc, so it
    /// takes `∫ w(u)·(φ(ρ) − turn)·ρ du` more, `w(u) = r − √(2ru − u²)` the section's height. The
    /// top loses `∫ (φ − turn)ρ du`; the round gains `∫ (φ − turn)ρ r dβ` over its arc; the small
    /// wall loses `∫ w(y(α))·R₂ dα` along it where its depth `y` into the big circle is under `r`.
    /// Each by adaptive Gauss–Legendre quadrature, in `u = t²` where `w` turns fast at the wall.
    pub(super) fn big_alone(&self) -> (f64, f64) {
        let r = self.r;
        let (v0, a0) = self.bare();
        let (v1, a1) = self.run(self.big, self.turn - self.start);
        let (v, c2, a2) = self.joint();
        let d = c2[0].phypot(c2[1]);
        let al = c2[1].patan2(c2[0]);
        let leaves = |rho: f64| {
            let a = (rho * rho + d * d - self.small * self.small) / (2.0 * d * rho);
            al + a.clamp(-1.0, 1.0).pacos() - self.turn
        };
        let w = |u: f64| r - (2.0 * r * u - u * u).max(0.0).sqrt();
        let root = r.sqrt();
        let more = integrate(
            |t| {
                let u = t * t;
                w(u) * leaves(self.big - u) * (self.big - u) * 2.0 * t
            },
            0.0,
            root,
        );
        let top = integrate(
            |t| {
                let u = t * t;
                leaves(self.big - u) * (self.big - u) * 2.0 * t
            },
            0.0,
            root,
        );
        let round = integrate(
            |b| {
                let rho = self.big - r + r * b.pcos();
                leaves(rho) * rho * r
            },
            0.0,
            FRAC_PI_2,
        );
        // Along the small wall from the kink, its depth into the big circle.
        let depth = |a: f64| {
            let (s, c) = a.psin_cos();
            self.big - (c2[0] + self.small * c).phypot(c2[1] + self.small * s)
        };
        let _ = v;
        // Where it enters the big disc (at the kink inward, past it outward) and reaches `r`.
        let enters = if self.inward {
            a2
        } else {
            let (mut lo, mut hi) = (a2 + 1e-3 * self.kink, a2 + 0.5);
            // Out past the big circle at first; bisect for where it comes back.
            let mut probe = a2 + 1e-3 * self.kink;
            while depth(probe) < 0.0 {
                lo = probe;
                probe += (probe - a2) * 2.0;
            }
            hi = hi.min(probe);
            for _ in 0..200 {
                let m = 0.5 * (lo + hi);
                if depth(m) < 0.0 { lo = m } else { hi = m }
            }
            0.5 * (lo + hi)
        };
        let (mut lo, mut hi) = (enters, enters + 1.0);
        for _ in 0..200 {
            let m = 0.5 * (lo + hi);
            if depth(m) < r { lo = m } else { hi = m }
        }
        let reach = 0.5 * (lo + hi);
        // The depth grows from nothing at the entry, so `w` turns fast there: `α = entry + t²`.
        let span = (reach - enters).sqrt();
        let wall = integrate(
            |t| w(depth(enters + t * t).max(0.0)) * self.small * 2.0 * t,
            0.0,
            span,
        );
        // The rim's start is cut flush by the radial wall there, which loses the section.
        let (s, _) = section(r);
        (v0 - v1 - more, a0 + a1 - top + round - wall - s)
    }

    /// What the round removes, as primitives.
    fn removal(&self, both: bool) -> Shape {
        let (h, r) = (self.h, self.r);
        let (v, c2, a2) = self.joint();
        let big = ring([0.0, 0.0], self.big, self.start, self.turn, h, r);
        if !both {
            let on = Shape::bool(
                Op::Intersection,
                ring([0.0, 0.0], self.big, self.turn, self.turn + 0.5, h, r),
                Primitive::Cylinder {
                    frame: Frame::at([c2[0], c2[1], h - r - 1.0]),
                    radius: self.small,
                    height: r + 2.0,
                },
            );
            return Shape::bool(Op::Union, big, on);
        }
        let small = ring(c2, self.small, a2, a2 + self.sweep, h, r);
        let mut out = Shape::bool(Op::Union, big, small);
        if !self.inward {
            // Toward the origin from the kink, and toward the small arc's centre.
            out = Shape::bool(Op::Union, out, swing(v, a2 + PI, self.turn + PI, h, r));
        }
        out
    }
}

/// `fillets/slight-chain-kinks` on arcs: a plate whose rim runs along an arc R₁ about the origin
/// into an arc R₂ at a kink of 1e-8, 1e-7, 1e-6, 1e-5 or 5e-4 rad, inward or outward, both rim
/// edges named in one call. Each arc's run is Pappus's; the corner is the crossing or the swing at
/// a turn of the kink. At 5e-4, also the big arc's rim alone, run on past the kink and cut by the
/// small arc's cylinder continued; not drawn at smaller kinks, where a kernel's own tangency
/// tolerance and the contract's exact chain rule part by a whole round, and the suite cannot tell
/// the kink from tangent at its tightest normal bound.
pub(super) fn kinked_arcs(rng: &mut Rng) -> Drawn {
    let kinks = [1e-8, 1e-7, 1e-6, 1e-5, 5e-4];
    let kink = kinks[(rng.next_u64() % 5) as usize];
    let bent = Bent {
        big: rng.range(25.0, 35.0),
        small: rng.range(5.0, 8.0),
        start: -rng.range(15.0, 25.0).to_radians(),
        turn: rng.range(15.0, 25.0).to_radians(),
        sweep: rng.range(40.0, 60.0).to_radians(),
        kink,
        inward: rng.next_u64().is_multiple_of(2),
        h: 10.0,
        r: rng.range(0.8, 1.5),
    };
    let both = kink < 1e-4 || !rng.next_u64().is_multiple_of(3);
    let (volume, area) = if both { bent.both() } else { bent.big_alone() };
    let (_, c2, a2) = bent.joint();
    let mid = (bent.start + bent.turn) / 2.0;
    let (sm, cm) = mid.psin_cos();
    let mut points = vec![[bent.big * cm, bent.big * sm, bent.h]];
    if both {
        let (s, c) = (a2 + bent.sweep / 2.0).psin_cos();
        points.push([c2[0] + bent.small * c, c2[1] + bent.small * s, bent.h]);
    }
    let base = bent.plate();
    let want = Shape::bool(Op::Difference, base.clone(), bent.removal(both));
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(super::rolling::blend(
            Act::Fillet,
            points,
            bent.r,
            vec![],
        ))]),
        variant: Some("fillets/slight-chain-kinks"),
        ..Default::default()
    };
    (base.into(), want, exact)
}

/// `fillets/slight-chain-kinks` on planes: a box `w × d × h` whose far side is bent at its middle
/// by `τ` from 1° to 5°, out (a convex apex, the far corners turning 90° − τ/2) or in (a concave
/// apex where the ball swings τ, the far corners turning 90° + τ/2), its top loop rounded `r` with
/// every edge named. Removed `= S·L − Σ 2 tan(turn/2)·S·x̄` over the crossed corners `+ τ·S·x̄`
/// at a swing.
pub(super) fn slight_corners(rng: &mut Rng) -> Drawn {
    let (w, d, h) = (rng.range(14.0, 18.0), rng.range(8.0, 12.0), 6.0);
    let r = rng.range(0.8, 1.5);
    let tau = rng.range(1.0, 5.0).to_radians();
    let out = rng.next_u64().is_multiple_of(2);
    let e = w / 2.0 * (tau / 2.0).ptan();
    let apex = [w / 2.0, if out { d + e } else { d - e }];
    let pts = [[0.0, 0.0], [w, 0.0], [w, d], apex, [0.0, d]];
    let lp = super::plane::sharp(&pts);
    let profile = Profile {
        loops: vec![lp.clone()],
    };
    let (len, plan) = (profile.perimeter(), profile.area());
    let (s, _) = section(r);
    let side = if out {
        FRAC_PI_2 - tau / 2.0
    } else {
        FRAC_PI_2 + tau / 2.0
    };
    let mut crossed = vec![FRAC_PI_2, FRAC_PI_2, side, side];
    if out {
        crossed.push(tau);
    }
    let mut volume = plan * h - s * len;
    let mut area = 2.0 * plan + len * h - (2.0 - FRAC_PI_2) * r * len;
    for t in crossed {
        let (dv, da) = corner(r, t, true);
        volume -= dv;
        area += da;
    }
    let mut pieces: Vec<Shape> = (0..5)
        .map(|i| strip(pts[i], pts[(i + 1) % 5], h, r))
        .collect();
    if !out {
        let (dv, da) = corner(r, tau, false);
        volume -= dv;
        area += da;
        // Into the box from the apex, square to each half of the bent side.
        let a_in = (tau / 2.0) - FRAC_PI_2;
        pieces.push(swing(apex, -FRAC_PI_2 - tau / 2.0, a_in, h, r));
    }
    let base = Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile,
        height: h,
    };
    let removal = pieces
        .into_iter()
        .reduce(|a, b| Shape::bool(Op::Union, a, b))
        .expect("five runs");
    let want = Shape::bool(Op::Difference, base.clone(), removal);
    let points = (0..5)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % 5]);
            [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, h]
        })
        .collect();
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(super::rolling::blend(
            Act::Fillet,
            points,
            r,
            vec![],
        ))]),
        variant: Some("fillets/slight-chain-kinks"),
        ..Default::default()
    };
    (base.into(), want, exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle;

    /// ∫ f over [a, b] in `x = m − h·cos t`, which takes out a square root at either end.
    fn ends(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
        let (m, h) = ((a + b) / 2.0, (b - a) / 2.0);
        integrate(|t| f(m - h * t.cos()) * h * t.sin(), 0.0, PI)
    }

    fn worked(kink: f64, inward: bool) -> Bent {
        Bent {
            big: 30.0,
            small: 6.0,
            start: -PI / 9.0,
            turn: PI / 9.0,
            sweep: 5.0 * PI / 18.0,
            kink,
            inward,
            h: 10.0,
            r: 1.0,
        }
    }

    /// The spec's worked figures, from an independent script (scipy quadrature over the wedge
    /// and along the small wall): R₁ 30 into R₆ at −20° … 20°, 50° on, r = 1.
    #[test]
    fn the_spec_s_worked_figures() {
        let cases = [
            (1e-8, true, 3293.1293107143, 1509.7569070804),
            (1e-8, false, 3293.1293287134, 1509.7569106818),
            (5e-4, true, 3292.6793437002, 1509.6668828617),
            (5e-4, false, 3293.5792957275, 1509.8469536505),
        ];
        for (k, inward, v, a) in cases {
            let (gv, ga) = worked(k, inward).both();
            assert!((gv - v).abs() < 1e-8, "{k} {inward}: {gv} {v}");
            assert!((ga - a).abs() < 1e-8, "{k} {inward}: {ga} {a}");
        }
        for (inward, v, a) in [
            (true, 3293.4138950915094, 1511.2928431044),
            (false, 3294.312297524153, 1511.4771063700),
        ] {
            let (gv, ga) = worked(5e-4, inward).big_alone();
            assert!((gv - v).abs() < 1e-7, "{inward}: {gv} {v}");
            assert!((ga - a).abs() < 1e-7, "{inward}: {ga} {a}");
        }
    }

    /// The worked plate's area face by face, at a kink of 1e-8 where the corner's own terms are
    /// under 1e-8: the plan and the top's flat by their outlines, the rounds and the arc walls by
    /// their lengths, and each radial end wall from the drawn shape, the part of the band `r` by
    /// `r` under the top's outer edge that the result holds counted on a grid just inside it.
    #[test]
    fn the_worked_plate_s_area_face_by_face() {
        let b = worked(1e-8, true);
        let (h, r) = (b.h, b.r);
        let (_, c2, a2) = b.joint();
        let base = b.plate();
        let want = Shape::bool(Op::Difference, base, b.removal(true));
        let flat = |inset: f64| {
            Profile {
                loops: vec![vec![
                    Seg::Line {
                        a: [0.0, 0.0],
                        b: [
                            (b.big - inset) * b.start.pcos(),
                            (b.big - inset) * b.start.psin(),
                        ],
                    },
                    Seg::Arc {
                        center: [0.0, 0.0],
                        radius: b.big - inset,
                        start: b.start,
                        sweep: b.turn - b.start,
                    },
                    Seg::Line {
                        a: [
                            (b.big - inset) * b.turn.pcos(),
                            (b.big - inset) * b.turn.psin(),
                        ],
                        b: [
                            c2[0] + (b.small - inset) * a2.pcos(),
                            c2[1] + (b.small - inset) * a2.psin(),
                        ],
                    },
                    Seg::Arc {
                        center: c2,
                        radius: b.small - inset,
                        start: a2,
                        sweep: b.sweep,
                    },
                    Seg::Line {
                        a: [
                            c2[0] + (b.small - inset) * (a2 + b.sweep).pcos(),
                            c2[1] + (b.small - inset) * (a2 + b.sweep).psin(),
                        ],
                        b: c2,
                    },
                    Seg::Line {
                        a: c2,
                        b: [0.0, 0.0],
                    },
                ]],
            }
            .area()
        };
        let rounds: f64 = [(b.big, b.turn - b.start), (b.small, b.sweep)]
            .iter()
            .map(|&(big, phi)| phi * r * ((big - r) * FRAC_PI_2 + r))
            .sum();
        let arcs = (h - r) * (b.big * (b.turn - b.start) + b.small * b.sweep);
        // An end wall: its full rectangle less the band's corner square, plus what the result
        // holds of that square, sampled at midpoints just inside the wall.
        let n = 400;
        let end = |o: [f64; 2], along: [f64; 2], into: [f64; 2], len: f64| {
            let mut kept = 0;
            for i in 0..n {
                for j in 0..n {
                    let (u, z) = (
                        (i as f64 + 0.5) / n as f64 * r,
                        (j as f64 + 0.5) / n as f64 * r,
                    );
                    let t = len - r + u;
                    let p = [
                        o[0] + t * along[0] + 1e-9 * into[0],
                        o[1] + t * along[1] + 1e-9 * into[1],
                        h - r + z,
                    ];
                    kept += crate::oracle::contains(&want, p) as usize;
                }
            }
            len * h - r * r + kept as f64 / (n * n) as f64 * r * r
        };
        let (ss, cs) = b.start.psin_cos();
        let (se, ce) = (a2 + b.sweep).psin_cos();
        let walls = end([0.0, 0.0], [cs, ss], [-ss, cs], b.big)
            + end(c2, [ce, se], [se, -ce], b.small)
            + c2[0].hypot(c2[1]) * h;
        let faces = flat(0.0) + flat(r) + rounds + arcs + walls;
        let (_, area) = b.both();
        // The grid counts the quarter disc to about 1e-4 of r² at each end; the sections the end
        // walls lose are 0.43 together.
        assert!((faces - area).abs() < 1e-3, "{faces} {area}");
    }

    /// The crossing between two arcs taken directly: in polar coordinates about the kink, over
    /// the wedge between the two meridians, a point is in both runs' zones where its depth into
    /// each circle is under `r` and its height under the top within both sections, so the
    /// overlap is `∫∫ w(max(y₁, y₂)) dA`. It matches the plane corner's `2 tan(θ/2)·S·x̄` to
    /// 1e-13 mm³ at the kinks drawn. Between planes the same integral, with `y = ρ cos φ` and
    /// `ρ cos(τ − φ)`, gives the closed form at 1°, 5° and a right angle, where it is the corner
    /// term `r³(5/3 − π/2)`.
    #[test]
    fn the_crossing_between_arcs_is_the_plane_corner_s() {
        for (kink, big, small) in [(1e-5, 30.0, 6.0), (5e-4, 30.0, 6.0), (5e-4, 25.0, 5.0)] {
            let b = Bent {
                big,
                small,
                kink,
                ..worked(kink, true)
            };
            let r = b.r;
            let (v, c2, _) = b.joint();
            let w = |y: f64| r - (2.0 * r * y - y * y).max(0.0).sqrt();
            let (s, c) = b.turn.sin_cos();
            // The big arc's inward normal at the kink, turned by φ toward the small one's.
            let inner = |phi: f64| {
                let n = [
                    -(c * phi.cos() - s * phi.sin()),
                    -(s * phi.cos() + c * phi.sin()),
                ];
                let depths = |rho: f64| {
                    let p = [v[0] + rho * n[0], v[1] + rho * n[1]];
                    (
                        b.big - p[0].hypot(p[1]),
                        b.small - (p[0] - c2[0]).hypot(p[1] - c2[1]),
                    )
                };
                let at = |rho: f64| {
                    let (y1, y2) = depths(rho);
                    y1.max(y2)
                };
                let (mut lo, mut hi) = (0.0, 2.0 * r);
                for _ in 0..100 {
                    let m = 0.5 * (lo + hi);
                    if at(m) < r { lo = m } else { hi = m }
                }
                let end = 0.5 * (lo + hi);
                // Where the deeper circle changes along the ray, if it does.
                let swap = |rho: f64| {
                    let (y1, y2) = depths(rho);
                    y1 - y2 > 0.0
                };
                let mut knots = vec![0.0];
                for k in 2..=256 {
                    let (x0, x1) = (end * (k - 1) as f64 / 256.0, end * k as f64 / 256.0);
                    if swap(x0) != swap(x1) {
                        let (mut lo, mut hi) = (x0, x1);
                        for _ in 0..100 {
                            let m = 0.5 * (lo + hi);
                            if swap(m) == swap(lo) { lo = m } else { hi = m }
                        }
                        knots.push(0.5 * (lo + hi));
                    }
                }
                knots.push(end);
                // ρ = t² takes out the square root of w at the walls.
                knots
                    .windows(2)
                    .map(|k| {
                        integrate(
                            |t| w(at(t * t).max(0.0)) * t * t * 2.0 * t,
                            k[0].sqrt(),
                            k[1].sqrt(),
                        )
                    })
                    .sum::<f64>()
            };
            let overlap = integrate(inner, 0.0, kink / 2.0) + integrate(inner, kink / 2.0, kink);
            let (dv, _) = corner(r, kink, true);
            assert!(
                (overlap + dv).abs() < 1e-13 + 1e-9 * dv.abs(),
                "{kink}: {overlap} {}",
                -dv
            );
        }
        let r = 1.3;
        let w = |y: f64| r - (2.0 * r * y - y * y).max(0.0).sqrt();
        for tau in [1f64.to_radians(), 5f64.to_radians(), FRAC_PI_2] {
            let half = |phi: f64| {
                // On this half of the wedge the depth from the far plane is the larger.
                let m = phi.cos();
                integrate(
                    |t| w((t * t * m).min(r)) * t * t * 2.0 * t,
                    0.0,
                    (r / m).sqrt(),
                )
            };
            let overlap = 2.0 * integrate(half, 0.0, tau / 2.0);
            let (dv, _) = corner(r, tau, true);
            assert!((overlap + dv).abs() < 1e-12, "{tau}: {overlap} {}", -dv);
        }
        let c = r.powi(3) * (5.0 / 3.0 - FRAC_PI_2);
        assert!((corner(r, FRAC_PI_2, true).0 + c).abs() < 1e-14);
    }

    /// The inset of a polygon by `w`, as the region within it at least `w` from its sides: its
    /// area and its boundary's length, sides moved in and met at convex corners, an arc of
    /// radius `w` about each reflex corner.
    fn inset(pts: &[[f64; 2]], w: f64) -> (f64, f64) {
        let n = pts.len();
        let dir = |i: usize| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
        };
        let mut loop_: Vec<Seg> = Vec::new();
        // Each side moved in, trimmed to where it meets its neighbours' at convex corners.
        let moved = |i: usize| {
            let u = dir(i);
            let nn = [-u[1], u[0]];
            let a = pts[i];
            ([a[0] + w * nn[0], a[1] + w * nn[1]], u)
        };
        let meet = |i: usize, j: usize| {
            // Lines i and j moved in; their crossing.
            let ((p, u), (q, v)) = (moved(i), moved(j));
            let den = u[0] * v[1] - u[1] * v[0];
            let t = ((q[0] - p[0]) * v[1] - (q[1] - p[1]) * v[0]) / den;
            [p[0] + t * u[0], p[1] + t * u[1]]
        };
        for i in 0..n {
            let prev = (i + n - 1) % n;
            let next = (i + 1) % n;
            let (u0, u1, u2) = (dir(prev), dir(i), dir(next));
            let convex_in = u0[0] * u1[1] - u0[1] * u1[0] > 0.0;
            let convex_out = u1[0] * u2[1] - u1[1] * u2[0] > 0.0;
            let start = if convex_in {
                meet(prev, i)
            } else {
                let nn = [-u1[1], u1[0]];
                [pts[i][0] + w * nn[0], pts[i][1] + w * nn[1]]
            };
            let end = if convex_out {
                meet(i, next)
            } else {
                let b = pts[next];
                let nn = [-u1[1], u1[0]];
                [b[0] + w * nn[0], b[1] + w * nn[1]]
            };
            loop_.push(Seg::Line { a: start, b: end });
            if !convex_out {
                // Round the reflex corner, clockwise about it.
                let a0 = u1[0].atan2(-u1[1]);
                let a1 = u2[0].atan2(-u2[1]);
                let mut sweep = a1 - a0;
                if sweep > 0.0 {
                    sweep -= TAU;
                }
                loop_.push(Seg::Arc {
                    center: pts[next],
                    radius: w,
                    start: a0,
                    sweep,
                });
            }
        }
        let p = Profile { loops: vec![loop_] };
        (p.area(), p.perimeter())
    }

    /// The slight-corner box's figures slice by slice: at depth `h` under the top the round has
    /// taken the plan within `w(h)` of the outline, the polygon less its inset by `w`; the round's
    /// area is the inset's perimeter `ℓ(y)` along the section's arc (the coarea formula), the top
    /// loses the band to depth `r`, the walls an `r` high strip. No corner term appears. And the
    /// shape holds what the slices say.
    #[test]
    fn slight_corners_meet_their_slices() {
        let mut rng = Rng::new(13);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..30 {
            let (base, want, e) = slight_corners(&mut rng);
            let Shape::Prim(Primitive::Extrude {
                profile, height: h, ..
            }) = &base
            else {
                unreachable!()
            };
            let Some([Step::Act(f)]) = e.chain.as_deref() else {
                unreachable!()
            };
            let r = f.size;
            let pts: Vec<[f64; 2]> = profile.loops[0]
                .iter()
                .map(|s| match s {
                    Seg::Line { a, .. } => *a,
                    _ => unreachable!(),
                })
                .collect();
            let (area0, len) = (profile.area(), profile.perimeter());
            let w = |hh: f64| r - (r * r - (r - hh) * (r - hh)).max(0.0).sqrt();
            let taken = ends(|hh| area0 - inset(&pts, w(hh)).0, 0.0, r);
            let round = integrate(|b| inset(&pts, r - r * b.cos()).1 * r, 0.0, FRAC_PI_2);
            let v = area0 * h - taken;
            let a = 2.0 * area0 + len * h - (area0 - inset(&pts, r).0) - len * r + round;
            let (gv, ga) = (e.result_volume.unwrap(), e.result_area.unwrap());
            assert!((gv - v).abs() < 1e-10 * v, "{gv} {v}");
            assert!((ga - a).abs() < 1e-10 * a, "{ga} {a}");
            seen.insert(pts[3][1] > pts[2][1]);
            // A point within r of the top is held where its depth into the plan, from the
            // nearest side within the side's own span or from the nearest corner, is past w.
            let mut sampler = Rng::new(8);
            for _ in 0..300 {
                let q = [
                    sampler.range(0.0, pts[1][0]),
                    sampler.range(0.0, pts[2][1].max(pts[3][1])),
                    sampler.range(h - r, *h),
                ];
                let p2 = [q[0], q[1]];
                if !profile.contains(p2) {
                    continue;
                }
                let depth = (0..pts.len())
                    .map(|i| {
                        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
                        let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
                        let t = ((p2[0] - a[0]) * u[0] + (p2[1] - a[1]) * u[1]).clamp(0.0, l);
                        (p2[0] - a[0] - t * u[0]).hypot(p2[1] - a[1] - t * u[1])
                    })
                    .fold(f64::INFINITY, f64::min);
                let reach = w(h - q[2]);
                if (depth - reach).abs() > 1e-6 {
                    assert_eq!(oracle::contains(&want, q), depth > reach, "{q:?}");
                }
            }
        }
        assert_eq!(seen.len(), 2);
    }

    /// The bent plate's shape holds what its runs define about the kink: a point under the top
    /// is taken where its depth into either arc's circle, on that arc's side of its meridian at
    /// the kink, is within the section's reach at its height, or, outward, where its distance
    /// from the kink's upright is.
    #[test]
    fn a_bent_plate_s_shape_is_its_runs() {
        for inward in [true, false] {
            let b = worked(5e-4, inward);
            let want = Shape::bool(Op::Difference, b.plate(), b.removal(true));
            let (v, c2, a2) = b.joint();
            let w = |hh: f64| b.r - (b.r * b.r - (b.r - hh) * (b.r - hh)).max(0.0).sqrt();
            let mut sampler = Rng::new(6);
            let mut checked = 0;
            for _ in 0..600 {
                let q = [
                    v[0] + sampler.range(-3.0, 1.0),
                    v[1] + sampler.range(-2.0, 2.0),
                    sampler.range(b.h - b.r, b.h),
                ];
                let p = [q[0], q[1]];
                let plan = Profile {
                    loops: vec![b.outline()],
                };
                if !plan.contains(p) {
                    continue;
                }
                let reach = w(b.h - q[2]);
                let a1 = p[1].atan2(p[0]);
                let y1 = b.big - p[0].hypot(p[1]);
                let al = (p[1] - c2[1]).atan2(p[0] - c2[0]);
                let y2 = b.small - (p[0] - c2[0]).hypot(p[1] - c2[1]);
                let mut taken = (a1 <= b.turn && y1 <= reach) || (al >= a2 && y2 <= reach);
                let mut margin = (y1 - reach).abs().min((y2 - reach).abs());
                if !inward && a1 > b.turn && al < a2 {
                    let d = (p[0] - v[0]).hypot(p[1] - v[1]);
                    taken = d <= reach;
                    margin = margin.min((d - reach).abs());
                }
                margin = margin
                    .min((a1 - b.turn).abs() * 20.0)
                    .min((al - a2).abs() * 5.0);
                if margin > 1e-6 {
                    assert_eq!(oracle::contains(&want, q), !taken, "{q:?} {inward}");
                    checked += 1;
                }
            }
            assert!(checked > 100, "{checked}");
        }
    }
}
