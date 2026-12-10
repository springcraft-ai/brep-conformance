//! A floor round riding a bore's rim in a wall bowed in plan but not turned: a room whose wall is
//! a parabolic cylinder, and the tub round it, with a bore through that wall whose lowest point is
//! under the ball's radius above the floor.

use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use crate::swept;

/// A value and its first three derivatives in one parameter (truncated Taylor arithmetic), so that
/// a spine given in closed form carries its own exact derivatives (L. B. Rall, *Automatic
/// Differentiation: Techniques and Applications*, Springer LNCS 120, 1981).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Jet([f64; 4]);

impl Jet {
    pub(super) fn var(x: f64) -> Jet {
        Jet([x, 1.0, 0.0, 0.0])
    }

    pub(super) fn con(x: f64) -> Jet {
        Jet([x, 0.0, 0.0, 0.0])
    }

    pub(super) fn v(self) -> f64 {
        self.0[0]
    }

    /// The derivative, as a jet one order shorter: its last term is unknown and left at 0.
    pub(super) fn prime(self) -> Jet {
        Jet([self.0[1], self.0[2], self.0[3], 0.0])
    }

    /// `φ(self)` from `φ` and its first three derivatives at the value (Faà di Bruno).
    fn chain(self, p: [f64; 4]) -> Jet {
        let [_, a, b, c] = self.0;
        Jet([
            p[0],
            p[1] * a,
            p[2] * a * a + p[1] * b,
            p[3] * a * a * a + 3.0 * p[2] * a * b + p[1] * c,
        ])
    }

    pub(super) fn sqrt(self) -> Jet {
        let s = self.0[0].sqrt();
        let x = self.0[0];
        self.chain([s, 0.5 / s, -0.25 / (s * x), 0.375 / (s * x * x)])
    }

    pub(super) fn sin(self) -> Jet {
        let (s, c) = self.0[0].psin_cos();
        self.chain([s, c, -s, -c])
    }

    pub(super) fn cos(self) -> Jet {
        let (s, c) = self.0[0].psin_cos();
        self.chain([c, -s, -c, s])
    }

    fn recip(self) -> Jet {
        let x = self.0[0];
        self.chain([
            1.0 / x,
            -1.0 / (x * x),
            2.0 / (x * x * x),
            -6.0 / (x * x * x * x),
        ])
    }
}

impl std::ops::Add for Jet {
    type Output = Jet;
    fn add(self, o: Jet) -> Jet {
        Jet([0, 1, 2, 3].map(|i| self.0[i] + o.0[i]))
    }
}

impl std::ops::Sub for Jet {
    type Output = Jet;
    fn sub(self, o: Jet) -> Jet {
        Jet([0, 1, 2, 3].map(|i| self.0[i] - o.0[i]))
    }
}

impl std::ops::Neg for Jet {
    type Output = Jet;
    fn neg(self) -> Jet {
        Jet(self.0.map(|x| -x))
    }
}

impl std::ops::Mul for Jet {
    type Output = Jet;
    fn mul(self, o: Jet) -> Jet {
        let ([a0, a1, a2, a3], [b0, b1, b2, b3]) = (self.0, o.0);
        Jet([
            a0 * b0,
            a1 * b0 + a0 * b1,
            a2 * b0 + 2.0 * a1 * b1 + a0 * b2,
            a3 * b0 + 3.0 * a2 * b1 + 3.0 * a1 * b2 + a0 * b3,
        ])
    }
}

impl std::ops::Div for Jet {
    type Output = Jet;
    #[allow(clippy::suspicious_arithmetic_impl)]
    fn div(self, o: Jet) -> Jet {
        self * o.recip()
    }
}

impl std::ops::Mul<f64> for Jet {
    type Output = Jet;
    fn mul(self, s: f64) -> Jet {
        Jet(self.0.map(|x| x * s))
    }
}

impl std::ops::Add<f64> for Jet {
    type Output = Jet;
    fn add(self, s: f64) -> Jet {
        Jet([self.0[0] + s, self.0[1], self.0[2], self.0[3]])
    }
}

/// A point of jets.
pub(super) type P3 = [Jet; 3];

fn pv(p: P3) -> Vec3 {
    p.map(Jet::v)
}

fn pd(p: P3) -> Vec3 {
    p.map(|j| j.0[1])
}

fn pdd(p: P3) -> Vec3 {
    p.map(|j| j.0[2])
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

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Vec3) -> Vec3 {
    mul(a, 1.0 / dot(a, a).sqrt())
}

/// The wall's bulge: `x = 10 + BULGE·y(10 − y)` for y in [0, 10], 0.45 out at y = 5.
const BULGE: f64 = 0.018;
/// The bore's radius.
const BORE: f64 = 2.0;
/// The room's height, and the tub's block.
const HIGH: f64 = 8.0;
const TUB_LO: Vec3 = [-2.0, -2.0, -3.0];
const TUB_HI: Vec3 = [14.0, 12.0, 8.0];
/// How far the bore's rod runs along its axis behind the wall and past it.
const BEHIND: f64 = 3.0;
const PAST: f64 = 7.0;

/// The wall's x at `y`.
pub(super) fn wall(y: Jet) -> Jet {
    (y * (-y + 10.0)) * BULGE + 10.0
}

fn wall_x(y: f64) -> f64 {
    wall(Jet::con(y)).v()
}

/// The room's plan: the parabola from (10, 0) to (10, 10) through (10.45, 5), a quadratic Bézier
/// with its apex at (10.9, 5), and a front and back that leave the parabola's ends square to it,
/// along `(−1, ±0.18)`, to the side x = 0. Its area is the trapezoid's 82 and the parabola's
/// segment, two thirds of 10 × 0.45: 85.
fn room_plan() -> Vec<Seg> {
    vec![
        Seg::Line {
            a: [0.0, 1.8],
            b: [10.0, 0.0],
        },
        Seg::Conic {
            a: [10.0, 0.0],
            apex: [10.9, 5.0],
            b: [10.0, 10.0],
            w: 1.0,
        },
        Seg::Line {
            a: [10.0, 10.0],
            b: [0.0, 8.2],
        },
        Seg::Line {
            a: [0.0, 8.2],
            b: [0.0, 1.8],
        },
    ]
}

/// The room's plan area.
const PLAN: f64 = 85.0;

fn room_solid() -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![room_plan()],
        },
        height: HIGH,
    }
}

/// A floor round of radius `r` along the foot of the bowed wall, the bore of radius 2 through it
/// about the axis along unit `k` through the wall's middle point (10.45, 5, 2.5). `e1` and `e2`
/// are unit vectors square to the axis, `e1` the one nearest straight down. Away from the bore the
/// ball's centre runs `r` above the floor and `r` in from the wall, square to it; where its contact
/// on the wall would fall in the bore's mouth it rides the rim, the curve where the bore's cylinder
/// meets the wall, its centre `r` above the floor and `r` from the rim's nearest point.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bowed {
    pub r: f64,
    pub k: Vec3,
    pub e1: Vec3,
    pub e2: Vec3,
    pub at: Vec3,
}

impl Bowed {
    pub(super) fn new(r: f64, axis: Vec3) -> Bowed {
        let k = unit(axis);
        let down = [0.0, 0.0, -1.0];
        let e1 = unit(sub(down, mul(k, dot(down, k))));
        Bowed {
            r,
            k,
            e1,
            e2: cross(k, e1),
            at: [wall_x(5.0), 5.0, 2.5],
        }
    }

    /// Where the ruling of the bore's cylinder through `a`, a point of the circle about `at` square
    /// to the axis, meets the wall: `t` along the axis from `a`, the root near 0 of
    /// `BULGE·k_y²·t² + (k_x − BULGE·k_y(10 − 2a_y))·t + a_x − wall(a_y) = 0`.
    fn hit(&self, a: P3) -> Jet {
        let (kx, ky) = (self.k[0], self.k[1]);
        let qa = BULGE * ky * ky;
        let qb = (a[1] * (2.0 * BULGE * ky)) + (kx - BULGE * ky * 10.0);
        let qc = a[0] - wall(a[1]);
        // −2c/(b + √(b² − 4ac)), b > 0: the root that stays near the wall, without cancellation.
        let root = (qb * qb - qc * (4.0 * qa)).sqrt();
        -(qc * 2.0) / (qb + root)
    }

    /// The point `ρ` from the axis at angle `phi` from `e1` toward `e2`, on the wall.
    fn on_wall(&self, rho: Jet, phi: Jet) -> P3 {
        let (s, c) = (phi.sin(), phi.cos());
        let a: P3 = [0, 1, 2].map(|i| (c * self.e1[i] + s * self.e2[i]) * rho + self.at[i]);
        let t = self.hit(a);
        [0, 1, 2].map(|i| a[i] + t * self.k[i])
    }

    /// The rim at `th`: the bore's cylinder at that angle, on the wall.
    pub(super) fn rim(&self, th: Jet) -> P3 {
        self.on_wall(Jet::con(BORE), th)
    }

    /// The angles at which the rim stands `r` above the floor, either side of its lowest point,
    /// and the wall's `y` there: the ball rides the rim between them.
    pub(super) fn span(&self) -> (f64, f64, f64, f64) {
        let z = |th: f64| self.rim(Jet::con(th))[2].v() - self.r;
        let a = swept::brent(z, -2.2, 0.0, 1e-15).expect("the rim rises past r behind");
        let b = swept::brent(z, 0.0, 2.2, 1e-15).expect("the rim rises past r ahead");
        let y = |th: f64| self.rim(Jet::con(th))[1].v();
        (a, b, y(a), y(b))
    }

    /// The ball's centre where it touches the wall at `y`, as jets in `y`: `r` in from the wall
    /// along its normal `(1, −x′)/√(1 + x′²)`, and `r` up.
    pub(super) fn wall_centre(&self, y: Jet) -> (P3, P3) {
        let x = wall(y);
        let s = x.prime();
        let n = (s * s + 1.0).sqrt();
        let p = [x, y, Jet::con(self.r)];
        let out = [n.recip(), -(s / n), Jet::con(0.0)];
        (
            [0, 1, 2].map(|i| p[i] - out[i] * self.r),
            [out[0], out[1], out[2]],
        )
    }

    /// The ball's centre where it rides the rim at `th`, as jets in `th`, and the rim's point. The
    /// centre `c = (X, Y, r)` lies `r` from the rim's point `Q` and on the plane square to the rim
    /// there, `(c − Q)·Q′ = 0`. With `δ = r − Q_z` and `g` the horizontal part of `Q′`, the
    /// horizontal part of `c − Q` is `α ĝ + β ĝ⊥`, `α = −δ Q′_z/|g|` and `β = √(r² − δ² − α²)`,
    /// `ĝ⊥` the unit square to `g` toward the room.
    pub(super) fn ride_centre(&self, th: Jet) -> (P3, P3) {
        let q = self.rim(th);
        let d = q.map(Jet::prime);
        let gn = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let (gx, gy) = (d[0] / gn, d[1] / gn);
        let delta = -q[2] + self.r;
        let alpha = -(delta * d[2] / gn);
        let beta = (-(delta * delta) - alpha * alpha + self.r * self.r).sqrt();
        let c = [
            q[0] + alpha * gx - beta * gy,
            q[1] + alpha * gy + beta * gx,
            Jet::con(self.r),
        ];
        (c, q)
    }

    /// The spine at `y` on the wall: the centre, its first two derivatives, and the unit
    /// directions to the floor and to the wall.
    pub(super) fn wall_spine(&self, y: f64) -> (Vec3, Vec3, Vec3, [Vec3; 2]) {
        let (c, out) = self.wall_centre(Jet::var(y));
        (pv(c), pd(c), pdd(c), [[0.0, 0.0, -1.0], pv(out)])
    }

    /// The spine at `th` along the rim: the centre, its first two derivatives, the unit directions
    /// to the floor and to the rim, and the rim's point.
    pub(super) fn ride_spine(&self, th: f64) -> (Vec3, Vec3, Vec3, [Vec3; 2], Vec3) {
        let (c, q) = self.ride_centre(Jet::var(th));
        let (c0, q0) = (pv(c), pv(q));
        (
            c0,
            pd(c),
            pdd(c),
            [[0.0, 0.0, -1.0], mul(sub(q0, c0), 1.0 / self.r)],
            q0,
        )
    }

    /// The section the round takes (or fills) where it rides the rim, and its first moment about
    /// the centre. The plane square to the spine is upright, and the wall's trace in it the upright
    /// line through the rim's point `Q`, `L = √(r² − δ²)` out from the centre along `h`, with
    /// `δ = r − Q_z`: so the section is the quadrilateral from the centre down to the floor's
    /// contact, out to the foot under `Q` and up to `Q`, less the ball's sector between its
    /// contacts, `acos(δ/r)`.
    pub(super) fn ride_section(&self, th: f64) -> (f64, Vec3) {
        let (c, _, _, _, q) = self.ride_spine(th);
        let r = self.r;
        let delta = r - q[2];
        let h = unit([q[0] - c[0], q[1] - c[1], 0.0]);
        let l = (r * r - delta * delta).sqrt();
        // Two triangles, centre–floor contact–foot and centre–foot–Q.
        let t1 = r * l / 2.0;
        let t2 = l * (r - delta) / 2.0;
        let sector = r * r * (delta / r).pacos() / 2.0;
        let area = t1 + t2 - sector;
        // Moments in (along h, up): the triangles' centroids, and the sector's
        // (r³/3)(sin a₁ − sin a₀, cos a₀ − cos a₁) from a₀ = −π/2 to a₁ = −asin(δ/r).
        let (s1, c1) = (-delta / r, l / r);
        let mu = t1 * l / 3.0 + t2 * 2.0 * l / 3.0 - r.ppowi(3) / 3.0 * (s1 + 1.0);
        let mv = t1 * (-2.0 * r / 3.0) + t2 * (-r - delta) / 3.0 - r.ppowi(3) / 3.0 * (0.0 - c1);
        (area, add(mul(h, mu), [0.0, 0.0, mv]))
    }

    /// What the round takes (or fills): the square section less the quarter disc along the wall,
    /// its moment `(r³/6)(n + down)`, and the ride's section along the rim; the tube formula over
    /// each piece. The room's front and back stand square to the wall at its ends, so they are the
    /// planes square to the spine there and cut nothing more.
    pub(super) fn swept_volume(&self) -> f64 {
        let (ta, tb, ya, yb) = self.span();
        let r = self.r;
        let area = r * r * (1.0 - FRAC_PI_4);
        let along = |y: f64| {
            let (_, d1, d2, [down, out]) = self.wall_spine(y);
            (d1, d2, area, mul(add(down, out), r.ppowi(3) / 6.0))
        };
        let ride = |th: f64| {
            let (_, d1, d2, _, _) = self.ride_spine(th);
            let (a, m) = self.ride_section(th);
            (d1, d2, a, m)
        };
        swept::tube_volume(along, 0.0, ya)
            + swept::tube_volume(ride, ta, tb)
            + swept::tube_volume(along, yb, 10.0)
    }

    /// The round's own area: the ball's arc between its contacts swept along each piece.
    pub(super) fn round_area(&self) -> f64 {
        let (ta, tb, ya, yb) = self.span();
        let along = |y: f64| {
            let (_, d1, d2, [a, b]) = self.wall_spine(y);
            (d1, d2, a, b)
        };
        let ride = |th: f64| {
            let (_, d1, d2, [a, b], _) = self.ride_spine(th);
            (d1, d2, a, b)
        };
        swept::round_area(self.r, along, 0.0, ya)
            + swept::round_area(self.r, ride, ta, tb)
            + swept::round_area(self.r, along, yb, 10.0)
    }

    /// The floor's strip between the wall and the floor's contact, by Green's theorem,
    /// `½∮(x dy − y dx)`: up the wall, across the back's plane to the contact, back along the
    /// contacts under the centres, and across the front's plane.
    pub(super) fn floor_taken(&self) -> f64 {
        let (ta, tb, ya, yb) = self.span();
        let green = |c: Vec3, d: Vec3| (c[0] * d[1] - c[1] * d[0]) / 2.0;
        let up = swept::integrate(
            |y| {
                let x = wall(Jet::var(y));
                (x.v() - y * x.0[1]) / 2.0
            },
            0.0,
            10.0,
        );
        let along = |y: f64| {
            let (c, d, ..) = self.wall_spine(y);
            green(c, d)
        };
        let ride = |th: f64| {
            let (c, d, ..) = self.ride_spine(th);
            green(c, d)
        };
        let contacts = swept::integrate(along, 0.0, ya)
            + swept::integrate(ride, ta, tb)
            + swept::integrate(along, yb, 10.0);
        let (first, last) = (self.wall_spine(0.0).0, self.wall_spine(10.0).0);
        let seg = |a: Vec3, b: Vec3| (a[0] * b[1] - a[1] * b[0]) / 2.0;
        up + seg([10.0, 10.0, 0.0], last) - contacts + seg(first, [10.0, 0.0, 0.0])
    }

    /// The wall's strip under the contact: `r` high along the wall's length away from the rim,
    /// and up to the rim, `∫ Q_z ds` along the wall, over the ride.
    pub(super) fn wall_taken(&self) -> f64 {
        let (ta, tb, ya, yb) = self.span();
        let ds = |y: f64| {
            let s = wall(Jet::var(y)).0[1];
            (1.0 + s * s).sqrt()
        };
        let plain = swept::integrate(ds, 0.0, ya) + swept::integrate(ds, yb, 10.0);
        let ride = swept::integrate(
            |th| {
                let q = self.rim(Jet::var(th));
                q[2].v() * ds(q[1].v()) * q[1].0[1]
            },
            ta,
            tb,
        );
        self.r * plain + ride
    }

    /// The axial position where the ruling `rho` from the axis at `phi` meets the wall, from `at`.
    fn wall_hit(&self, rho: f64, phi: f64) -> f64 {
        let (s, c) = phi.psin_cos();
        let a: P3 =
            [0, 1, 2].map(|i| Jet::con(self.at[i] + rho * (c * self.e1[i] + s * self.e2[i])));
        self.hit(a).v()
    }

    /// The axial position where the same ruling meets the plane x = 14.
    fn plane_hit(&self, rho: f64, phi: f64) -> f64 {
        let (s, c) = phi.psin_cos();
        let ax = self.at[0] + rho * (c * self.e1[0] + s * self.e2[0]);
        (TUB_HI[0] - ax) / self.k[0]
    }

    /// The bore's rod past the wall, to its end and to the plane x = 14: `∫∫ (end − t_wall) dA`
    /// over the disc square to the axis; its side the same over the circle; and the mouth it
    /// leaves in the wall, the disc carried along the axis onto it, `∫∫ dA/|k·n|`.
    pub(super) fn rod_measures(&self) -> RodMeasures {
        let disc = |f: &dyn Fn(f64, f64) -> f64| {
            swept::integrate2(|rho, phi| f(rho, phi) * rho, [0.0, BORE], [0.0, TAU])
        };
        let circle = |f: &dyn Fn(f64) -> f64| swept::integrate(|phi| f(phi) * BORE, 0.0, TAU);
        let mouth = disc(&|rho, phi| {
            let (s, c) = phi.psin_cos();
            let y = self.at[1]
                + rho * (c * self.e1[1] + s * self.e2[1])
                + self.wall_hit(rho, phi) * self.k[1];
            let slope = wall(Jet::var(y)).0[1];
            (1.0 + slope * slope).sqrt() / (self.k[0] - slope * self.k[1]).abs()
        });
        RodMeasures {
            past: disc(&|rho, phi| PAST - self.wall_hit(rho, phi)),
            past_side: circle(&|phi| PAST - self.wall_hit(BORE, phi)),
            within: disc(&|rho, phi| self.plane_hit(rho, phi) - self.wall_hit(rho, phi)),
            within_side: circle(&|phi| self.plane_hit(BORE, phi) - self.wall_hit(BORE, phi)),
            mouth,
        }
    }

    /// The rod of the bore, `BEHIND` back from `at` along the axis to `PAST` on.
    fn rod(&self) -> Primitive {
        rod(
            sub(self.at, mul(self.k, BEHIND)),
            add(self.at, mul(self.k, PAST)),
            BORE,
        )
    }

    /// The truth: the base, and the round's three pieces as sweeps of the ball between its
    /// contacts, taking from the room or filling the tub's air. Past the rim the ball's wedge
    /// reaches through the mouth into the rod, which the round leaves as it was: in the room it is
    /// solid, in the tub air.
    fn truth(&self, base: Shape, room: bool) -> swept::Truth {
        let (ta, tb, ya, yb) = self.span();
        let sweep = |spine: swept::Spine| swept::Sweep {
            spine,
            section: swept::Section::Round {
                radius: self.r,
                // The farthest point of a section is the foot, at most r√2 away.
                reach: self.r * std::f64::consts::SQRT_2 * 1.01,
            },
            fill: !room,
        };
        let along = |y: f64| {
            let (c, d, _, s) = self.wall_spine(y);
            (c, d, s)
        };
        let ride = |th: f64| {
            let (c, d, _, s, _) = self.ride_spine(th);
            (c, d, s)
        };
        let keep = Shape::bool(Op::Difference, self.rod(), room_solid());
        swept::Truth {
            base,
            sweeps: vec![
                sweep(swept::Spine::sample(along, 0.0, ya, 512, false)),
                sweep(swept::Spine::sample(ride, ta, tb, 512, false)),
                sweep(swept::Spine::sample(along, yb, 10.0, 512, false)),
            ],
            cut: if room { vec![] } else { vec![keep.clone()] },
            join: if room { vec![keep] } else { vec![] },
        }
    }
}

/// What [`Bowed::rod_measures`] finds.
#[derive(Clone, Copy, Debug)]
pub(super) struct RodMeasures {
    pub past: f64,
    pub past_side: f64,
    pub within: f64,
    pub within_side: f64,
    pub mouth: f64,
}

/// The room's own area: its floor and top, its front and back `√103.24` long, its side 6.4, and
/// the parabola's length, all 8 high.
fn room_area() -> f64 {
    let arc = swept::integrate(
        |y| {
            let s = wall(Jet::var(y)).0[1];
            (1.0 + s * s).sqrt()
        },
        0.0,
        10.0,
    );
    2.0 * PLAN + HIGH * (2.0 * 103.24f64.sqrt() + 6.4 + arc)
}

/// The bores the family draws: square to the wall, leaning sideways and down along
/// (0.8, 0.5, −0.15), and leaning straight down 8°.
pub(super) fn bore_axis(kind: u64) -> Vec3 {
    match kind {
        0 => [1.0, 0.0, 0.0],
        1 => [0.8, 0.5, -0.15],
        _ => {
            let (s, c) = 8f64.to_radians().psin_cos();
            [c, 0.0, -s]
        }
    }
}

/// The result's volume and area: the room with the bore's rod (the ball inside, taking from the
/// convex foot) or the tub, the block less that room (the ball outside, filling the concave
/// foot). Each loses the floor's and the wall's strips and the section at each end, where the
/// front and back faces meet the round, and gains the round's own face.
pub(super) fn bowed_result(b: &Bowed, room: bool) -> (f64, f64) {
    let m = b.rod_measures();
    let swept = b.swept_volume();
    let ends = 2.0 * b.r * b.r * (1.0 - FRAC_PI_4);
    let change = b.round_area() - b.floor_taken() - b.wall_taken() - ends;
    let disc = PI * BORE * BORE;
    let room_a = room_area();
    if room {
        let v = PLAN * HIGH + m.past;
        let a = room_a - m.mouth + m.past_side + disc;
        (v - swept, a + change)
    } else {
        let size: Vec3 = [0, 1, 2].map(|i| TUB_HI[i] - TUB_LO[i]);
        let block_v = size[0] * size[1] * size[2];
        let block_a = 2.0 * (size[0] * size[1] + size[1] * size[2] + size[0] * size[2]);
        let v = block_v - PLAN * HIGH - m.within;
        // The block's faces less the room's top, open there, and the bore's mouth in its side
        // x = 14, an ellipse `π·2²/k_x`; the room's other faces less its own mouth; the rod's side
        // between the wall and that side.
        let a = block_a - PLAN - disc / b.k[0] + (room_a - PLAN) - m.mouth + m.within_side;
        (v + swept, a + change)
    }
}

/// A floor round riding the rim of a bore through a wall bowed in plan but not turned. The room
/// stands 8 high on the floor z = 0; its wall toward +x is the parabola x = 10 + 0.018·y(10 − y)
/// stood upright, and its front and back leave the wall's ends square to it. A bore of radius 2
/// about the axis through the wall's middle point (10.45, 5, 2.5) runs out through the wall:
/// square to it, leaning sideways and down along (0.8, 0.5, −0.15), or leaning 8° down; its lowest
/// point lies about 0.5 above the floor. The room is united with the bore's rod, from 3 behind the
/// wall to 7 past it, and its foot along the wall rounded `r` (1, or 0.75 to 1.5): the ball inside
/// the solid rides the concave edge where the rod leaves the wall. Or the tub, the block
/// (−2, −2, −3)–(14, 12, 8) less that room, its concave foot along the wall rounded alike: the ball
/// outside the solid rides the convex rim where the bore leaves the wall, and the bore runs out
/// through the block's side x = 14. The two are complements: the tub's round fills what the room's
/// takes. The volume is the tube formula along the ball's centre, section by section, the
/// quadrilateral less the ball's sector where it rides the rim; the area the round's own face by
/// the canal surface's element, less the strips it takes from the floor and the wall. The room with
/// the rod is `fillets/rides-a-rod-root`, the tub with the bore `fillets/rides-a-hole-rim`; the
/// three bores are taken in turn.
pub(super) fn rides_a_hole_rim_in_a_bowed_wall(r: &mut Rng, room_side: bool) -> Drawn {
    let kind = r.turn(3) as u64;
    let rad = if r.next_u64().is_multiple_of(2) {
        1.0
    } else {
        r.range(0.75, 1.5)
    };
    let bowed = Bowed::new(rad, bore_axis(kind));
    let (volume, area) = bowed_result(&bowed, room_side);
    let with_rod = Shape::bool(Op::Union, room_solid(), bowed.rod());
    let base = if room_side {
        with_rod
    } else {
        Shape::bool(Op::Difference, axis_box(TUB_LO, TUB_HI), with_rod)
    };
    let truth = bowed.truth(base.clone(), room_side);
    // A point of the foot clear of the bore.
    let y = if r.next_u64().is_multiple_of(2) {
        r.range(0.5, 2.5)
    } else {
        r.range(7.5, 9.5)
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[wall_x(y), y, 0.0]],
            rad,
            vec![],
        ))]),
        truth: Some(truth),
        variant: Some(if room_side {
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

    fn near(what: &str, got: f64, want: f64, tol: f64) {
        assert!(
            (got - want).abs() <= tol * want.abs().max(1.0),
            "{what}: {got} against {want}"
        );
    }

    /// The jets' derivatives meet central differences along the rim.
    #[test]
    fn the_spines_derivatives_meet_differences() {
        for kind in 0..3 {
            let b = Bowed::new(1.0, bore_axis(kind));
            let (ta, tb, _, _) = b.span();
            let h = 1e-4;
            for th in [ta + 0.01, 0.1, tb - 0.01] {
                let (c, d1, d2, ..) = b.ride_spine(th);
                let (cm, ..) = b.ride_spine(th - h);
                let (cp, ..) = b.ride_spine(th + h);
                for i in 0..3 {
                    near("c'", (cp[i] - cm[i]) / (2.0 * h), d1[i], 1e-7);
                    near("c''", (cp[i] - 2.0 * c[i] + cm[i]) / (h * h), d2[i], 1e-5);
                }
            }
        }
    }

    /// The riding ball touches the floor and the rim, no nearer any other point of the rim; past
    /// the wall it lies inside the rod; and where the ride begins and ends its centre is the wall's
    /// own ball's.
    #[test]
    fn the_riding_ball_touches_the_rim_alone() {
        for (kind, rad) in [(0, 1.0), (1, 1.0), (2, 1.0), (1, 0.75), (1, 1.5), (0, 1.5)] {
            let b = Bowed::new(rad, bore_axis(kind));
            let (ta, tb, ya, yb) = b.span();
            let rim: Vec<Vec3> = (0..4000)
                .map(|i| pv(b.rim(Jet::con(-PI + TAU * i as f64 / 4000.0))))
                .collect();
            for i in 0..=40 {
                let th = ta + (tb - ta) * i as f64 / 40.0;
                let (c, _, _, _, q) = b.ride_spine(th);
                near("height", c[2], rad, 1e-14);
                let d = sub(q, c);
                near("to the rim", dot(d, d).sqrt(), rad, 1e-13);
                let least = rim
                    .iter()
                    .map(|&p| dot(sub(p, c), sub(p, c)).sqrt())
                    .fold(f64::MAX, f64::min);
                assert!(least > rad - 1e-12, "{kind} {th}: {least}");
                for j in 0..400 {
                    let (s, co) = (j as f64 * 0.7).psin_cos();
                    let (s2, c2) = (j as f64 * 0.13).psin_cos();
                    let p = add(c, mul([co * s2, s * s2, c2], 0.999 * rad));
                    if p[0] > wall_x(p[1]) {
                        let o = sub(p, b.at);
                        let off = sub(o, mul(b.k, dot(o, b.k)));
                        assert!(dot(off, off).sqrt() < BORE, "{kind} {th}: out of the rod");
                    }
                }
            }
            for (th, y) in [(ta, ya), (tb, yb)] {
                let (c, ..) = b.ride_spine(th);
                let (w, ..) = b.wall_spine(y);
                for i in 0..3 {
                    near("the ride's ends", c[i], w[i], 1e-12);
                }
            }
        }
    }

    /// Square to the wall, the ball under the bore's lowest point (10.45, 5, 0.5) has its centre
    /// at (10.45 − √(r² − (r − 0.5)²), 5, r): where the round meets the floor there.
    #[test]
    fn the_round_starts_in_closed_form_under_the_bores_lowest_point() {
        for rad in [0.75, 1.0, 1.5] {
            let (c, ..) = Bowed::new(rad, bore_axis(0)).ride_spine(0.0);
            let h = (rad * rad - (rad - 0.5) * (rad - 0.5)).sqrt();
            near("x", c[0], 10.45 - h, 1e-14);
            near("y", c[1], 5.0, 1e-14);
        }
        let (c, ..) = Bowed::new(1.0, bore_axis(0)).ride_spine(0.0);
        near("worked", c[0], 9.583_974_596, 1e-9);
    }

    /// The rod's measures square to the wall in closed form: past the wall
    /// `∫∫(17.45 − x(y)) dA = 28.072π` and its side `28.144π`; to x = 14, `14.272π` and `14.344π`.
    #[test]
    fn a_square_bores_rod_is_its_closed_form() {
        let m = Bowed::new(1.0, bore_axis(0)).rod_measures();
        near("past", m.past, 28.072 * PI, 1e-13);
        near("past side", m.past_side, 28.144 * PI, 1e-13);
        near("within", m.within, 14.272 * PI, 1e-13);
        near("within side", m.within_side, 14.344 * PI, 1e-13);
    }

    /// The results against an independent working, a script in the scratch notes mirrored here:
    /// the round's volume as the flux of (0, 0, z) through a triangulated mesh of its face (the
    /// floor, the wall and the end planes carry none) and its area the mesh's, both
    /// Richardson-extrapolated, its centres found by root-finding rather than in closed form; the
    /// floor's strip by the shoelace formula; the rod's volume by the divergence theorem with the
    /// field (x, 0, 0) and its mouth by integrating along y. Volumes agree to 1e-12 relative, areas to 3e-11, the
    /// mesh's own extrapolation error. And
    /// the complement: the tub holds the block less the room and rod within it, plus what the
    /// room's round takes.
    #[test]
    fn the_rides_keep_the_worked_volumes_and_areas() {
        let want = [
            (
                0,
                1.0,
                [
                    766.1832959275,
                    548.0118220930,
                    1741.1706826920,
                    1417.5251022448,
                ],
            ),
            (
                1,
                1.0,
                [
                    766.3777153787,
                    545.9111375374,
                    1732.3190904290,
                    1421.6429502723,
                ],
            ),
            (
                2,
                1.0,
                [
                    766.1955361220,
                    547.9077049177,
                    1740.7200284368,
                    1417.7359022116,
                ],
            ),
            (
                0,
                0.75,
                [
                    767.0110999144,
                    549.1597575431,
                    1740.3428787051,
                    1418.6730376948,
                ],
            ),
            (
                1,
                0.75,
                [
                    767.1757564989,
                    547.0241753236,
                    1731.5210493088,
                    1422.7559880584,
                ],
            ),
            (
                2,
                0.75,
                [
                    767.0180298527,
                    549.0485534993,
                    1739.8975347061,
                    1418.8767507933,
                ],
            ),
            (
                0,
                1.5,
                [
                    764.0269054444,
                    545.7454108393,
                    1743.3270731752,
                    1415.2586909911,
                ],
            ),
            (
                1,
                1.5,
                [
                    764.3328601190,
                    543.7335556196,
                    1734.3639456888,
                    1419.4653683545,
                ],
            ),
            (
                2,
                1.5,
                [
                    764.0472902407,
                    545.6512411977,
                    1742.8682743181,
                    1415.4794384917,
                ],
            ),
        ];
        for (kind, rad, [rv, ra, tv, ta]) in want {
            let b = Bowed::new(rad, bore_axis(kind));
            let (room_v, room_a) = bowed_result(&b, true);
            let (tub_v, tub_a) = bowed_result(&b, false);
            near("room volume", room_v, rv, 1e-12);
            near("room area", room_a, ra, 3e-11);
            near("tub volume", tub_v, tv, 1e-12);
            near("tub area", tub_a, ta, 3e-11);
            let m = b.rod_measures();
            let complement =
                16.0 * 14.0 * 11.0 - (PLAN * HIGH + m.within) + (PLAN * HIGH + m.past - room_v);
            near("complement", tub_v, complement, 1e-14);
        }
    }

    /// The truth takes (or fills) just past the ball's arc, and leaves the ball itself, the rod
    /// past the wall and the bore as they were.
    #[test]
    fn the_truth_holds_the_ball_and_not_the_spandrel() {
        for (kind, room) in [(0, true), (1, false), (2, true), (1, true)] {
            let b = Bowed::new(1.0, bore_axis(kind));
            let with_rod = Shape::bool(Op::Union, room_solid(), b.rod());
            let base = if room {
                with_rod
            } else {
                Shape::bool(Op::Difference, axis_box(TUB_LO, TUB_HI), with_rod)
            };
            let truth = b.truth(base, room);
            let (ta, tb, _, _) = b.span();
            let mut stations: Vec<(Vec3, [Vec3; 2])> = [1.0, 2.5, 8.0]
                .iter()
                .map(|&y| {
                    let (c, _, _, s) = b.wall_spine(y);
                    (c, s)
                })
                .collect();
            for u in [0.2, 0.5, 0.8] {
                let (c, _, _, s, _) = b.ride_spine(ta + (tb - ta) * u);
                stations.push((c, s));
            }
            for (c, [d1, d2]) in stations {
                let mid = unit(add(d1, d2));
                let ball = truth.contains(add(c, mul(mid, 0.98)));
                let past = truth.contains(add(c, mul(mid, 1.02)));
                assert_eq!((ball, past), (room, !room), "{kind} {room} {c:?}");
            }
            // Through the mouth, along the axis past the wall: the rod in the room, air in the tub.
            let p = add(b.at, mul(b.k, 0.8));
            assert_eq!(truth.contains(p), room);
        }
    }

    /// The cases draw quickly.
    #[test]
    fn the_family_draws_quickly() {
        let mut r = Rng::new(7);
        let start = std::time::Instant::now();
        for i in 0..4 {
            let (_, _, e) = rides_a_hole_rim_in_a_bowed_wall(&mut r, i % 2 == 0);
            assert!(e.result_volume.unwrap() > 700.0);
        }
        assert!(start.elapsed().as_secs_f64() < 4.0);
    }
}
