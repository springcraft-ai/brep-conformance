//! Rims that all but run on: a plate whose plan runs from one arc into a tighter one at a slight
//! kink, and a box whose top loop turns slight corners, each rim rounded with every edge named.
//! The contract's chain holds the next edge where it leaves within `chain_angle` of the direction
//! the last one arrived, of the same convexity; where two edges of the chain meet at a kink, the
//! corner is the table's with both named. Bent inward the two runs cross and are trimmed against
//! each other; bent outward, across the concave upright of the other convexity, each runs on past
//! the kink and the two are trimmed against each other, mitered. The swept figures, the ball
//! rolling round the upright, are kept beside the mitered ones and checked by the tests. At a real
//! corner the chain stops at the kink, and a rim named alone is cut there by the next wall's surface continued:
//! bent inward it runs on past the kink into that wall, bent outward that wall's cylinder
//! continued back cuts its end short of the kink. A kernel is not told the angle, so the cases
//! judge only kinks well short of any angle a kernel would take for a corner (1° and less) and a
//! real corner (15°), never where the line between them sits.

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
/// `(3 − π)r²·tan(turn/2)` (a strip of the top shared, each quarter cylinder cut short).
pub(super) fn crossing_corner(r: f64, turn: f64) -> (f64, f64) {
    let (s, xb) = section(r);
    let t = (turn / 2.0).ptan();
    (-2.0 * t * s * xb, (3.0 - PI) * r * r * t)
}

/// The same where the runs part, the upright concave, of the other convexity. Mitered, each run
/// goes on past the corner to the plane halving it, `y·tan(turn/2)` at depth `y`:
/// `2 tan(turn/2)·S·x̄` and `(π − 3)r²·tan(turn/2)` (the top's kite of `r²·tan(turn/2)` lost,
/// each quarter cylinder run on), the crossing's turned round. Swept, the section turns about the
/// upright by `turn`, Pappus's `turn·S·x̄`, the horn torus's `turn·r²(π/2 − 1)` less the top's
/// sector `turn·r²/2`.
pub(super) fn parting_corner(r: f64, turn: f64, corner: CornerOther) -> (f64, f64) {
    let (s, xb) = section(r);
    match corner {
        CornerOther::Miter => {
            let (v, a) = crossing_corner(r, turn);
            (-v, -a)
        }
        CornerOther::Sweep => (turn * s * xb, turn * r * r * (PI - 3.0) / 2.0),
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
    /// The corner where the runs part, bent outward.
    pub corner: CornerOther,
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

    /// Both rims named: the result's volume and area. Bent inward, the two runs, each measured to
    /// its meridian at the kink, overlap in the wedge of angle θ between those meridians, and the
    /// crossing takes that overlap back ([`Bent::crossing`]). Bent outward, the runs part there:
    /// mitered, each goes on into the wedge and the two take what both take there
    /// ([`Bent::parting`]). At the slight kinks, under 1e-3 rad, each is the plane corner's closed
    /// form to below 1e-13 mm³ (the tests integrate them), which stands for it there. Swept, the
    /// ball swings round the concave upright, the section turned about it by θ, exact for arcs as
    /// for planes.
    pub(super) fn both(&self) -> (f64, f64) {
        let (v0, a0) = self.bare();
        let (v1, a1) = self.run(self.big, self.turn - self.start);
        let (v2, a2) = self.run(self.small, self.sweep);
        let slight = self.kink <= 1e-3;
        let (vc, ac) = match (self.inward, self.corner) {
            (true, _) if slight => crossing_corner(self.r, self.kink),
            (true, _) => self.crossing(),
            (false, CornerOther::Miter) if !slight => self.parting(),
            (false, c) => parting_corner(self.r, self.kink, c),
        };
        // Each rim's far end meets an unnamed edge alone, runs on and is cut flush by the radial
        // wall there, which loses the section.
        let (s, _) = section(self.r);
        (v0 - v1 - v2 - vc, a0 + a1 + a2 + ac - 2.0 * s)
    }

    /// The crossing between the arcs, bent inward, as [`crossing_corner`] gives it between planes:
    /// what it takes back from the runs' sum and what it adds to the area. In the wedge between the two
    /// meridians at the kink both runs remove material, to the depths `w(y₁)` and `w(y₂)`, `y` a
    /// point's depth into each circle and `w(y) = r − √(2ry − y²)`; together they remove the
    /// deeper, so the sum counts `w(max(y₁, y₂))` twice. The top there is lost to both where both
    /// reach it, and of the two rounds only the deeper removal's is left: the area gains the top
    /// where `max(y₁, y₂) < r` and `∫ g(min(y)) − g(y₁) − g(y₂)`, `g(y) = r/√(2ry − y²)` the round's
    /// area over its plan. In polar coordinates about the kink, along rays turned φ from the big
    /// arc's inward normal toward the small arc's, `ρ = t²` taking out the square roots at the
    /// kink; each ray split where the deeper circle changes.
    pub(super) fn crossing(&self) -> (f64, f64) {
        let [overlap, top, rounds, _] = self.wedge_integrals();
        (-overlap, top + rounds)
    }

    /// The miter between the arcs, bent outward, as [`parting_corner`] gives it between planes:
    /// in the wedge between the two meridians at the kink each run goes on past its meridian, and
    /// the solid loses what both take there, to the depth `w(max(y₁, y₂))`. So the runs' sum gains
    /// `∫ w(max(y₁, y₂))` over the wedge where `max(y₁, y₂) < r`, the top loses that region, and
    /// the shallower removal's round is left over it, `∫ g(max(y₁, y₂))`. By the same rays as
    /// [`Bent::crossing`].
    pub(super) fn parting(&self) -> (f64, f64) {
        let [taken, top, _, round] = self.wedge_integrals();
        (taken, round - top)
    }

    /// Over the wedge between the meridians at the kink, from the big arc's toward the small
    /// one's: `∫ w(max(y₁, y₂))`, the top where `max(y₁, y₂) < r`, `∫ g(min) − g(y₁) − g(y₂)` and
    /// `∫ g(max(y₁, y₂))` there, as [`Bent::crossing`] lays them out.
    fn wedge_integrals(&self) -> [f64; 4] {
        let r = self.r;
        let (v, c2, _) = self.joint();
        let w = |y: f64| r - (2.0 * r * y - y * y).max(0.0).sqrt();
        let g = |y: f64| r / (2.0 * r * y - y * y).max(1e-300).sqrt();
        let (s, c) = self.turn.psin_cos();
        let ray = |phi: f64| {
            let (sp, cp) = phi.psin_cos();
            let n = [-(c * cp - s * sp), -(s * cp + c * sp)];
            move |rho: f64| {
                let p = [v[0] + rho * n[0], v[1] + rho * n[1]];
                (
                    self.big - p[0].phypot(p[1]),
                    self.small - (p[0] - c2[0]).phypot(p[1] - c2[1]),
                )
            }
        };
        // For one ray: the overlap, the top both lose, and the rounds' change, each ∫ … ρ dρ.
        let along = |phi: f64| -> [f64; 4] {
            let depths = ray(phi);
            let deeper = |rho: f64| {
                let (a, b) = depths(rho);
                a.max(b)
            };
            let shallower = |rho: f64| {
                let (a, b) = depths(rho);
                a.min(b)
            };
            // Where the shallower depth reaches r: past it neither run takes the top, past where
            // the deeper does no round is left over the ray.
            let reach = |f: &dyn Fn(f64) -> f64| {
                let (mut lo, mut hi) = (0.0, 4.0 * r);
                for _ in 0..80 {
                    let m = 0.5 * (lo + hi);
                    if f(m) < r { lo = m } else { hi = m }
                }
                0.5 * (lo + hi)
            };
            let (near, far) = (reach(&deeper), reach(&shallower));
            let flip = |rho: f64| {
                let (a, b) = depths(rho);
                a > b
            };
            let mut knots = vec![0.0, near, far];
            for k in 1..=256 {
                let (x0, x1) = (far * (k - 1) as f64 / 256.0, far * k as f64 / 256.0);
                if flip(x0) != flip(x1) {
                    let (mut lo, mut hi) = (x0, x1);
                    for _ in 0..80 {
                        let m = 0.5 * (lo + hi);
                        if flip(m) == flip(lo) { lo = m } else { hi = m }
                    }
                    knots.push(0.5 * (lo + hi));
                }
            }
            knots.sort_by(f64::total_cmp);
            let piece = |f: &dyn Fn(f64) -> f64| -> f64 {
                knots
                    .windows(2)
                    .map(|k| integrate(|t| f(t * t) * t * t * 2.0 * t, k[0].sqrt(), k[1].sqrt()))
                    .sum()
            };
            let overlap = piece(&|rho| {
                if rho < near {
                    w(deeper(rho).max(0.0))
                } else {
                    0.0
                }
            });
            let top = piece(&|rho| if rho < near { 1.0 } else { 0.0 });
            let rounds = piece(&|rho| {
                let (a, b) = depths(rho);
                let one = |y: f64| if y > 0.0 && y < r { g(y) } else { 0.0 };
                one(a.min(b)) - one(a) - one(b)
            });
            // Within a rounding of the kink the depths may come out at or under nothing.
            let shallow = piece(&|rho| {
                let y = deeper(rho);
                if rho < near && y > 0.0 { g(y) } else { 0.0 }
            });
            [overlap, top, rounds, shallow]
        };
        // The three integrals meet the same angles: each ray is integrated once, kept for this
        // call only.
        let rays = std::cell::RefCell::new(std::collections::HashMap::new());
        let once = |phi: f64| {
            *rays
                .borrow_mut()
                .entry(phi.to_bits())
                .or_insert_with(|| along(phi))
        };
        // Toward the small arc's meridian: turned on inward, back outward.
        let end = if self.inward { self.kink } else { -self.kink };
        let half = end / 2.0;
        let sum = |k: usize| {
            let s =
                integrate(|phi| once(phi)[k], 0.0, half) + integrate(|phi| once(phi)[k], half, end);
            s * end.signum()
        };
        [sum(0), sum(1), sum(2), sum(3)]
    }

    /// The big arc's rim alone named, the chain stopped at the kink: the run is cut by the small
    /// arc's wall, its surface continued (the corner table's row for one named edge). Bent inward
    /// the upright is convex and the run goes on past the kink, cut there by the small wall
    /// ([`Bent::run_on`]); bent outward it is concave, and the small wall's cylinder continued back
    /// from the kink slices the run before it ([`Bent::capped`]).
    pub(super) fn big_alone(&self) -> (f64, f64) {
        if self.inward {
            self.run_on()
        } else {
            self.capped()
        }
    }

    /// The big arc's rim alone named, bent inward: it runs on past the kink, a torus about the
    /// origin, and is cut by the small arc's cylinder. At radius ρ = R − u, depth u, the run
    /// reaches round to `φ(ρ)`, where the circle of ρ about the origin leaves the small arc's
    /// disc, so it takes `∫ w(u)·(φ(ρ) − turn)·ρ du` more, `w(u) = r − √(2ru − u²)` the section's
    /// height. The top loses `∫ (φ − turn)ρ du`; the round gains `∫ (φ − turn)ρ r dβ` over its
    /// arc; the small wall loses `∫ w(y(α))·R₂ dα` along it where its depth `y` into the big
    /// circle is under `r`. Each by adaptive Gauss–Legendre quadrature, in `u = t²` where `w`
    /// turns fast at the wall.
    fn run_on(&self) -> (f64, f64) {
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

    /// The big arc's rim alone named, bent outward: the upright at the kink is concave, and the
    /// small arc's cylinder continued back from the kink runs inside the big circle, `y(α)` deep
    /// at `α` about the small arc's centre, so it cuts the run's end there, and the run leaves the
    /// part of its section past that cylinder, inside the small disc, as it was. Nothing is taken
    /// past the kink. At radius ρ = R − u the run keeps the angles from `ψ(ρ)`, where the circle
    /// of ρ about the origin enters the small disc, to the kink's meridian: it takes
    /// `∫ w(u)·(turn − ψ(ρ))·ρ du` less than the whole run; the top keeps `∫ (turn − ψ)ρ du`, the
    /// round loses `∫ (turn − ψ)ρ r dβ`, and the cylinder continued adds the cap
    /// `∫ w(y(α))·R₂ dα` back from the kink to where `y` reaches `r`.
    pub(super) fn capped(&self) -> (f64, f64) {
        let r = self.r;
        let (v0, a0) = self.bare();
        let (v1, a1) = self.run(self.big, self.turn - self.start);
        let (_, c2, a2) = self.joint();
        let d = c2[0].phypot(c2[1]);
        let al = c2[1].patan2(c2[0]);
        let kept = |rho: f64| {
            let a = (rho * rho + d * d - self.small * self.small) / (2.0 * d * rho);
            (self.turn - (al - a.clamp(-1.0, 1.0).pacos())).max(0.0)
        };
        let w = |u: f64| r - (2.0 * r * u - u * u).max(0.0).sqrt();
        let root = r.sqrt();
        let less = integrate(
            |t| {
                let u = t * t;
                w(u) * kept(self.big - u) * (self.big - u) * 2.0 * t
            },
            0.0,
            root,
        );
        let top = integrate(
            |t| {
                let u = t * t;
                kept(self.big - u) * (self.big - u) * 2.0 * t
            },
            0.0,
            root,
        );
        let round = integrate(
            |b| {
                let rho = self.big - r + r * b.pcos();
                kept(rho) * rho * r
            },
            0.0,
            FRAC_PI_2,
        );
        // Back along the small cylinder from the kink, its depth into the big circle.
        let depth = |a: f64| {
            let (s, c) = a.psin_cos();
            self.big - (c2[0] + self.small * c).phypot(c2[1] + self.small * s)
        };
        let (mut lo, mut hi) = (a2 - 1.0, a2);
        for _ in 0..200 {
            let m = 0.5 * (lo + hi);
            if depth(m) < r { hi = m } else { lo = m }
        }
        let reach = 0.5 * (lo + hi);
        // The depth grows from nothing at the kink: `α = a2 − t²`.
        let cap = integrate(
            |t| w(depth(a2 - t * t).max(0.0)) * self.small * 2.0 * t,
            0.0,
            (a2 - reach).sqrt(),
        );
        let (s, _) = section(r);
        (v0 - v1 + less, a0 + a1 - s + top - round + cap)
    }

    /// What the round removes, as primitives.
    fn removal(&self, both: bool) -> Shape {
        let (h, r) = (self.h, self.r);
        let (v, c2, a2) = self.joint();
        let big = ring([0.0, 0.0], self.big, self.start, self.turn, h, r);
        if !both && !self.inward {
            // Cut by the small arc's cylinder continued, the run keeps what lies outside it.
            let cylinder = Primitive::Cylinder {
                frame: Frame::at([c2[0], c2[1], h - r - 1.0]),
                radius: self.small,
                height: r + 2.0,
            };
            return Shape::bool(Op::Difference, big, cylinder);
        }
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
            // The wedge from the kink toward the small arc's centre round to the origin.
            let piece = match self.corner {
                CornerOther::Miter => {
                    // Each run on past its meridian; the solid loses what both take.
                    let on = Shape::bool(
                        Op::Intersection,
                        ring([0.0, 0.0], self.big, self.turn, self.turn + 0.5, h, r),
                        ring(c2, self.small, a2 - 0.5, a2, h, r),
                    );
                    Shape::bool(Op::Intersection, on, wedge(v, a2 + PI, self.turn + PI))
                }
                CornerOther::Sweep => swing(v, a2 + PI, self.turn + PI, h, r),
            };
            out = Shape::bool(Op::Union, out, piece);
        }
        out
    }
}

/// A plate whose rim runs along an arc about the origin into a tighter one at `kink`, drawn
/// between the sizes the family uses.
fn bent(rng: &mut Rng, kink: f64, inward: bool) -> Bent {
    Bent {
        big: rng.range(25.0, 35.0),
        small: rng.range(5.0, 8.0),
        start: -rng.range(15.0, 25.0).to_radians(),
        turn: rng.range(15.0, 25.0).to_radians(),
        sweep: rng.range(40.0, 60.0).to_radians(),
        kink,
        inward,
        h: 10.0,
        r: rng.range(0.8, 1.5),
        corner: CornerOther::Miter,
    }
}

/// The widest kink drawn as slight, 1°, and the real corner drawn, 15°: well either side of any
/// angle a kernel takes for a corner, so the cases never judge where that line sits.
const SLIGHT: f64 = PI / 180.0;
const CORNER: f64 = 15.0 * PI / 180.0;

/// The kinks the plate is drawn at, rad: slight ones the chain runs through, and a real corner.
const KINKS: [f64; 7] = [1e-8, 1e-7, 1e-6, 1e-5, 5e-4, SLIGHT, CORNER];

impl Bent {
    /// A point on the big arc's rim, and one on the small arc's.
    fn points(&self) -> [Vec3; 2] {
        let (_, c2, a2) = self.joint();
        let (sm, cm) = ((self.start + self.turn) / 2.0).psin_cos();
        let (s, c) = (a2 + self.sweep / 2.0).psin_cos();
        [
            [self.big * cm, self.big * sm, self.h],
            [c2[0] + self.small * c, c2[1] + self.small * s, self.h],
        ]
    }

    /// The result where the chain holds both rims (`true`) or stops at the kink: its shape, volume
    /// and area.
    fn result(&self, through: bool) -> (Shape, f64, f64) {
        let (volume, area) = if through {
            self.both()
        } else {
            self.big_alone()
        };
        let want = Shape::bool(Op::Difference, self.plate(), self.removal(through));
        (want, volume, area)
    }
}

/// `fillets/slight-chain-kinks` on arcs: a plate whose rim runs along an arc R₁ about the origin
/// into an arc R₂ at a kink, inward or outward, rounded in one call. A slight kink, 1e-8, 1e-7,
/// 1e-6, 1e-5 or 5e-4 rad or 1°, the chain runs through, so it holds both rims whether one is
/// named or both: bent inward the runs cross, and bent outward they part and are mitered; each
/// arc's run Pappus's. At a real corner, 15°, the chain stops at the kink: the big arc's rim alone, named, is cut by the small arc's cylinder continued, past the kink bent
/// inward ([`Bent::run_on`]) and short of it bent outward ([`Bent::capped`]). The kink and the
/// side are enumerated by the draw's index, inward and outward at each kink in turn, so every
/// kink is drawn each way; the plate and which rims are named are drawn at random.
pub(super) fn kinked_arcs(rng: &mut Rng, index: usize) -> Drawn {
    let kink = KINKS[index / 2 % KINKS.len()];
    let inward = index.is_multiple_of(2);
    let b = bent(rng, kink, inward);
    let through = kink <= SLIGHT;
    let named_both = through && !rng.next_u64().is_multiple_of(3);
    let (want, volume, area) = b.result(through);
    let [p, q] = b.points();
    let points = if named_both { vec![p, q] } else { vec![p] };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(super::rolling::blend(
            Act::Fillet,
            points,
            b.r,
            vec![],
        ))]),
        variant: Some("fillets/slight-chain-kinks"),
        ..Default::default()
    };
    (b.plate().into(), want, exact)
}

/// `fillets/slight-chain-kinks` on planes: a box `w × d × h` whose far side is bent at its middle
/// by `τ` from 1° to 5°, out (a convex apex, the far corners turning 90° − τ/2) or in (a concave
/// apex where the two runs part and are mitered, the far corners turning 90° + τ/2), its top loop
/// rounded `r` with every edge named. Removed `= S·L − Σ 2 tan(turn/2)·S·x̄` over the crossed
/// corners `+ 2 tan(τ/2)·S·x̄` at the miter. The apex out and in are taken in turn.
pub(super) fn slight_corners(rng: &mut Rng) -> Drawn {
    slight_corners_at(rng, CornerOther::Miter)
}

/// [`slight_corners`] with the concave apex mitered (`Miter`, the default), each run on past the
/// apex and the two trimmed against each other, `2 tan(τ/2)·S·x̄`, or swept, the ball swinging
/// round the upright, `τ·S·x̄`.
fn slight_corners_at(rng: &mut Rng, corner: CornerOther) -> Drawn {
    let (w, d, h) = (rng.range(14.0, 18.0), rng.range(8.0, 12.0), 6.0);
    let r = rng.range(0.8, 1.5);
    let tau = rng.range(1.0, 5.0).to_radians();
    let out = rng.turn(2) == 0;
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
        let (dv, da) = crossing_corner(r, t);
        volume -= dv;
        area += da;
    }
    let mut pieces: Vec<Shape> = (0..5)
        .map(|i| strip(pts[i], pts[(i + 1) % 5], h, r))
        .collect();
    if !out {
        let (dv, da) = parting_corner(r, tau, corner);
        volume -= dv;
        area += da;
        // Into the box from the apex, square to each half of the bent side.
        let (a0, a1) = (-FRAC_PI_2 - tau / 2.0, (tau / 2.0) - FRAC_PI_2);
        pieces.push(match corner {
            CornerOther::Miter => {
                let n = |a: f64| [a.pcos(), a.psin()];
                miter_piece(apex, n(a0), n(a1), h - r, h - r, r)
            }
            CornerOther::Sweep => swing(apex, a0, a1, h, r),
        });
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

    /// The worked plate's figures at the drawn kinks of 1° and 15° (volume, area).
    const F1_IN: (f64, f64) = (3277.4229905694, 1506.6256626518);
    const F1_OUT: (f64, f64) = (3308.8356488583, 1512.9110002933);
    /// Bent outward at 1° with the ball swept round the upright, the alternate figure.
    const F1_OUT_SWEPT: (f64, f64) = (3308.8356488808, 1512.9110002603);
    const F15_IN: (f64, f64) = (3061.1364309455, 1467.8055709933);
    const F15_OUT: (f64, f64) = (3527.2858510056, 1561.8398236200);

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
            corner: CornerOther::Miter,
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
        // The big rim alone: run on past the kink bent inward (checked by slices), cut short of
        // it bent outward (checked about the small arc's centre).
        for (k, inward, v, a) in [
            (5e-4, true, 3293.4138950915094, 1511.2928431044),
            (8f64.to_radians(), false, 3419.6671679755, 1538.6387011314),
            (CORNER, true, F15_IN.0, F15_IN.1),
            (CORNER, false, F15_OUT.0, F15_OUT.1),
        ] {
            let (gv, ga) = worked(k, inward).big_alone();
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
            let (dv, _) = crossing_corner(r, kink);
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
            let (dv, _) = crossing_corner(r, tau);
            assert!((overlap + dv).abs() < 1e-12, "{tau}: {overlap} {}", -dv);
        }
        let c = r.powi(3) * (5.0 / 3.0 - FRAC_PI_2);
        assert!((crossing_corner(r, FRAC_PI_2).0 + c).abs() < 1e-14);
    }

    /// What a round of depth `w` leaves of a polygon's plan: its area and its boundary's length,
    /// and the region. The sides moved in by `w` and met at convex corners, where the runs cross;
    /// at a reflex corner, where they part, met too where the runs are mitered (each continued,
    /// taking a point where both take it), or an arc of radius `w` about the corner where the
    /// ball swings round it (the region within the polygon at least `w` from its sides).
    fn inset(pts: &[[f64; 2]], w: f64, corner: CornerOther) -> (f64, f64, Profile) {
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
            let start = if convex_in || corner == CornerOther::Miter {
                meet(prev, i)
            } else {
                let nn = [-u1[1], u1[0]];
                [pts[i][0] + w * nn[0], pts[i][1] + w * nn[1]]
            };
            let end = if convex_out || corner == CornerOther::Miter {
                meet(i, next)
            } else {
                let b = pts[next];
                let nn = [-u1[1], u1[0]];
                [b[0] + w * nn[0], b[1] + w * nn[1]]
            };
            loop_.push(Seg::Line { a: start, b: end });
            if !convex_out && corner == CornerOther::Sweep {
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
        (p.area(), p.perimeter(), p)
    }

    /// The slight-corner box's figures slice by slice: at depth `h` under the top the round has
    /// taken the plan within `w(h)` of the outline, the polygon less its inset by `w`; the round's
    /// area is the inset's perimeter `ℓ(y)` along the section's arc (the coarea formula), the top
    /// loses the band to depth `r`, the walls an `r` high strip. No corner term appears. And the
    /// shape holds what the slices say, about the apex too.
    #[test]
    fn slight_corners_meet_their_slices() {
        let mut seen = std::collections::BTreeSet::new();
        let both = |c| [(c, CornerOther::Miter), (c, CornerOther::Sweep)];
        for (case, corner) in (0..30).flat_map(both) {
            let mut rng = Rng::new(13);
            rng.at_case(case);
            let (base, want, e) = slight_corners_at(&mut rng, corner);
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
            let taken = ends(|hh| area0 - inset(&pts, w(hh), corner).0, 0.0, r);
            let round = integrate(
                |b| inset(&pts, r - r * b.cos(), corner).1 * r,
                0.0,
                FRAC_PI_2,
            );
            let v = area0 * h - taken;
            let a = 2.0 * area0 + len * h - (area0 - inset(&pts, r, corner).0) - len * r + round;
            let (gv, ga) = (e.result_volume.unwrap(), e.result_area.unwrap());
            assert!((gv - v).abs() < 1e-10 * v, "{gv} {v}");
            assert!((ga - a).abs() < 1e-10 * a, "{ga} {a}");
            seen.insert((pts[3][1] > pts[2][1], corner));
            // A point within r of the top is held where it lies in what the round leaves of the
            // plan at its depth: past w from the nearest side within the side's own span or from
            // the nearest corner where the ball swings, inside the sides moved in by w and met at
            // every corner where the runs are mitered. Half the points about the apex.
            let mut sampler = Rng::new(8);
            let apex = pts[3];
            let near = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
                let l = (b[0] - a[0]).hypot(b[1] - a[1]);
                let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
                let t = ((p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1]).clamp(0.0, l);
                (p[0] - a[0] - t * u[0]).hypot(p[1] - a[1] - t * u[1])
            };
            for k in 0..600 {
                let q = if k % 2 == 0 {
                    [
                        sampler.range(0.0, pts[1][0]),
                        sampler.range(0.0, pts[2][1].max(pts[3][1])),
                        sampler.range(h - r, *h),
                    ]
                } else {
                    [
                        apex[0] + sampler.range(-1.5 * r, 1.5 * r),
                        apex[1] - sampler.range(0.0, 1.5 * r),
                        sampler.range(h - r, *h),
                    ]
                };
                let p2 = [q[0], q[1]];
                if !profile.contains(p2) {
                    continue;
                }
                let reach = w(h - q[2]);
                let (held, margin) = match corner {
                    CornerOther::Sweep => {
                        let depth = (0..pts.len())
                            .map(|i| near(pts[i], pts[(i + 1) % pts.len()], p2))
                            .fold(f64::INFINITY, f64::min);
                        (depth > reach, (depth - reach).abs())
                    }
                    CornerOther::Miter => {
                        let (_, _, left) = inset(&pts, reach, corner);
                        let margin = left.loops[0]
                            .iter()
                            .map(|s| match s {
                                Seg::Line { a, b } => near(*a, *b, p2),
                                _ => unreachable!(),
                            })
                            .fold(f64::INFINITY, f64::min);
                        (left.contains(p2), margin)
                    }
                };
                if margin > 1e-6 {
                    assert_eq!(oracle::contains(&want, q), held, "{q:?} {corner:?}");
                }
            }
        }
        assert_eq!(seen.len(), 4);
    }

    /// The bent plate's shape holds what its runs define about the kink: a point under the top
    /// is taken where its depth into either arc's circle, on that arc's side of its meridian at
    /// the kink, is within the section's reach at its height, or, outward between the meridians,
    /// where both depths are (mitered) or its distance from the kink's upright is (swept).
    #[test]
    fn a_bent_plate_s_shape_is_its_runs() {
        for (inward, corner) in [
            (true, CornerOther::Miter),
            (false, CornerOther::Miter),
            (false, CornerOther::Sweep),
        ] {
            let b = Bent {
                corner,
                ..worked(5e-4, inward)
            };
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
                    taken = match corner {
                        CornerOther::Miter => y1 <= reach && y2 <= reach,
                        CornerOther::Sweep => d <= reach,
                    };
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

    /// The crossing between the arcs by quadrature: at the slight kinks it is the plane corner's
    /// closed form, volume and area; at 5° and 8° it parts from it by under 1e-6, the arcs' own
    /// curvature, and agrees there with the independent script's wedge integrals.
    #[test]
    fn the_crossing_by_quadrature_is_the_plane_corner_s_where_slight() {
        for kink in [1e-5, 5e-4] {
            let b = worked(kink, true);
            let (dv, da) = b.crossing();
            let (pv, pa) = crossing_corner(b.r, kink);
            assert!(
                (dv - pv).abs() < 1e-13 + 1e-9 * pv.abs(),
                "{kink}: {dv} {pv}"
            );
            assert!(
                (da - pa).abs() < 1e-12 + 1e-8 * pa.abs(),
                "{kink}: {da} {pa}"
            );
        }
        // The scripts' wedge at 5°, from scipy's quadrature: the overlap (kinks.py) and the area
        // change (wedge5.py, each ray split where the depths swap and reach r).
        let b = worked(5f64.to_radians(), true);
        let (dv, da) = b.crossing();
        assert!((-dv - 0.004185953344758749).abs() < 1e-11, "{dv}");
        assert!((da + 0.006182272922146962).abs() < 1e-12, "{da}");
        let (pv, _) = crossing_corner(b.r, b.kink);
        assert!((dv - pv).abs() < 1e-6 && (dv - pv).abs() > 1e-8);
    }

    /// The miter between the arcs where the runs part, bent outward, by the same quadrature: at
    /// the slight kinks it is the plane corner's closed form, volume and area, turned round from
    /// the crossing's; at 1° and 5° it agrees with an independent script's wedge integrals
    /// (scipy's adaptive quadrature in polar coordinates about the kink, each ray split where
    /// the deeper circle changes, of `w(max(y₁, y₂))`, and of `g(max(y₁, y₂)) − 1` where
    /// `max(y₁, y₂) < r`), and at 1° it lies 2.25e-8 mm³ past the swing it replaces.
    #[test]
    fn the_miter_by_quadrature_is_the_plane_corner_s_where_slight() {
        for kink in [1e-5, 5e-4] {
            let b = worked(kink, false);
            let (dv, da) = b.parting();
            let (pv, pa) = parting_corner(b.r, kink, CornerOther::Miter);
            assert!(
                (dv - pv).abs() < 1e-13 + 1e-9 * pv.abs(),
                "{kink}: {dv} {pv}"
            );
            assert!(
                (da - pa).abs() < 1e-12 + 1e-8 * pa.abs(),
                "{kink}: {da} {pa}"
            );
        }
        for (kink, v, a) in [
            (SLIGHT, 0.000836649089863494, 0.0012356619981472132),
            (
                5f64.to_radians(),
                0.004185953344877151,
                0.006182272922146917,
            ),
        ] {
            let b = worked(kink, false);
            let (dv, da) = b.parting();
            assert!((dv - v).abs() < 1e-13, "{kink}: {dv} {v}");
            assert!((da - a).abs() < 1e-12, "{kink}: {da} {a}");
        }
        let b = worked(SLIGHT, false);
        let (sv, _) = parting_corner(b.r, SLIGHT, CornerOther::Sweep);
        let gap = b.parting().0 - sv;
        assert!((gap - 2.2547e-8).abs() < 1e-11, "{gap}");
    }

    /// Where the chain stops at a kink, the big arc's run on past it taken another way: the volume
    /// by slices at each depth ζ below the top, the plan area the run takes there, `ρ ≥ R − y(ζ)`
    /// past the kink's meridian and inside the small arc's disc, by Green's theorem round its
    /// boundary; the top by the same at `ζ = r`; the round by its level circles, `ρ(φ − turn)` times
    /// the section's arc length per depth; the small wall by depths, the arc of it shallower than
    /// `y(ζ)`. Against [`Bent::run_on`] at 15°, 8° and 5e-4, bent inward.
    #[test]
    fn a_stopped_run_meets_its_slices() {
        for kink in [CORNER, 8f64.to_radians(), 5e-4] {
            let inward = true;
            let b = worked(kink, inward);
            let (r, big, small) = (b.r, b.big, b.small);
            let (_, c2, _) = b.joint();
            let y = |z: f64| r - (r * r - (r - z) * (r - z)).max(0.0).sqrt();
            // Where the circle of radius ρ about the origin meets the small circle, the meeting
            // at the larger angle within half a radian past the kink.
            let meet = |rho: f64| -> [f64; 2] {
                let d = c2[0].hypot(c2[1]);
                let a = (rho * rho - small * small + d * d) / (2.0 * d);
                let hh = (rho * rho - a * a).max(0.0).sqrt();
                let u = [c2[0] / d, c2[1] / d];
                let pts = [
                    [a * u[0] - hh * u[1], a * u[1] + hh * u[0]],
                    [a * u[0] + hh * u[1], a * u[1] - hh * u[0]],
                ];
                let ang = |p: [f64; 2]| p[1].atan2(p[0]);
                *pts.iter()
                    .filter(|p| ang(**p) > b.turn - 1e-9 && ang(**p) < b.turn + 0.5)
                    .max_by(|p, q| ang(**p).total_cmp(&ang(**q)))
                    .unwrap_or(&[big * b.turn.cos(), big * b.turn.sin()])
            };
            let plan = |inner: f64| {
                let (po, pi) = (meet(big), meet(inner));
                let (fo, fi) = (po[1].atan2(po[0]), pi[1].atan2(pi[0]));
                let (ao, ai) = (
                    (po[1] - c2[1]).atan2(po[0] - c2[0]),
                    (pi[1] - c2[1]).atan2(pi[0] - c2[0]),
                );
                let mut da = ai - ao;
                if da > PI {
                    da -= 2.0 * PI;
                } else if da < -PI {
                    da += 2.0 * PI;
                }
                let arc = 0.5
                    * (small * small * da
                        + small * (c2[0] * (ai.sin() - ao.sin()) - c2[1] * (ai.cos() - ao.cos())));
                0.5 * big * big * (fo - b.turn) - 0.5 * inner * inner * (fi - b.turn) + arc
            };
            let more = integrate(|t| plan(big - y(t * t)) * 2.0 * t, 0.0, r.sqrt());
            let top = plan(big - r);
            // The section's arc length per depth, r/√(2rζ − ζ²), in ζ = t².
            let round = integrate(
                |t| {
                    let z = t * t;
                    let rho = big - y(z);
                    let p = meet(rho);
                    let span = p[1].atan2(p[0]) - b.turn;
                    rho * span * r / (2.0 * r - z).sqrt() * 2.0
                },
                0.0,
                r.sqrt(),
            );
            // The small wall: at depth ζ, the arc from where it enters the big circle to where its
            // depth into it reaches y(ζ).
            let depth = |a: f64| big - (c2[0] + small * a.cos()).hypot(c2[1] + small * a.sin());
            let a2 = b.joint().2;
            let enters = if inward {
                a2
            } else {
                let (mut lo, mut hi) = (a2 + 1e-9, a2 + 1.0);
                // Past the kink the wall runs outside the big circle, then back in.
                let mut probe = a2 + 1e-9;
                while depth(probe) <= 0.0 && probe < a2 + 1.0 {
                    lo = probe;
                    probe = a2 + (probe - a2) * 1.5;
                }
                hi = hi.min(probe);
                for _ in 0..200 {
                    let m = 0.5 * (lo + hi);
                    if depth(m) <= 0.0 { lo = m } else { hi = m }
                }
                0.5 * (lo + hi)
            };
            let reach = |target: f64| {
                let (mut lo, mut hi) = (enters, enters + 1.0);
                for _ in 0..200 {
                    let m = 0.5 * (lo + hi);
                    if depth(m) < target { lo = m } else { hi = m }
                }
                0.5 * (lo + hi)
            };
            let wall = integrate(
                |t| small * (reach(y(t * t)) - enters) * 2.0 * t,
                0.0,
                r.sqrt(),
            );
            let (v0, a0) = b.bare();
            let (v1, a1) = b.run(big, b.turn - b.start);
            let (s, _) = section(r);
            let (gv, ga) = (v0 - v1 - more, a0 + a1 - top + round - wall - s);
            let (v, a) = b.run_on();
            assert!((gv - v).abs() < 1e-9, "{kink} {inward}: {gv} {v}");
            assert!((ga - a).abs() < 1e-9, "{kink} {inward}: {ga} {a}");
        }
    }

    /// The worked plate's figures at 1°, both rims in the chain, a second way. The plan and its
    /// perimeter from the outline's pieces: the sector of R₁, the triangle of the origin, the kink
    /// and the small arc's centre, the sector of R₂. Each run by slices: at depth ζ under the top
    /// it takes the annular sector `y(ζ)` wide; the top loses the sector `r` wide, the wall the
    /// band, and the round its area by depth, `r dβ` along the section times the level arc. Bent
    /// inward, the crossing by slices too: at depth ζ the two runs share, in the wedge between the
    /// meridians, the region where both depths are under `y(ζ)`, bounded by the meridians, the
    /// big circle's level arc out to where it meets the small one's and the small one's back, its
    /// area by Green's theorem round those pieces; the top shared is that region at `y = r`; the
    /// rounds' change, `∫ g(min) − g(y₁) − g(y₂)` over the wedge, by the coarea formula, `r dβ`
    /// times the level arcs' lengths, of the deeper circle's arc kept less both arcs whole. Bent
    /// outward and mitered, the same region is what the runs run on to take between the meridians,
    /// where both depths are under `y(ζ)`, and the rounds gain the level arcs from the meridians
    /// to their meeting; swept, the swing by its sections about the upright, `θ ∫ w(ρ)ρ dρ`, and
    /// its horn's area `θ ∫ ρ r dβ` less the top's sector. Against [`Bent::both`] to 1e-9.
    #[test]
    fn the_one_degree_figures_by_slices() {
        for (inward, corner) in [
            (true, CornerOther::Miter),
            (false, CornerOther::Miter),
            (false, CornerOther::Sweep),
        ] {
            let b = Bent {
                corner,
                ..worked(SLIGHT, inward)
            };
            let (r, big, small, h) = (b.r, b.big, b.small, b.h);
            let (v, c2, a2) = b.joint();
            let phi1 = b.turn - b.start;
            let plan = 0.5 * big * big * phi1
                + 0.5 * (v[0] * c2[1] - v[1] * c2[0])
                + 0.5 * small * small * b.sweep;
            let perimeter = big + big * phi1 + small * b.sweep + small + c2[0].hypot(c2[1]);
            let (v0, a0) = (plan * h, 2.0 * plan + perimeter * h);
            // Depth at which the zone reaches ζ under the top, and its form in β: y = r(1 − cos β).
            let y = |z: f64| r - (r * r - (r - z) * (r - z)).max(0.0).sqrt();
            let run = |radius: f64, phi: f64| {
                let vol = integrate(
                    |t| {
                        let yy = y(t * t);
                        0.5 * phi * (radius * radius - (radius - yy) * (radius - yy)) * 2.0 * t
                    },
                    0.0,
                    r.sqrt(),
                );
                let top = 0.5 * phi * (radius * radius - (radius - r) * (radius - r));
                let wall = phi * radius * r;
                let round = integrate(
                    |be| r * phi * (radius - r * (1.0 - be.cos())),
                    0.0,
                    FRAC_PI_2,
                );
                (vol, round - top - wall)
            };
            let (v1, a1) = run(big, phi1);
            let (v2, a2r) = run(small, b.sweep);
            let sec = integrate(
                |t| (r - (2.0 * r * t * t - t.powi(4)).max(0.0).sqrt()) * 2.0 * t,
                0.0,
                r.sqrt(),
            );
            let (vc, ac) = if inward || corner == CornerOther::Miter {
                // Meridians from the kink: toward the origin and toward the small centre.
                let m1 = [-v[0] / big, -v[1] / big];
                let m2 = [(c2[0] - v[0]) / small, (c2[1] - v[1]) / small];
                let ang = |o: [f64; 2], p: [f64; 2]| (p[1] - o[1]).atan2(p[0] - o[0]);
                // The ray from the kink along m meets the circle about o of radius ρ.
                let hit = |m: [f64; 2], o: [f64; 2], rho: f64| {
                    let d = [v[0] - o[0], v[1] - o[1]];
                    let bq = m[0] * d[0] + m[1] * d[1];
                    let cq = d[0] * d[0] + d[1] * d[1] - rho * rho;
                    let s = -bq - (bq * bq - cq).sqrt();
                    let s = if s > 0.0 {
                        s
                    } else {
                        -bq + (bq * bq - cq).sqrt()
                    };
                    [v[0] + s * m[0], v[1] + s * m[1]]
                };
                // The two level circles' meeting inside the wedge.
                let meet = |yy: f64| {
                    let (ra, rb) = (big - yy, small - yy);
                    let d = c2[0].hypot(c2[1]);
                    let a = (ra * ra - rb * rb + d * d) / (2.0 * d);
                    let hh = (ra * ra - a * a).max(0.0).sqrt();
                    let u = [c2[0] / d, c2[1] / d];
                    let pts = [
                        [a * u[0] - hh * u[1], a * u[1] + hh * u[0]],
                        [a * u[0] + hh * u[1], a * u[1] - hh * u[0]],
                    ];
                    let near = |p: [f64; 2]| (p[0] - v[0]).hypot(p[1] - v[1]);
                    if near(pts[0]) < near(pts[1]) {
                        pts[0]
                    } else {
                        pts[1]
                    }
                };
                let arc = |o: [f64; 2], rho: f64, p: [f64; 2], q: [f64; 2]| {
                    let (a0, mut a1) = (ang(o, p), ang(o, q));
                    while a1 - a0 > PI {
                        a1 -= TAU;
                    }
                    while a1 - a0 < -PI {
                        a1 += TAU;
                    }
                    let green = 0.5
                        * (rho * rho * (a1 - a0)
                            + rho * (o[0] * (a1.sin() - a0.sin()) - o[1] * (a1.cos() - a0.cos())));
                    (green, rho * (a1 - a0).abs())
                };
                let line = |p: [f64; 2], q: [f64; 2]| 0.5 * (p[0] * q[1] - p[1] * q[0]);
                // The region round: the kink, out along m1 to the big level arc, along it to the
                // meeting, along the small level arc to m2, back to the kink. Its area, and the
                // lengths of each level arc inside the wedge whole and from the meeting on.
                let level = |yy: f64| {
                    let p1 = hit(m1, [0.0, 0.0], big - yy);
                    let x = meet(yy);
                    let p2 = hit(m2, c2, small - yy);
                    let (g1, _) = arc([0.0, 0.0], big - yy, p1, x);
                    let (g2, _) = arc(c2, small - yy, x, p2);
                    let area = (line(v, p1) + g1 + g2 + line(p2, v)).abs();
                    // Each level circle across the whole wedge, and its part past the meeting.
                    let q1 = hit(m2, [0.0, 0.0], big - yy);
                    let q2 = hit(m1, c2, small - yy);
                    let (_, l1) = arc([0.0, 0.0], big - yy, p1, q1);
                    let (_, l2) = arc(c2, small - yy, q2, p2);
                    let (_, k1) = arc([0.0, 0.0], big - yy, x, q1);
                    let (_, k2) = arc(c2, small - yy, q2, x);
                    // Bent outward, the level arcs from the meridians to the meeting.
                    let (_, j1) = arc([0.0, 0.0], big - yy, p1, x);
                    let (_, j2) = arc(c2, small - yy, x, p2);
                    (area, l1, l2, k1 + k2, j1 + j2)
                };
                let shared = integrate(|t| level(y(t * t)).0 * 2.0 * t, 0.0, r.sqrt());
                let top = level(r).0;
                if inward {
                    let rounds = integrate(
                        |be| {
                            let (_, l1, l2, kept, _) = level(r * (1.0 - be.cos()));
                            r * (kept - l1 - l2)
                        },
                        0.0,
                        FRAC_PI_2,
                    );
                    (-shared, top + rounds)
                } else {
                    let rounds = integrate(|be| r * level(r * (1.0 - be.cos())).4, 0.0, FRAC_PI_2);
                    (shared, rounds - top)
                }
            } else {
                let th = b.kink;
                let vol = th
                    * integrate(
                        |t| {
                            let rho = t * t;
                            (r - (2.0 * r * rho - rho * rho).max(0.0).sqrt()) * rho * 2.0 * t
                        },
                        0.0,
                        r.sqrt(),
                    );
                let horn = th * integrate(|be| r * (1.0 - be.cos()) * r, 0.0, FRAC_PI_2);
                (vol, horn - th * r * r / 2.0)
            };
            let _ = a2;
            let (gv, ga) = (v0 - v1 - v2 - vc, a0 + a1 + a2r + ac - 2.0 * sec);
            let (want_v, want_a) = b.both();
            assert!(
                (gv - want_v).abs() < 1e-9,
                "{inward} {corner:?}: {gv} {want_v}"
            );
            assert!(
                (ga - want_a).abs() < 1e-9,
                "{inward} {corner:?}: {ga} {want_a}"
            );
            let (fv, fa) = match (inward, corner) {
                (true, _) => F1_IN,
                (false, CornerOther::Miter) => F1_OUT,
                (false, CornerOther::Sweep) => F1_OUT_SWEPT,
            };
            assert!(
                (gv - fv).abs() < 1e-9 && (ga - fa).abs() < 1e-9,
                "{inward} {corner:?}: {gv} {ga}"
            );
        }
    }

    /// The capped run (bent outward, the big rim alone) a second way, in polar coordinates about
    /// the small arc's centre instead of the origin: what the run keeps is the part of its zone
    /// inside the small disc and short of the kink's meridian, along each ray from that centre
    /// between where the depth into the big circle reaches `r` (or the meridian) and the small
    /// circle. The top kept is that region's plan; the round lost its area over the plan,
    /// `r/√(2ru − u²)` per unit; the cap the small cylinder's strip above the round, by heights:
    /// at height ζ under the top the arc back from the kink to where the depth reaches `y(ζ)`.
    #[test]
    fn a_capped_run_meets_its_integral_about_the_small_centre() {
        for kink in [CORNER, 8f64.to_radians(), 5e-4] {
            let b = worked(kink, false);
            let (r, big, small) = (b.r, b.big, b.small);
            let (v, c2, a2) = b.joint();
            let depth_at = |p: [f64; 2]| big - p[0].hypot(p[1]);
            let at = |a: f64, rho: f64| [c2[0] + rho * a.cos(), c2[1] + rho * a.sin()];
            let depth = |a: f64| depth_at(at(a, small));
            // The meridian's line through the origin and the kink: the side short of it.
            let short = |p: [f64; 2]| v[0] * p[1] - v[1] * p[0] <= 0.0;
            let (mut lo, mut hi) = (a2 - 1.0, a2);
            for _ in 0..200 {
                let m = 0.5 * (lo + hi);
                if depth(m) < r { hi = m } else { lo = m }
            }
            let reach = 0.5 * (lo + hi);
            // Along the ray at α, inward from the small circle: the depth grows; stop at r or at
            // the meridian, whichever comes first.
            let inner = |a: f64| {
                let (mut lo, mut hi) = (small - 3.0 * r, small);
                for _ in 0..200 {
                    let m = 0.5 * (lo + hi);
                    let p = at(a, m);
                    if depth_at(p) < r && short(p) {
                        hi = m
                    } else {
                        lo = m
                    }
                }
                0.5 * (lo + hi)
            };
            let w = |u: f64| r - (2.0 * r * u - u * u).max(0.0).sqrt();
            let g = |u: f64| r / (2.0 * r * u - u * u).max(1e-300).sqrt();
            // α = a2 − t², ρ = small − s²: both take out the square roots at the kink.
            // Where the ray's point at depth r crosses the meridian: the inner limit's kink.
            let deep = |a: f64| {
                let (mut lo, mut hi) = (small - 3.0 * r, small);
                for _ in 0..200 {
                    let m = 0.5 * (lo + hi);
                    if depth_at(at(a, m)) < r {
                        hi = m
                    } else {
                        lo = m
                    }
                }
                at(a, 0.5 * (lo + hi))
            };
            let (mut lo, mut hi) = (reach, a2);
            for _ in 0..200 {
                let m = 0.5 * (lo + hi);
                if short(deep(m)) { lo = m } else { hi = m }
            }
            let turn_at = (a2 - 0.5 * (lo + hi)).sqrt();
            let over = |f: &dyn Fn(f64) -> f64| {
                // Along the ray at α by the depth u = τ² instead of ρ: the point u deep is
                // `ρ(u) = −c·e + √((c·e)² − |c|² + (R − u)²)` out, `|dρ/du| = (R − u)/√(…)`.
                let ray = |t: f64| {
                    let a = a2 - t * t;
                    let e = [a.cos(), a.sin()];
                    let ce = c2[0] * e[0] + c2[1] * e[1];
                    let cc = c2[0] * c2[0] + c2[1] * c2[1];
                    let (u0, u1) = (depth(a).max(0.0), depth_at(at(a, inner(a))));
                    integrate(
                        |tau| {
                            let u = tau * tau;
                            let root = (ce * ce - cc + (big - u) * (big - u)).sqrt();
                            let rho = -ce + root;
                            f(u) * rho * (big - u) / root * 2.0 * tau
                        },
                        u0.sqrt(),
                        u1.sqrt(),
                    ) * 2.0
                        * t
                };
                integrate(ray, 0.0, turn_at) + integrate(ray, turn_at, (a2 - reach).sqrt())
            };
            let less = over(&|u| w(u));
            let top = over(&|_| 1.0);
            let round = over(&|u| g(u));
            let y = |z: f64| r - (r * r - (r - z) * (r - z)).max(0.0).sqrt();
            let back = |target: f64| {
                let (mut lo, mut hi) = (a2 - 1.0, a2);
                for _ in 0..200 {
                    let m = 0.5 * (lo + hi);
                    if depth(m) < target { hi = m } else { lo = m }
                }
                a2 - 0.5 * (lo + hi)
            };
            let cap = integrate(|t| small * back(y(t * t)) * 2.0 * t, 0.0, r.sqrt());
            let (v0, a0) = b.bare();
            let (v1, a1) = b.run(big, b.turn - b.start);
            let (s, _) = section(r);
            let (gv, ga) = (v0 - v1 + less, a0 + a1 - s + top - round + cap);
            let (want_v, want_a) = b.capped();
            assert!((gv - want_v).abs() < 1e-9, "{kink}: {gv} {want_v}");
            assert!((ga - want_a).abs() < 1e-9, "{kink}: {ga} {want_a}");
        }
    }

    /// The bent plate's shape at 1° and 15°, both rims and the big one stopped: a point under the
    /// top is taken where it is in a run's band, past the kink in the big arc's band and in the
    /// small arc's disc where the chain stops bent inward, short of the kink and outside the small
    /// disc where it stops bent outward, or, between the meridians bent outward, in both runs'
    /// bands where mitered or within the swing's reach of the upright where swept. Half the points
    /// lie within `r` of the kink.
    #[test]
    fn a_bent_plate_s_shape_at_wide_kinks() {
        let corners = [CornerOther::Miter, CornerOther::Sweep];
        for (kink, corner) in [SLIGHT, CORNER]
            .into_iter()
            .flat_map(|k| corners.map(|c| (k, c)))
        {
            for inward in [true, false] {
                for through in [true, false] {
                    let b = Bent {
                        corner,
                        ..worked(kink, inward)
                    };
                    let (want, _, _) = b.result(through);
                    let (v, c2, a2) = b.joint();
                    let w = |hh: f64| b.r - (b.r * b.r - (b.r - hh) * (b.r - hh)).max(0.0).sqrt();
                    let plan = Profile {
                        loops: vec![b.outline()],
                    };
                    let mut sampler = Rng::new(8);
                    let mut checked = 0;
                    for k in 0..3000 {
                        let q = if k % 2 == 0 {
                            [
                                v[0] + sampler.range(-3.0, 1.0),
                                v[1] + sampler.range(-2.0, 2.5),
                                sampler.range(b.h - b.r, b.h),
                            ]
                        } else {
                            [
                                v[0] + sampler.range(-b.r, b.r),
                                v[1] + sampler.range(-b.r, b.r),
                                sampler.range(b.h - b.r, b.h),
                            ]
                        };
                        let p = [q[0], q[1]];
                        if !plan.contains(p) {
                            continue;
                        }
                        let reach = w(b.h - q[2]);
                        let a1 = p[1].atan2(p[0]);
                        let y1 = b.big - p[0].hypot(p[1]);
                        let al = (p[1] - c2[1]).atan2(p[0] - c2[0]);
                        let y2 = b.small - (p[0] - c2[0]).hypot(p[1] - c2[1]);
                        let band1 = (0.0..=reach).contains(&y1);
                        let mut margin = (y1 - reach).abs().min(y1.abs());
                        let taken = if through {
                            let mut t = (a1 <= b.turn && band1) || (al >= a2 && y2 <= reach);
                            margin = margin.min((y2 - reach).abs());
                            if !inward && a1 > b.turn && al < a2 {
                                let d = (p[0] - v[0]).hypot(p[1] - v[1]);
                                t = match corner {
                                    CornerOther::Miter => band1 && y2 <= reach,
                                    CornerOther::Sweep => d <= reach,
                                };
                                margin = margin.min((d - reach).abs());
                            }
                            t
                        } else {
                            margin = margin.min(y2.abs());
                            if inward {
                                band1 && (a1 <= b.turn || y2 >= 0.0)
                            } else {
                                band1 && a1 <= b.turn && y2 < 0.0
                            }
                        };
                        margin = margin
                            .min((a1 - b.turn).abs() * 20.0)
                            .min((al - a2).abs() * 5.0);
                        if margin > 1e-6 {
                            assert_eq!(
                                oracle::contains(&want, q),
                                !taken,
                                "{q:?} {kink} {inward} {through} {corner:?}"
                            );
                            checked += 1;
                        }
                    }
                    assert!(checked > 100, "{checked}");
                }
            }
        }
    }

    /// The default seed draws every kink each way, as the draw's index enumerates them: the
    /// family's cases, read back from their shapes, hold each kink inward and outward.
    #[test]
    fn every_kink_is_drawn_each_way() {
        let mut seen = std::collections::BTreeSet::new();
        let mut n = 0;
        for c in crate::generate::cases(1) {
            if c.family != "fillet-slight-kinks-between-arcs" {
                continue;
            }
            n += 1;
            // The plate's outline: the big arc ends at the kink, where the small arc leaves.
            let Shape::Prim(Primitive::Extrude { profile, .. }) = &c.a else {
                panic!("{}", c.id)
            };
            let lp = &profile.loops[0];
            let (
                Seg::Arc {
                    start: s1,
                    sweep: w1,
                    ..
                },
                Seg::Arc {
                    center, start: s2, ..
                },
            ) = (&lp[1], &lp[2])
            else {
                panic!("{}", c.id)
            };
            // The big arc's tangent at its end and the small arc's at its start, both
            // counter-clockwise: the turn between them, positive inward.
            let (e1, e2) = (s1 + w1, *s2);
            let turn = e2 - e1;
            let inward = turn > 0.0;
            let kink = turn.abs();
            let k = KINKS
                .iter()
                .position(|&x| (x - kink).abs() < 1e-9 * x.max(1e-6))
                .unwrap_or_else(|| panic!("{} {kink}", c.id));
            let _ = center;
            seen.insert((k, inward));
        }
        assert_eq!(n, 28);
        assert_eq!(seen.len(), 2 * KINKS.len(), "{seen:?}");
    }
}
