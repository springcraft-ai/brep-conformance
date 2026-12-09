//! The room of `crease_run` with its end wall leaning: a block with a box cut from it, its floor
//! z = 0, its side wall y = 0 and its end wall through the floor's line x = 0, z = 0, leaning back
//! (x = −z·tan 6°) or forward (x = z·tan 6°) over the floor. The first call rounds the two floor
//! edges at the corner, `r`: the corner's upright between the walls is sharp and concave like
//! them, so the two fills are trimmed against each other, their union. The second call rounds the
//! upright at `r′ < r`.
//!
//! The upright meets the floor rounds where they touch the walls: the end wall's round at the
//! height h = r(1 + s·sin 6°), s = +1 leaning forward and −1 back, the side wall's at r. At the
//! higher of the two the upright runs on, tangent to it, into the edge the higher round makes with
//! the other wall (the round's section in that wall's plane, tangent to the upright where the round
//! is tangent to the wall), and that edge into the crease where the two rounds meet, tangent again
//! where the lower round is tangent to the wall. So the named upright is one chain with them
//! ("Where the named chain itself runs on across an earlier fillet, the ball rolls along it
//! there"): the ball rolls down the upright, along the edge, and down the crease, until it dies
//! out where both rounds meet the floor flush. At the top the round runs on and is cut by the top
//! face continued.
//!
//! The rounds' axes both lie at the height r and cross square, so along the crease the centre
//! follows the plane ellipse where the two cylinders of radius r − r′ about them meet, as in the
//! upright room.

use super::ballpath::{self, Param, Path, Segment, Side, Surf, add, dot, mul};
use super::*;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI};

const SIDE: f64 = 20.0;
const TALL: f64 = 10.0;
/// The floor rounds' radius.
const R: f64 = 2.0;

/// The spandrel a ball of `r` leaves in a square corner.
fn spandrel(r: f64) -> f64 {
    r * r * (1.0 - FRAC_PI_4)
}

/// The room with its end wall leaning, and the corner's round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lean {
    /// +1 leaning forward over the floor, −1 back.
    pub s: f64,
    /// The angle it leans.
    pub th: f64,
    /// The corner round's radius.
    pub rr: f64,
}

#[cfg_attr(not(test), allow(dead_code))]
impl Lean {
    fn sin(&self) -> f64 {
        self.s * self.th.sin()
    }

    /// The end wall's normal into the room, and its direction up the wall, square to y.
    fn nl(&self) -> Vec3 {
        [self.th.cos(), 0.0, -self.sin()]
    }

    fn up(&self) -> Vec3 {
        [self.sin(), 0.0, self.th.cos()]
    }

    /// Where the end wall's round's axis stands from it, at the height r, and where the round
    /// touches the end wall.
    fn a(&self) -> f64 {
        R * (1.0 + self.sin()) / self.th.cos()
    }

    fn h(&self) -> f64 {
        R * (1.0 + self.sin())
    }

    fn rho(&self) -> f64 {
        R - self.rr
    }

    /// The end wall x = s·z·tan θ, the side wall y = 0 and the floor, each by its outward normal
    /// into the room.
    fn wall_l(&self) -> Surf {
        Surf::Plane {
            o: [0.0; 3],
            n: self.nl(),
        }
    }

    fn wall_y() -> Surf {
        Surf::Plane {
            o: [0.0; 3],
            n: [0.0, 1.0, 0.0],
        }
    }

    fn floor() -> Surf {
        Surf::Plane {
            o: [0.0; 3],
            n: [0.0, 0.0, 1.0],
        }
    }

    /// The side wall's floor round, along x, and the end wall's, along y.
    fn round_x() -> Surf {
        Surf::Cyl {
            o: [0.0, R, R],
            a: [1.0, 0.0, 0.0],
            r: R,
        }
    }

    fn round_y(&self) -> Surf {
        Surf::Cyl {
            o: [self.a(), 0.0, R],
            a: [0.0, 1.0, 0.0],
            r: R,
        }
    }

    /// Where the corner ball, rolling down the upright, first touches a floor round: the
    /// parameter `up·c` of its centre. Leaning forward it meets the end wall's round when its
    /// centre comes level, along the wall, with that round's axis; leaning back, the side wall's,
    /// when its centre comes down to the height r.
    fn turn_at(&self) -> f64 {
        if self.s > 0.0 {
            self.a()
        } else {
            (R + self.sin() * self.rr) / self.th.cos()
        }
    }

    /// Leaning back, the angle about the side wall's round at which the ball, rolling along the
    /// end wall and that round, touches the end wall's round too: where its contact with the end
    /// wall comes down to that round's, at h. There its centre stands r − r′ from that round's
    /// axis square to the wall, at the height r − (r − r′)·sin θ, so the angle is θ.
    fn psi0(&self) -> f64 {
        self.th
    }

    /// The path of centres: down the upright from above the top, along the edge, down the crease.
    /// Each piece names first the face whose contact runs on into the next piece's first: the
    /// side wall into the side wall's round, the end wall into the end wall's round, where they
    /// are tangent, so that the contacts' order runs on along the spine.
    pub(super) fn path(&self) -> Path {
        let (rr, a) = (self.rr, self.a());
        let up = self.up();
        let top = (TALL + 1.0 + self.sin() * rr) / self.th.cos();
        let down = Segment {
            a: Side::one(Self::wall_y()),
            sa: rr,
            b: Side::one(self.wall_l()),
            sb: rr,
            param: Param::Along(mul(up, -1.0)),
            t0: -top,
            t1: -self.turn_at(),
        };
        let edge = if self.s > 0.0 {
            Segment {
                a: Side::one(Self::wall_y()),
                sa: rr,
                b: Side::one(self.round_y()),
                sb: -rr,
                param: Param::Turn {
                    o: [a, 0.0, R],
                    a: [0.0, -1.0, 0.0],
                    x: [-1.0, 0.0, 0.0],
                },
                t0: -self.th,
                t1: 0.0,
            }
        } else {
            Segment {
                a: Side::one(Self::round_x()),
                sa: -rr,
                b: Side::one(self.wall_l()),
                sb: rr,
                param: Param::Turn {
                    o: [0.0, R, R],
                    a: [1.0, 0.0, 0.0],
                    x: [0.0, -1.0, 0.0],
                },
                t0: 0.0,
                t1: self.psi0(),
            }
        };
        let start = if self.s > 0.0 {
            0.0
        } else {
            let p = self.psi0();
            (p.sin()).atan2(std::f64::consts::SQRT_2 * p.cos())
        };
        let crease = Segment {
            a: Side::one(Self::round_x()),
            sa: -rr,
            b: Side::one(self.round_y()),
            sb: -rr,
            param: Param::Turn {
                o: [a, R, R],
                a: [FRAC_1_SQRT_2, -FRAC_1_SQRT_2, 0.0],
                x: [-FRAC_1_SQRT_2, -FRAC_1_SQRT_2, 0.0],
            },
            t0: start,
            t1: FRAC_PI_2,
        };
        let c0 = add([rr * self.th.cos(), rr, -self.sin() * rr], mul(up, top));
        Path::build(&[down, edge, crease], c0)
    }

    /// Whether `p` lies in the side wall's floor fill, or the end wall's.
    fn in_fx(p: Vec3) -> bool {
        p[1] < R && p[2] < R && (p[1] - R).powi(2) + (p[2] - R).powi(2) > R * R
    }

    fn in_fy(&self, p: Vec3) -> bool {
        let (dx, dz) = (p[0] - self.a(), p[2] - R);
        let up = self.up();
        dx < 0.0 && dx * up[0] + dz * up[2] < 0.0 && dx * dx + dz * dz > R * R
    }

    /// Whether `p` lies in the room's hollow as the first call left it, near the corner.
    fn hollow(&self, p: Vec3) -> bool {
        dot(p, self.nl()) > 0.0 && p[1] > 0.0 && p[2] > 0.0 && !Self::in_fx(p) && !self.in_fy(p)
    }

    /// Along the ray `o + λu` from a centre in the hollow, where it leaves the hollow.
    fn cast(&self, o: Vec3, u: Vec3) -> (f64, u32) {
        let surfs = [
            self.wall_l(),
            Self::wall_y(),
            Self::floor(),
            Self::round_x(),
            self.round_y(),
        ];
        ballpath::first_exit(o, u, 0.0, &surfs, &|p| self.hollow(p))
    }

    /// The end wall's round's section, square to y: the spandrel of the wedge of angle
    /// π/2 − s·θ, the kite r²·cot(α/2) less the sector r²(π − α)/2.
    fn fy_section(&self) -> f64 {
        let alpha = FRAC_PI_2 - self.s * self.th;
        R * R / (alpha / 2.0).tan() - R * R * (PI - alpha) / 2.0
    }

    /// The widths at the height z of the side wall's floor fill, in y, and of the end wall's, in
    /// x.
    fn wx(z: f64) -> f64 {
        if z >= R {
            0.0
        } else {
            R - (R * R - (R - z) * (R - z)).sqrt()
        }
    }

    fn wy(&self, z: f64) -> f64 {
        if z >= self.h() {
            0.0
        } else {
            self.a() - (R * R - (z - R) * (z - R)).sqrt() - self.s * z * self.th.tan()
        }
    }

    /// The room before the calls: volume and area. The box cut from the block is the wedge
    /// x ≥ s·z·tan θ over y, z ∈ [0, 20] × [0, 10].
    pub(super) fn room_measures(&self) -> (f64, f64) {
        let tn = self.s * self.th.tan();
        let v = 24.0 * 24.0 * 14.0 - SIDE * (SIDE * TALL - tn * TALL * TALL / 2.0);
        // The block's top, x = 20 and y = 20 faces lose what the cut reaches; the cut's floor,
        // side wall and end wall come in.
        let a = 2496.0
            - SIDE * (SIDE - TALL * tn)
            - SIDE * TALL
            - (SIDE * TALL - tn * TALL * TALL / 2.0)
            + SIDE * SIDE
            + (SIDE * TALL - tn * TALL * TALL / 2.0)
            + SIDE * TALL / self.th.cos();
        (v, a)
    }

    /// What the first call fills, and the change in area: each fill's prism, the side wall's run
    /// out to the leaning end wall, less their overlap, the integral over heights of the two
    /// widths' product.
    pub(super) fn first(&self) -> (f64, f64) {
        let tn = self.s * self.th.tan();
        let mz = R * R * R * (5.0 / 6.0 - FRAC_PI_4);
        // The overlap at the height z = r − r·sin ψ, where the side wall's fill is r − r·cos ψ
        // wide, up to the lower of r and h, ψ = θ leaning back.
        let low = if self.s < 0.0 { self.th } else { 0.0 };
        let overlap = ballpath::adaptive(
            &|p| {
                let z = R - R * p.sin();
                (R - R * p.cos()) * self.wy(z) * R * p.cos()
            },
            low,
            FRAC_PI_2,
            1e-15,
        );
        let v = self.fy_section() * SIDE + SIDE * spandrel(R) - tn * mz - overlap;
        let [floor, side, end, rx, ry] = self.first_faces();
        let area = -floor - side - end + spandrel(R) + self.fy_section() + rx + ry;
        (v, area)
    }

    /// The first call's faces: what the floor, the side wall and the end wall lose, and the two
    /// rounds' areas. The floor loses the strips r and a wide; the side wall the strip below r,
    /// out to the end wall, and leaning forward the end wall's fill's section above r; the end
    /// wall the strip up to h, and leaning back the side wall's fill's section above h. The side
    /// wall's round runs from the crease, or above h from the end wall, out to x = 20; the end
    /// wall's from the crease, or above r from the side wall, out to y = 20.
    pub(super) fn first_faces(&self) -> [f64; 5] {
        let tn = self.s * self.th.tan();
        let (a, h, cs) = (self.a(), self.h(), self.th.cos());
        let floor = SIDE * R + SIDE * a - R * a;
        let mut side = SIDE * R - tn * R * R / 2.0;
        let mut end = SIDE * h / cs;
        if self.s > 0.0 {
            side += ballpath::adaptive(&|z| self.wy(z), R, h, 1e-15);
        } else {
            end += ballpath::adaptive(&Self::wx, h, R, 1e-15) / cs;
        }
        let width = |p: f64| {
            let z = R - R * p.sin();
            let left = if z <= h { a - R * p.cos() } else { tn * z };
            SIDE - left
        };
        // Leaning back the edge turns at h, at ψ = θ.
        let knot = if self.s < 0.0 { self.th } else { 0.0 };
        let rx = R
            * (ballpath::adaptive(&width, 0.0, knot, 1e-15)
                + ballpath::adaptive(&width, knot, FRAC_PI_2, 1e-15));
        let ry = R * (SIDE * (FRAC_PI_2 + self.s * self.th) - R * (FRAC_PI_2 - 1.0));
        [floor, side, end, rx, ry]
    }

    /// What the second call fills, and the change in area. Down the upright the fill is a prism
    /// of the spandrel's section, from the plane square to the upright where the ball first
    /// touches a floor round to the top, cut aslant: its volume the section times the length up
    /// the upright at the section's centroid, its round likewise. Along the edge and the crease,
    /// by the tube formula and the canal surface's element. The faces lose the strips the ball
    /// covers, and the top gains the prism's section, cut aslant.
    pub(super) fn second(&self) -> (f64, f64) {
        let (rr, cs) = (self.rr, self.th.cos());
        let up = self.up();
        let tau = self.turn_at();
        let cz = -self.sin() * rr + tau * cs;
        let bar = rr * (5.0 / 6.0 - FRAC_PI_4) / (1.0 - FRAC_PI_4);
        // The centroid's height on the square plane through the turn: the corner there, then
        // in along the end wall's normal and the side wall's.
        let centroid = tau * up[2] + bar * self.nl()[2];
        let straight = spandrel(rr) * (TALL - centroid) / cs - self.sliver();
        let round_straight = rr * (FRAC_PI_2 * (TALL - cz) - rr * self.sin()) / cs;
        let path = self.path();
        let rest = Path::new(path.pieces[1..].to_vec(), path.at(1, path.pieces[1].t0).c);
        let v = straight + ballpath::volume(&rest, rr, &|o, u| self.cast(o, u), 1e-12);
        let round = round_straight + ballpath::round_area(&rest, rr, 1e-13);
        let [side, end, along_x, along_y] = self.strips();
        let a = round - side - end - along_x - along_y + spandrel(rr) / cs;
        (v, a)
    }

    /// Leaning back, what of the prism down the upright the side wall's floor fill already holds:
    /// where the prism's square section through the turn, tilted up toward the end wall, dips
    /// below r beside the side wall, the sliver the fill stands out there, w_x(z) wide. At the
    /// distance x from the end wall in the section, the section's corner at the height z₀(x)
    /// and the spandrel ℓ(x) wide there: ∫ dx ∫ min(ℓ(x), w_x(z)) dz / cos θ over z from z₀(x)
    /// to r, the inner integral in closed form, w_x falling with z.
    pub(super) fn sliver(&self) -> f64 {
        if self.s > 0.0 {
            return 0.0;
        }
        let (rr, sn, cs) = (self.rr, self.th.sin(), self.th.cos());
        let corner = self.turn_at() * cs;
        // ∫ w_x over z from r − u up to r: with w_x = r − √(r² − v²), v = r − z.
        let g = |u: f64| R * u - (u * (R * R - u * u).sqrt() + R * R * (u / R).asin()) / 2.0;
        let inner = |x: f64| {
            let z0 = corner + x * sn;
            if z0 >= R {
                return 0.0;
            }
            let l = rr - (rr * rr - (rr - x) * (rr - x)).max(0.0).sqrt();
            // Below z* the fill is wider than the spandrel.
            let zs = R - (R * R - (R - l) * (R - l)).max(0.0).sqrt();
            if zs <= z0 {
                g(R - z0)
            } else {
                l * (zs - z0) + g(R - zs)
            }
        };
        // The spandrel narrows to its cusp at x = r′, where z₀ comes to r; split where z*
        // passes z₀.
        let turn = crate::swept::brent(
            |x| {
                let l = rr - (rr * rr - (rr - x) * (rr - x)).max(0.0).sqrt();
                R - (R * R - (R - l) * (R - l)).max(0.0).sqrt() - (corner + x * sn)
            },
            0.0,
            rr * (1.0 - 1e-12),
            1e-16,
        )
        .unwrap_or(0.0);
        (ballpath::adaptive(&inner, 0.0, turn, 1e-16) + ballpath::adaptive(&inner, turn, rr, 1e-16))
            / cs
    }

    /// The strips the corner ball covers: on the side wall, the end wall, and the side wall's
    /// and the end wall's floor rounds.
    pub(super) fn strips(&self) -> [f64; 4] {
        let (rr, rho, cs, sn) = (self.rr, self.rho(), self.th.cos(), self.th.sin());
        let h = self.h();
        if self.s > 0.0 {
            // On the side wall: between the upright and the ball's contact, from the top down to
            // the line square to them through the end round's contact, then the annular sector
            // between that round and the ball's centres, θ wide.
            let p_z = R + rho * sn;
            let side = rr * (TALL - (h + p_z) / 2.0) / cs + self.th * (R * R - rho * rho) / 2.0;
            let end = rr * (TALL - h) / cs;
            let [x, y] = self.round_strips();
            [side, end, x, y]
        } else {
            let side = rr * (TALL - R) / cs;
            // On the end wall, in y and z: from the top down to the side round's section, a
            // circle of r about (r, r), and the line z = h, to the ball's contact, the line
            // y = r′ and then the circle of r − r′ about (r, r − r′·sin θ).
            let low = R - rr * sn;
            let width = |z: f64| {
                let left = if z >= R {
                    0.0
                } else {
                    R - (R * R - (z - R) * (z - R)).sqrt()
                };
                let right = if z >= low {
                    rr
                } else {
                    R - (rho * rho - (z - low) * (z - low)).max(0.0).sqrt()
                };
                right - left
            };
            let end = (ballpath::adaptive(&width, h, low, 1e-15)
                + ballpath::adaptive(&width, low, R, 1e-15)
                + rr * (TALL - R))
                / cs;
            let [x, y] = self.round_strips();
            [side, end, x, y]
        }
    }

    /// The strips the corner ball covers on the floor rounds, unrolled: at each angle about a
    /// round's axis, from the face's edge there, the crease or a wall, to the contact, which
    /// stands at the centre's place along the axis. On the side wall's round at the angle ψ from
    /// the side wall, the edge is the crease x = a − r·cos ψ where the end wall's fill reaches,
    /// below h, and the end wall above; on the end wall's round, the crease below r and the side
    /// wall above.
    pub(super) fn round_strips(&self) -> [f64; 2] {
        let (rr, rho, a, h) = (self.rr, self.rho(), self.a(), self.h());
        let (sn, cs) = (self.th.sin(), self.th.cos());
        let tn = self.s * self.th.tan();
        let xb = |p: f64| {
            let z = R - R * p.sin();
            if z <= h { a - R * p.cos() } else { tn * z }
        };
        let yb = |p: f64| if p >= 0.0 { R - R * p.cos() } else { 0.0 };
        let start = if self.s > 0.0 { 0.0 } else { self.psi0() };
        // Leaning back, the side wall's round's edge turns from the end wall to the crease at h,
        // at ψ = θ.
        let crease_x = if self.s < 0.0 && start < self.th {
            ballpath::adaptive(&|p| a - rho * p.cos() - xb(p), start, self.th, 1e-15)
                + ballpath::adaptive(&|p| a - rho * p.cos() - xb(p), self.th, FRAC_PI_2, 1e-15)
        } else {
            ballpath::adaptive(&|p| a - rho * p.cos() - xb(p), start, FRAC_PI_2, 1e-15)
        };
        let crease_y = ballpath::adaptive(&|p| R - rho * p.cos() - yb(p), start, FRAC_PI_2, 1e-15);
        if self.s > 0.0 {
            // Along the edge the ball touches the end wall's round over θ, its centre r′ from
            // the side wall.
            let edge = ballpath::adaptive(&|p| rr - yb(p), -self.th, 0.0, 1e-15);
            [R * crease_x, R * (crease_y + edge)]
        } else {
            // Along the edge the ball touches the side wall's round, its centre r′ from the end
            // wall.
            let edge = ballpath::adaptive(
                &|p| {
                    let z = R - rho * p.sin();
                    (rr + self.s * z * sn) / cs - xb(p)
                },
                0.0,
                start.min(self.th),
                1e-15,
            ) + ballpath::adaptive(
                &|p| {
                    let z = R - rho * p.sin();
                    (rr + self.s * z * sn) / cs - xb(p)
                },
                start.min(self.th),
                start,
                1e-15,
            );
            [R * (crease_x + edge), R * crease_y]
        }
    }

    /// The result's volume and area.
    pub(super) fn measures(&self) -> (f64, f64) {
        let (v0, a0) = self.room_measures();
        let (v1, a1) = self.first();
        let (v2, a2) = self.second();
        (v0 + v1 + v2, a0 + a1 + a2)
    }

    /// The room: the block less the wedge cut from it.
    pub(super) fn room(&self) -> Shape {
        let up = self.up();
        let wedge = Shape::bool(
            Op::Intersection,
            Primitive::Box {
                frame: Frame {
                    origin: mul(up, -10.0),
                    x: self.nl(),
                    y: [0.0, 1.0, 0.0],
                    z: up,
                },
                size: [60.0, 60.0, 60.0],
            },
            axis_box([-10.0, 0.0, 0.0], [SIDE + 4.0, SIDE + 4.0, TALL + 4.0]),
        );
        Shape::bool(
            Op::Difference,
            axis_box([-4.0, -4.0, -4.0], [SIDE, SIDE, TALL]),
            wedge,
        )
    }

    /// The suite's membership: the room, the two floor fills and the corner's, all filled in,
    /// and nothing past the block's top or far sides, where the fills run on.
    pub(super) fn truth(&self) -> crate::swept::Truth {
        let straight = |a: Surf, b: Surf, along: Vec3, start: Vec3| {
            Path::new(
                vec![ballpath::Piece {
                    a,
                    sa: R,
                    b,
                    sb: R,
                    param: Param::Along(along),
                    t0: -1.0,
                    t1: SIDE + 1.0,
                }],
                start,
            )
        };
        let along_x = straight(Self::wall_y(), Self::floor(), [1.0, 0.0, 0.0], [-1.0, R, R]);
        let along_y = straight(
            self.wall_l(),
            Self::floor(),
            [0.0, 1.0, 0.0],
            [self.a(), -1.0, R],
        );
        let sweep = |p: &Path, r: f64| crate::swept::Sweep {
            spine: p.spine(64, false),
            section: crate::swept::Section::Round {
                radius: r,
                reach: r * 2.5,
            },
            fill: true,
        };
        let corner = self.path();
        crate::swept::Truth {
            base: self.room(),
            sweeps: vec![
                sweep(&along_x, R),
                sweep(&along_y, R),
                sweep(&corner, self.rr),
            ],
            cut: vec![
                axis_box([-10.0, -10.0, TALL], [30.0, 30.0, TALL + 5.0]).into(),
                axis_box([SIDE, -10.0, -10.0], [SIDE + 5.0, 30.0, TALL + 5.0]).into(),
                axis_box([-10.0, SIDE, -10.0], [30.0, SIDE + 5.0, TALL + 5.0]).into(),
            ],
            join: vec![],
        }
    }

    /// A point on the upright, `z` high.
    fn upright_at(&self, z: f64) -> Vec3 {
        [self.s * z * self.th.tan(), 0.0, z]
    }
}

/// The cases drawn: leaning forward and back, at r′ = 1 and 1.5.
const LEANS: [(f64, f64); 4] = [(1.0, 1.0), (1.0, 1.5), (-1.0, 1.0), (-1.0, 1.5)];

fn lean(k: usize) -> Lean {
    Lean {
        s: LEANS[k].0,
        th: 6f64.to_radians(),
        rr: LEANS[k].1,
    }
}

/// `fillets/down-the-crease-of-two-earlier-rounds`, the room with its end wall leaning 6° forward
/// or back: its floor edges at the corner rounded, then its upright, which runs on along the
/// edge the higher floor round makes with the other wall and down the crease. Exact.
pub(super) fn down_the_crease_leaning(r: &mut Rng) -> Drawn {
    let k = (r.next_u64() % LEANS.len() as u64) as usize;
    let c = lean(k);
    let [v, a] = LEAN_FIGURES[k];
    let base = c.room();
    let at = r.range(4.0, 16.0);
    let exact = Exact {
        result_volume: Some(v),
        result_area: Some(a),
        chain: Some(vec![
            Step::Act(rolling::blend(
                Act::Fillet,
                vec![[at, 0.0, 0.0], [0.0, at, 0.0]],
                R,
                vec![],
            )),
            Step::Act(rolling::blend(
                Act::Fillet,
                vec![c.upright_at(r.range(4.0, 8.0))],
                c.rr,
                vec![],
            )),
        ]),
        truth: Some(c.truth()),
        variant: Some("fillets/down-the-crease-of-two-earlier-rounds"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The results, volume then area, in the order of `LEANS`: from `Lean::measures`, checked in the
/// tests by a second method for each part.
const LEAN_FIGURES: [[f64; 2]; 4] = [
    [4209.148272674289, 2476.530330548887],
    [4211.6626361207955, 2474.605085414329],
    [3990.8617922880176, 2442.565555109337],
    [3993.3764685508063, 2440.639864514525],
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::ballpath::{norm, sub};
    use crate::swept::mesh_area;

    /// The area of the result's face on the patch `at(u, v)`, u in [0, w], v in [0, h], with the
    /// element `element` and the outward normal `n(u, v)`: where the suite's membership holds a
    /// hair inside and not a hair outside, by rows, each sampled and bisected where that changes.
    fn patch(
        t: &crate::swept::Truth,
        at: &dyn Fn(f64, f64) -> Vec3,
        n: &dyn Fn(f64, f64) -> Vec3,
        element: f64,
        [w, h]: [f64; 2],
    ) -> f64 {
        let cols = 200;
        let on = |u: f64, v: f64| {
            let (p, d) = (at(u, v), mul(n(u, v), 1e-9));
            t.contains(sub(p, d)) && !t.contains(add(p, d))
        };
        // The length of the face along the row at v.
        let row = |v: f64| {
            let mut length = 0.0;
            let mut last = on(0.0, v);
            let mut from = last.then_some(0.0);
            for i in 1..=cols {
                let (mut lo, mut hi) =
                    ((i - 1) as f64 / cols as f64 * w, i as f64 / cols as f64 * w);
                let now = on(hi, v);
                if now != last {
                    for _ in 0..50 {
                        let mid = 0.5 * (lo + hi);
                        if on(mid, v) == last {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let cut = 0.5 * (lo + hi);
                    if now {
                        from = Some(cut);
                    } else if let Some(f) = from.take() {
                        length += cut - f;
                    }
                    last = now;
                }
            }
            if let Some(f) = from {
                length += w - f;
            }
            length
        };
        // Across rows by the trapezoid rule, halved where the length changes much, so that a
        // jump, where an edge runs along the rows, is found to a hair.
        fn across(row: &dyn Fn(f64) -> f64, a: f64, b: f64, la: f64, lb: f64, depth: u32) -> f64 {
            if depth == 0 || (la - lb).abs() < 1e-3 {
                return (b - a) * (la + lb) / 2.0;
            }
            let m = 0.5 * (a + b);
            let lm = row(m);
            across(row, a, m, la, lm, depth - 1) + across(row, m, b, lm, lb, depth - 1)
        }
        let rows = 200;
        let mut area = 0.0;
        let mut last = row(0.0);
        for j in 1..=rows {
            let (a, b) = ((j - 1) as f64 / rows as f64 * h, j as f64 / rows as f64 * h);
            let next = row(b);
            area += across(&row, a, b, last, next, 40);
            last = next;
        }
        area * element
    }

    /// The point on three planes `n·p = b`, by Cramer's rule.
    fn meet(n: [Vec3; 3], b: Vec3) -> Option<Vec3> {
        let det = dot(n[0], ballpath::cross(n[1], n[2]));
        if det.abs() < 1e-14 {
            return None;
        }
        let p = add(
            add(
                mul(ballpath::cross(n[1], n[2]), b[0]),
                mul(ballpath::cross(n[2], n[0]), b[1]),
            ),
            mul(ballpath::cross(n[0], n[1]), b[2]),
        );
        Some(mul(p, 1.0 / det))
    }

    fn plane(t: &crate::swept::Truth, o: Vec3, e1: Vec3, e2: Vec3, size: [f64; 2], n: Vec3) -> f64 {
        patch(
            t,
            &|u, v| add(add(o, mul(e1, u)), mul(e2, v)),
            &|_, _| n,
            1.0,
            size,
        )
    }

    /// Every face measured on the suite's own membership against its closed form, the floor
    /// rounds' areas less the corner ball's strips included, and the result's area put together
    /// from those closed forms and the corner's round.
    #[test]
    fn the_area_is_the_sum_of_its_faces_measured_one_by_one() {
        for k in 0..LEANS.len() {
            let c = lean(k);
            let t = c.truth();
            let (tn, cs) = (c.s * c.th.tan(), c.th.cos());
            let [floor, side, end, rx, ry] = c.first_faces();
            let [side2, end2, x2, y2] = c.strips();
            let (ex, ey, ez) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
            let a = c.a();
            // The end wall's own faces the far side's and the top's windows hold, 2 thick past
            // x = 0 and out to the leaning face.
            let wall_end = 2.0 * TALL + tn * TALL * TALL / 2.0;
            let wall_top = SIDE * (2.0 + tn * TALL);
            let faces: Vec<(&str, f64, f64)> = vec![
                (
                    "floor",
                    plane(&t, [-2.0, 0.0, 0.0], ex, ey, [22.0, SIDE], ez),
                    SIDE * SIDE - floor,
                ),
                (
                    "side wall",
                    plane(&t, [-2.0, 0.0, 0.0], ex, ez, [22.0, TALL], ey),
                    SIDE * TALL - tn * TALL * TALL / 2.0 - side - side2,
                ),
                (
                    "end wall",
                    plane(&t, [0.0; 3], ey, c.up(), [SIDE, TALL / cs], c.nl()),
                    SIDE * TALL / cs - end - end2,
                ),
                (
                    "x = 20",
                    plane(&t, [SIDE, 0.0, 0.0], ey, ez, [SIDE, TALL], ex),
                    spandrel(R),
                ),
                (
                    "y = 20",
                    plane(&t, [-2.0, SIDE, 0.0], ex, ez, [22.0, TALL], ey),
                    c.fy_section() + wall_end,
                ),
                (
                    "top",
                    plane(&t, [-2.0, 0.0, TALL], ex, ey, [22.0, SIDE], ez),
                    spandrel(c.rr) / cs + wall_top,
                ),
                (
                    "side round",
                    patch(
                        &t,
                        &|x, p| [x - 1.0, R - R * p.cos(), R - R * p.sin()],
                        &|_, p| [0.0, p.cos(), p.sin()],
                        R,
                        [22.0, FRAC_PI_2],
                    ),
                    rx - x2,
                ),
                (
                    "end round",
                    patch(
                        &t,
                        &|y, p| {
                            let p = p - 0.2;
                            [a - R * p.cos(), y - 1.0, R - R * p.sin()]
                        },
                        &|_, p| [(p - 0.2).cos(), 0.0, (p - 0.2).sin()],
                        R,
                        [22.0, FRAC_PI_2 + 0.2],
                    ),
                    ry - y2,
                ),
            ];
            let mut flat = 0.0;
            let mut off = Vec::new();
            for (name, got, want) in faces {
                eprintln!("{k} {name}: {got:.6} against {want:.6}");
                if (got - want).abs() >= 5e-3 {
                    off.push(format!("{k} {name}: {got} against {want}"));
                }
                flat += want;
            }
            assert!(off.is_empty(), "{off:?}");
            // The corner's round: down the upright in closed form, then the engine's.
            let (_, a0) = c.room_measures();
            let (_, a2) = c.second();
            let round = a2 + side2 + end2 + x2 + y2 - spandrel(c.rr) / cs;
            // The faces the windows leave out keep their area: the room's, less those the
            // windows hold, the floor 20 by 20, the walls and nothing on the far sides and top.
            let held = SIDE * SIDE
                + (SIDE * TALL - tn * TALL * TALL / 2.0)
                + SIDE * TALL / cs
                + wall_end
                + wall_top;
            let want = a0 - held + flat + round;
            let (_, got) = c.measures();
            assert!((got - want).abs() < 1e-9, "{k}: {got} against {want}");
        }
    }

    /// The room's measures against the same room drawn as an upright block less a wedge: its
    /// volume by slices of constant height, its area face by face as the wedge's prism.
    #[test]
    fn the_room_is_the_block_less_the_wedge() {
        for k in [0, 2] {
            let c = lean(k);
            let (v, a) = c.room_measures();
            let tn = c.s * c.th.tan();
            let wedge = ballpath::adaptive(&|z| SIDE * (SIDE - tn * z), 0.0, TALL, 1e-14);
            assert!((v - (8064.0 - wedge)).abs() < 1e-10, "{v}");
            // The wedge's faces in the block: floor, side wall, end wall; the block's lost: top,
            // x = 20, y = 20.
            let trapezoid = SIDE * TALL - tn * TALL * TALL / 2.0;
            let want = 2496.0 + SIDE * SIDE + trapezoid + SIDE * TALL / c.th.cos()
                - SIDE * (SIDE - tn * TALL)
                - SIDE * TALL
                - trapezoid;
            assert!((a - want).abs() < 1e-10, "{a} against {want}");
        }
    }

    /// The first call's fill by slices of constant height: at each the side wall's fill w_x
    /// wide run out to the end wall, the end wall's w_y wide run along, less their overlap;
    /// against the prisms.
    #[test]
    fn the_floor_fills_agree_by_slices() {
        for k in [0, 2] {
            let c = lean(k);
            let tn = c.s * c.th.tan();
            let slice = |z: f64| {
                let (wx, wy) = (Lean::wx(z), c.wy(z));
                wx * (SIDE - tn * z) + wy * SIDE - wx * wy
            };
            // Split where the widths end and at the sides' tangency, sinh-free: the sides at the
            // floor go as √z, so substitute z = u².
            let top = R.max(c.h());
            let knots = [0.0, R.min(c.h()).sqrt(), top.sqrt()];
            let mut sliced = 0.0;
            for w in knots.windows(2) {
                sliced += ballpath::adaptive(&|u| slice(u * u) * 2.0 * u, w[0], w[1], 1e-15);
            }
            let (v, _) = c.first();
            eprintln!("{k}: {v:.12} by slices {sliced:.12}");
            assert!((v - sliced).abs() < 1e-10, "{k}: {v} against {sliced}");
        }
    }

    /// The corner's fill again, the whole path by the tube formula, each ray stopped at the top:
    /// against the prism down the upright in closed form and the engine along the rest. Its
    /// round against a mesh.
    #[test]
    fn the_corner_fill_agrees_with_one_sweep_cut_at_the_top() {
        for k in 0..LEANS.len() {
            let c = lean(k);
            let path = c.path();
            // Each ray keeps what lies between the ball and the hollow's wall, below the top.
            let cast = |o: Vec3, u: Vec3| -> ballpath::Span {
                let (l, id) = c.cast(o, u);
                let cross = if u[2] == 0.0 {
                    f64::INFINITY
                } else {
                    (TALL - o[2]) / u[2]
                };
                let (mut lo, mut hi, mut kind) = (c.rr, l, id);
                if o[2] > TALL {
                    if u[2] >= 0.0 {
                        return (0.0, 0.0, 30, 0.0, 0.0);
                    }
                    if cross > lo {
                        lo = cross;
                        kind += 10;
                    }
                }
                if o[2] < TALL && cross > 0.0 && cross < hi {
                    hi = cross;
                    kind += 20;
                }
                (lo, hi, kind, 0.0, 0.0)
            };
            // Knots where the top meets the section's corner and its centre.
            let knots = [-TALL / c.th.cos(), -(TALL + c.sin() * c.rr) / c.th.cos()];
            // And the angles where the top crosses the ball, the side wall and the end wall in the
            // section, where the stretches start and end too briefly for a grid.
            let events = |q: &ballpath::Centre, e2: Vec3| {
                let t = ballpath::unit(q.dc);
                let (a, b, rhs) = (q.d1[2] * c.rr, e2[2] * c.rr, TALL - q.c[2]);
                let l = (a * a + b * b).sqrt();
                let mut out = Vec::new();
                if rhs.abs() < l {
                    let (m, w) = (b.atan2(a), (rhs / l).acos());
                    out.extend([m - w, m + w]);
                }
                for n in [c.nl(), [0.0, 1.0, 0.0]] {
                    if let Some(p) = meet([t, n, [0.0, 0.0, 1.0]], [dot(t, q.c), 0.0, TALL]) {
                        let d = sub(p, q.c);
                        out.push(dot(d, e2).atan2(dot(d, q.d1)));
                    }
                }
                out
            };
            let [whole, _] = ballpath::volume_span(&path, &cast, &events, &knots, 1e-12);
            let (v, _) = c.second();
            eprintln!("{k}: {v:.12} whole {whole:.12}");
            assert!((v - whole).abs() < 1e-9, "{k}: {v} against {whole}");
            let rest = Path::new(path.pieces[1..].to_vec(), path.at(1, path.pieces[1].t0).c);
            let mut meshed = 0.0;
            for (j, p) in rest.pieces.iter().enumerate() {
                meshed += mesh_area(
                    &|t, s| {
                        let q = rest.at(j, t);
                        let (e2, th) = ballpath::frame(q.d1, q.d2);
                        let (sn, co) = (s * th).sin_cos();
                        add(q.c, mul(add(mul(q.d1, co), mul(e2, sn)), c.rr))
                    },
                    p.t0,
                    p.t1,
                    800,
                    32,
                );
            }
            let round = ballpath::round_area(&rest, c.rr, 1e-13);
            assert!(
                (round - meshed).abs() < 1e-7 * round,
                "{k}: {round} against {meshed}"
            );
            assert!(norm(sub(path.at(2, FRAC_PI_2).c, [c.a(), R, c.rr])) < 1e-6);
        }
    }

    /// With the wall all but upright, the figures come to the upright room's.
    #[test]
    fn upright_the_figures_are_the_upright_rooms() {
        for s in [1.0, -1.0] {
            let c = Lean {
                s,
                th: 1e-9,
                rr: 1.0,
            };
            let (v, a) = c.measures();
            let (v0, a0) = super::super::crease_run::Crease { rr: 1.0 }.measures(true);
            assert!(
                (v - v0).abs() < 1e-5 && (a - a0).abs() < 1e-5,
                "{s}: {v} {a} against {v0} {a0}"
            );
        }
    }

    #[test]
    fn the_lean_figures_are_the_rounds_own() {
        for (k, want) in LEAN_FIGURES.iter().enumerate() {
            let (v, a) = lean(k).measures();
            assert!(
                (v - want[0]).abs() < 1e-9 && (a - want[1]).abs() < 1e-9,
                "{k}: {v} {a}"
            );
        }
    }

    #[test]
    #[ignore = "prints the figures for the table"]
    fn print_lean_figures() {
        for k in 0..LEANS.len() {
            let (v, a) = lean(k).measures();
            eprintln!("[{v:?}, {a:?}],");
        }
    }
}
