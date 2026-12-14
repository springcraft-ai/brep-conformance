//! A bar with a crowned top and a flat end standing out from a hub. The hub is the cylinder of
//! radius 4 about the z axis from z = 0 to 3; the bar runs along x from x = 0 to 14, its sides
//! y = ±1.5, its bottom z = 0 on the hub's, and its top the crown, the cylinder of radius 3 about
//! the line y = 0, z = 2.5 along x, standing above the hub. Its back end x = 0 shows above the hub.
//!
//! First the walls' rounds beside the hub: the bar's sides meet the hub in two upright concave
//! edges, each rounded `rw` and run on at both ends, cut by the bottom and the hub's top
//! continued (one named edge at each end vertex): prisms of the plane spandrel between a side, the
//! hub and the ball.
//!
//! Then, in one call of radius r, the end's top edge, the arc where the end meets the crown, and
//! the crown's two side edges. At each end corner three convex edges meet: two named, the side's
//! upright edge there sharp. So the rounds are trimmed against each other, the union of what each
//! takes when run on: the crown's side rounds prisms along x, cut by the back end continued, the
//! end's round the ring the ball sweeps about the crown's axis. Of that ring only the part about
//! the top is taken, where the end's top edge runs on toward the sides; the ring's other half
//! meets nothing the edge reaches.

use super::ballpath;
use super::*;
use std::f64::consts::{FRAC_PI_2, PI};

/// The bar: its length, half width, the crown's radius and the height of its axis.
const LONG: f64 = 14.0;
const B: f64 = 1.5;
const RC: f64 = 3.0;
const ZC: f64 = 2.5;
/// The hub: its radius and height.
const RH: f64 = 4.0;
const H: f64 = 3.0;

/// The shoelace area of a polygon.
fn polygon(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// The height of the crown over y.
fn crown(y: f64) -> f64 {
    ZC + (RC * RC - y * y).sqrt()
}

/// The bar's top edges: where the sides meet the crown.
fn z_edge() -> f64 {
    crown(B)
}

/// The angle at the crown's axis from the top to the side edge.
fn phi_edge() -> f64 {
    (B / RC).asin()
}

/// The crown's side round of radius `r`, in the plane square to x on the side y = b: the ball's
/// centre, its contact with the side and with the crown, its angle between them seen from the
/// centre, and the spandrel it takes.
#[derive(Clone, Copy, Debug)]
pub(super) struct SideRound {
    pub r: f64,
    pub c: [f64; 2],
    pub on_side: [f64; 2],
    pub on_crown: [f64; 2],
    pub gamma: f64,
    pub area: f64,
}

impl SideRound {
    pub(super) fn new(r: f64) -> SideRound {
        let y = B - r;
        let z = ZC + ((RC - r) * (RC - r) - y * y).sqrt();
        let k = RC / (RC - r);
        let on_crown = [y * k, ZC + (z - ZC) * k];
        let gamma = (z - ZC).atan2(y);
        // The quadrilateral of centre, contacts and edge, less the ball's sector, with the
        // crown's segment between its contact and the edge.
        let edge = [B, z_edge()];
        let quad = polygon(&[[y, z], [B, z], edge, on_crown]);
        let delta = phi_edge() - on_crown[0].atan2(on_crown[1] - ZC);
        let area = quad - r * r * gamma / 2.0 + RC * RC * (delta - delta.sin()) / 2.0;
        SideRound {
            r,
            c: [y, z],
            on_side: [B, z],
            on_crown,
            gamma,
            area,
        }
    }

    /// Whether the point (y, z) of the plane square to x lies in the spandrel: in the angle
    /// between the contacts, outside the ball, inside the bar.
    pub(super) fn holds(&self, p: [f64; 2]) -> bool {
        let (dy, dz) = (p[0] - self.c[0], p[1] - self.c[1]);
        let a = dz.atan2(dy);
        a >= 0.0
            && a <= self.gamma
            && dy * dy + dz * dz > self.r * self.r
            && p[0] <= B
            && p[0] * p[0] + (p[1] - ZC) * (p[1] - ZC) <= RC * RC
    }
}

/// The wall's round beside the hub, of radius `rw`, in the plane z = const on the side y = b:
/// the ball's centre, the side's contact, the corner and the hub's contact, the spandrel's area
/// and the angle of the ball between its contacts.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct WallRound {
    pub rw: f64,
    pub c: [f64; 2],
    pub corner: [f64; 2],
    pub area: f64,
    pub gamma: f64,
    pub hub_angle: f64,
}

#[cfg_attr(not(test), allow(dead_code))]
impl WallRound {
    pub(super) fn new(rw: f64) -> WallRound {
        let cy = B + rw;
        let cx = ((RH + rw) * (RH + rw) - cy * cy).sqrt();
        let corner = [(RH * RH - B * B).sqrt(), B];
        let k = RH / (RH + rw);
        let on_hub = [cx * k, cy * k];
        // At the centre, from the side's contact, straight down, round to the hub's, toward
        // the hub's axis.
        let gamma = (cx.atan2(cy)).abs();
        let hub_angle = on_hub[1].atan2(on_hub[0]) - B.atan2(corner[0]);
        let quad = polygon(&[[cx, cy], [cx, B], corner, on_hub]);
        let area = quad - rw * rw * gamma / 2.0 - RH * RH * (hub_angle - hub_angle.sin()) / 2.0;
        WallRound {
            rw,
            c: [cx, cy],
            corner,
            area,
            gamma,
            hub_angle,
        }
    }

    /// Whether (x, y) lies in the spandrel: between the contacts as seen from the centre,
    /// outside the ball, outside the bar and the hub.
    pub(super) fn holds(&self, p: [f64; 2]) -> bool {
        let (dx, dy) = (p[0] - self.c[0], p[1] - self.c[1]);
        // From straight down (to the side's contact) toward the hub's axis.
        let a = (-dx).atan2(-dy);
        a >= 0.0
            && a <= self.gamma
            && dx * dx + dy * dy > self.rw * self.rw
            && p[1] >= B
            && p[0] * p[0] + p[1] * p[1] >= RH * RH
    }
}

/// The bar on the hub, its walls rounded `rw` beside the hub, then its end's top edge and its
/// crown's side edges rounded `r` in one call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bar {
    pub rw: f64,
    pub r: f64,
}

#[cfg_attr(not(test), allow(dead_code))]
impl Bar {
    /// The bar's section square to x, and the part the hub holds of the bar's footprint.
    fn section() -> f64 {
        let half = phi_edge();
        // The rectangle up to the axis, the two triangles from the axis to the side edges, and
        // the crown's sector between them.
        2.0 * B * ZC + B * (z_edge() - ZC) + RC * RC * half
    }

    fn footprint_in_hub() -> f64 {
        // ∫ √(R² − y²) dy over |y| ≤ b.
        B * (RH * RH - B * B).sqrt() + RH * RH * (B / RH).asin()
    }

    /// The bar and the hub joined: volume, and the area face by face: the bottom, the hub's side
    /// and top, each of the bar's sides, its back, its end and its crown.
    pub(super) fn base_faces() -> (f64, [f64; 7]) {
        let s = Self::section();
        let inside = Self::footprint_in_hub();
        let v = LONG * s + PI * RH * RH * H - H * inside;
        let side_in_hub = (RH * RH - B * B).sqrt() * H;
        let faces = [
            PI * RH * RH + 2.0 * B * LONG - inside,
            2.0 * PI * RH * H - 2.0 * (B / RH).asin() * RH * H,
            PI * RH * RH - inside,
            LONG * z_edge() - side_in_hub,
            s - 2.0 * B * H,
            s,
            LONG * RC * 2.0 * phi_edge(),
        ];
        (v, faces)
    }

    pub(super) fn base_measures() -> (f64, f64) {
        let (v, f) = Self::base_faces();
        (v, f[0] + f[1] + f[2] + 2.0 * f[3] + f[4] + f[5] + f[6])
    }

    /// The walls' rounds: two prisms of the spandrel, the hub's height tall. The side and the
    /// hub each lose a strip; the bottom and the hub's top each gain the spandrel.
    pub(super) fn walls(&self) -> (f64, f64) {
        let w = WallRound::new(self.rw);
        let v = 2.0 * w.area * H;
        let a = 2.0
            * (-(w.c[0] - w.corner[0]) * H - RH * w.hub_angle * H
                + self.rw * w.gamma * H
                + 2.0 * w.area);
        (v, a)
    }

    /// Where the end's round's spandrel, in the plane through the crown's axis, lies at the
    /// distance ρ from it: from here to the end, for ρ in [R − r, R].
    fn x_ring(&self, rho: f64) -> f64 {
        let r = self.r;
        let d = rho - (RC - r);
        LONG - r + (r * r - d * d).max(0.0).sqrt()
    }

    /// `∫∫ f` over one side round's spandrel, in polar coordinates about its centre, each ray
    /// split where it crosses ρ = R − r.
    fn over_side(&self, f: &dyn Fn(f64, f64) -> f64) -> f64 {
        let s = SideRound::new(self.r);
        let (c, r) = (s.c, s.r);
        let ray = |a: f64| {
            let (ca, sa) = (a.cos(), a.sin());
            // Out to the side, or to the crown.
            let to_side = (B - c[0]) / ca;
            let q = [c[0], c[1] - ZC];
            let crown_hit = ballpath::quadratic(
                1.0,
                2.0 * (q[0] * ca + q[1] * sa),
                q[0] * q[0] + q[1] * q[1] - RC * RC,
            );
            let to_crown = crown_hit.last().copied().unwrap_or(f64::INFINITY);
            let end = to_side.min(to_crown);
            let inner = RC - r;
            let mut cuts = vec![r];
            for t in ballpath::quadratic(
                1.0,
                2.0 * (q[0] * ca + q[1] * sa),
                q[0] * q[0] + q[1] * q[1] - inner * inner,
            ) {
                if t > r && t < end {
                    cuts.push(t);
                }
            }
            cuts.push(end);
            cuts.windows(2)
                .map(|w| {
                    ballpath::adaptive(&|t| f(c[0] + t * ca, c[1] + t * sa) * t, w[0], w[1], 1e-15)
                })
                .sum::<f64>()
        };
        // The angle where the ray to the side's top corner turns from the side to the crown.
        let corner = (z_edge() - c[1]).atan2(B - c[0]);
        ballpath::adaptive(&ray, 0.0, corner, 1e-14)
            + ballpath::adaptive(&ray, corner, s.gamma, 1e-14)
    }

    /// Of a point (y, z) square to x: its distance from the crown's axis.
    fn rho(y: f64, z: f64) -> f64 {
        (y * y + (z - ZC) * (z - ZC)).sqrt()
    }

    /// What the end's round takes of the bar, by Pappus over its spandrel in the plane through
    /// the crown's axis: at the distance ρ, the angle 2·asin(b/ρ) of the bar's slab.
    fn ring_volume(&self) -> f64 {
        // At ρ = R − r + r·sin β the spandrel runs r − r·cos β from the end.
        let r = self.r;
        ballpath::adaptive(
            &|beta| {
                let rho = RC - r + r * beta.sin();
                (r - r * beta.cos()) * 2.0 * (B / rho).asin() * rho * r * beta.cos()
            },
            0.0,
            FRAC_PI_2,
            1e-15,
        )
    }

    /// What the end's round, cut from the bar, takes of one side: below the side's top edge,
    /// from where the ring's spandrel reaches it to the end.
    pub(super) fn ring_side(&self) -> f64 {
        // At ρ = R − r + r·sin β the spandrel runs r − r·cos β from the end, at the height
        // z = c + √(ρ² − b²).
        let r = self.r;
        ballpath::adaptive(
            &|beta| {
                let rho = RC - r + r * beta.sin();
                (r - r * beta.cos()) * rho / (rho * rho - B * B).sqrt() * r * beta.cos()
            },
            0.0,
            FRAC_PI_2,
            1e-15,
        )
    }

    /// What the one call takes: the side rounds' prisms, the end's ring, less what the ring and
    /// each prism both take.
    pub(super) fn one_call_volume(&self) -> f64 {
        let s = SideRound::new(self.r);
        let both = self.over_side(&|y, z| {
            let rho = Self::rho(y, z);
            if rho >= RC - self.r {
                LONG - self.x_ring(rho)
            } else {
                0.0
            }
        });
        2.0 * LONG * s.area + self.ring_volume() - 2.0 * both
    }

    /// The faces of the one call, each as it changes: the crown, the two sides, the end, the
    /// back, and the rounds' kept parts gained.
    pub(super) fn one_call_faces(&self) -> [f64; 6] {
        let r = self.r;
        let s = SideRound::new(r);
        let phi_c = s.on_crown[0].atan2(s.on_crown[1] - ZC);
        // The crown keeps the band between the side rounds' contacts, short of the end's.
        let crown = (LONG - r) * RC * 2.0 * phi_c - LONG * RC * 2.0 * phi_edge();
        // Each side loses the strip above the side round's contact, and below it what the
        // ring reaches of the side.
        let low = ZC + ((RC - r) * (RC - r) - B * B).sqrt();
        let extra = if low < s.on_side[1] {
            ballpath::adaptive(
                &|z| LONG - self.x_ring(Self::rho(B, z)),
                low,
                s.on_side[1],
                1e-15,
            )
        } else {
            0.0
        };
        let side = -2.0 * (LONG * (z_edge() - s.on_side[1]) + extra);
        // The end loses the ring's band and the side rounds' spandrels, less where they meet.
        let band = ballpath::adaptive(&|rho| 2.0 * (B / rho).asin() * rho, RC - r, RC, 1e-15);
        let both = self.over_side(&|y, z| if Self::rho(y, z) >= RC - r { 1.0 } else { 0.0 });
        let end = -(band + 2.0 * s.area - 2.0 * both);
        let back = -2.0 * s.area;
        // The side rounds, each out to where the ring takes it.
        let side_round = 2.0
            * r
            * ballpath::adaptive(
                &|a| {
                    let (y, z) = (s.c[0] + r * a.cos(), s.c[1] + r * a.sin());
                    let rho = Self::rho(y, z);
                    if rho >= RC - r {
                        self.x_ring(rho)
                    } else {
                        LONG
                    }
                },
                0.0,
                s.gamma,
                1e-15,
            );
        // The ring's round: at the angle β round its spandrel's ball, the distance ρ from the
        // crown's axis, kept over the angle about it where it lies in the bar's slab and outside
        // the side rounds' spandrels.
        let ring_round = ballpath::adaptive(
            &|beta| {
                let rho = RC - r + r * beta.sin();
                let lim = (B / rho).asin();
                let out = |phi: f64| u32::from(!s.holds([rho * phi.sin(), ZC + rho * phi.cos()]));
                let cuts = ballpath::breaks(&out, 0.0, lim);
                let kept: f64 = cuts
                    .windows(2)
                    .filter(|w| out(0.5 * (w[0] + w[1])) == 1)
                    .map(|w| w[1] - w[0])
                    .sum();
                r * rho * 2.0 * kept
            },
            0.0,
            FRAC_PI_2,
            1e-14,
        );
        [crown, side, end, back, side_round, ring_round]
    }

    /// The result's volume and area.
    pub(super) fn measures(&self) -> (f64, f64) {
        let (v0, a0) = Self::base_measures();
        let (vw, aw) = self.walls();
        let v1 = self.one_call_volume();
        let a1: f64 = self.one_call_faces().iter().sum();
        (v0 + vw - v1, a0 + aw + a1)
    }

    /// The bar: its section drawn in y and z, run along x.
    fn bar() -> Shape {
        let e = phi_edge();
        let lp = vec![
            Seg::Line {
                a: [-B, 0.0],
                b: [B, 0.0],
            },
            Seg::Line {
                a: [B, 0.0],
                b: [B, z_edge()],
            },
            Seg::Arc {
                center: [0.0, ZC],
                radius: RC,
                start: FRAC_PI_2 - e,
                sweep: 2.0 * e,
            },
            Seg::Line {
                a: [-B, z_edge()],
                b: [-B, 0.0],
            },
        ];
        Primitive::Extrude {
            frame: Frame {
                origin: [0.0; 3],
                x: [0.0, 1.0, 0.0],
                y: [0.0, 0.0, 1.0],
                z: [1.0, 0.0, 0.0],
            },
            profile: Profile { loops: vec![lp] },
            height: LONG,
        }
        .into()
    }

    pub(super) fn base() -> Shape {
        Shape::bool(
            Op::Union,
            Self::bar(),
            Primitive::Cylinder {
                frame: Frame::at([0.0; 3]),
                radius: RH,
                height: H,
            },
        )
    }

    /// The suite's membership: the base with the walls' fills, less the side rounds' prisms and
    /// the end's ring about the top.
    pub(super) fn truth(&self) -> crate::swept::Truth {
        let mut sweeps = Vec::new();
        for sg in [1.0, -1.0] {
            sweeps.push(wall_sweep(self.rw, sg));
            sweeps.push(side_sweep(self.r, sg));
        }
        sweeps.push(ring_sweep(self.r));
        crate::swept::Truth {
            base: Self::base(),
            sweeps,
            cut: wall_cuts(),
            join: vec![],
        }
    }
}

/// The walls' fills end on the bottom and on the hub's top continued, beside the bar.
fn wall_cuts() -> Vec<Shape> {
    vec![
        axis_box([-10.0, -10.0, -5.0], [20.0, 10.0, 0.0]).into(),
        axis_box([2.0, B, H], [7.0, 5.0, H + 1.0]).into(),
        axis_box([2.0, -5.0, H], [7.0, -B, H + 1.0]).into(),
    ]
}

fn round(path: &ballpath::Path, per: usize, r: f64, fill: bool) -> crate::swept::Sweep {
    crate::swept::Sweep {
        spine: path.spine(per, false),
        section: crate::swept::Section::Round {
            radius: r,
            reach: r * 2.5,
        },
        fill,
    }
}

/// The side y = ±b, its outward normal ±y.
fn side_plane(sg: f64) -> ballpath::Surf {
    ballpath::Surf::Plane {
        o: [0.0, sg * B, 0.0],
        n: [0.0, sg, 0.0],
    }
}

fn crown_cyl() -> ballpath::Surf {
    ballpath::Surf::Cyl {
        o: [0.0, 0.0, ZC],
        a: [1.0, 0.0, 0.0],
        r: RC,
    }
}

fn end_plane() -> ballpath::Surf {
    ballpath::Surf::Plane {
        o: [LONG, 0.0, 0.0],
        n: [1.0, 0.0, 0.0],
    }
}

/// The wall's round beside the hub on the side `sg`, up the hub's height and a little past:
/// the truth cuts it at the bottom and at the hub's top continued.
fn wall_sweep(rw: f64, sg: f64) -> crate::swept::Sweep {
    use ballpath::{Param, Path, Piece, Surf};
    let w = WallRound::new(rw);
    let wall = Path::new(
        vec![Piece {
            a: side_plane(sg),
            sa: rw,
            b: Surf::Cyl {
                o: [0.0; 3],
                a: [0.0, 0.0, 1.0],
                r: RH,
            },
            sb: rw,
            param: Param::Along([0.0, 0.0, 1.0]),
            t0: -0.5,
            t1: H + 0.5,
        }],
        [w.c[0], sg * w.c[1], -0.5],
    );
    round(&wall, 8, rw, true)
}

/// The crown's side round along x on the side `sg`, run on past both ends.
fn side_sweep(r: f64, sg: f64) -> crate::swept::Sweep {
    use ballpath::{Param, Path, Piece};
    let s = SideRound::new(r);
    let side = Path::new(
        vec![Piece {
            a: side_plane(sg),
            sa: -r,
            b: crown_cyl(),
            sb: -r,
            param: Param::Along([1.0, 0.0, 0.0]),
            t0: -1.0,
            t1: LONG + 1.0,
        }],
        [-1.0, sg * s.c[0], s.c[1]],
    );
    round(&side, 8, r, false)
}

/// The end's ring about the top, past the sides.
fn ring_sweep(r: f64) -> crate::swept::Sweep {
    use ballpath::{Param, Path, Piece};
    let ring = Path::new(
        vec![Piece {
            a: end_plane(),
            sa: -r,
            b: crown_cyl(),
            sb: -r,
            param: Param::Turn {
                o: [LONG, 0.0, ZC],
                a: [1.0, 0.0, 0.0],
                x: [0.0, 0.0, 1.0],
            },
            t0: -1.2,
            t1: 1.2,
        }],
        [
            LONG - r,
            (RC - r) * 1.2f64.sin(),
            ZC + (RC - r) * 1.2f64.cos(),
        ],
    );
    // Fine enough that the interpolated spine keeps to the circle well under the probes' step.
    round(&ring, 512, r, false)
}

/// The quarter spandrel a ball of `r` leaves in a square corner.
fn spandrel(r: f64) -> f64 {
    r * r * (1.0 - std::f64::consts::FRAC_PI_4)
}

/// The bar on the hub, its walls rounded `rw` beside the hub, then in one call its end's top
/// edge rounded `ra`, then in another its crown's side edges rounded `rb`.
///
/// The first of the later calls names the end's top edge alone: at each end it meets a side's
/// upright edge and the crown's side edge, neither named, so it runs on and is cut by the side
/// continued; it takes what the ring takes in the bar's slab. Then the crown's side edge runs on,
/// tangent, into the edge the end's round makes with the side, and that into the end's upright
/// edge with the side, down to the bottom: one chain. The ball rolls along it with its centre r_b
/// inside the side: along the crown, then touching the end's round from inside its tube, which
/// only a ball of r_b ≤ r_a can do, then down the end. At r_b = r_a it stands still where it
/// turns from the crown to the end, one of the balls the end's round is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TwoCalls {
    pub rw: f64,
    pub ra: f64,
    pub rb: f64,
}

#[cfg_attr(not(test), allow(dead_code))]
impl TwoCalls {
    fn a(&self) -> Bar {
        Bar {
            rw: self.rw,
            r: self.ra,
        }
    }

    /// The heights of the second ball's centre along the crown, and where it turns down the end.
    fn z_crown(&self) -> f64 {
        let y = B - self.rb;
        ZC + ((RC - self.rb) * (RC - self.rb) - y * y).sqrt()
    }

    fn z_turn(&self) -> f64 {
        let y = B - self.rb;
        ZC + ((RC - self.ra) * (RC - self.ra) - y * y).sqrt()
    }

    /// The end's top after the first call, at y.
    fn end_top(&self, y: f64) -> f64 {
        ZC + ((RC - self.ra) * (RC - self.ra) - y * y).sqrt()
    }

    fn ring(&self) -> ballpath::Surf {
        ballpath::Surf::Ring {
            o: [LONG - self.ra, 0.0, ZC],
            a: [1.0, 0.0, 0.0],
            big: RC - self.ra,
            r: self.ra,
        }
    }

    /// The second ball's path on the side `sg` (r_b < r_a): along the crown from x = `x0`,
    /// across the end's round, down the end to z = −`z1`.
    pub(super) fn path(&self, sg: f64, x0: f64, z1: f64) -> ballpath::Path {
        use ballpath::{Param, Segment, Side};
        let rb = self.rb;
        let (zp, z2) = (self.z_crown(), self.z_turn());
        let s2 = std::f64::consts::FRAC_1_SQRT_2;
        let along = Segment {
            a: Side::one(side_plane(sg)),
            sa: -rb,
            b: Side::one(crown_cyl()),
            sb: -rb,
            param: Param::Along([1.0, 0.0, 0.0]),
            t0: x0,
            t1: LONG - self.ra,
        };
        let across = Segment {
            a: Side::one(side_plane(sg)),
            sa: -rb,
            b: Side::one(self.ring()),
            sb: -rb,
            param: Param::Along([s2, 0.0, -s2]),
            t0: (LONG - self.ra - zp) * s2,
            t1: (LONG - rb - z2) * s2,
        };
        let down = Segment {
            a: Side::one(side_plane(sg)),
            sa: -rb,
            b: Side::one(end_plane()),
            sb: -rb,
            param: Param::Along([0.0, 0.0, -1.0]),
            t0: -z2,
            t1: z1,
        };
        ballpath::Path::build(&[along, across, down], [x0, sg * (B - rb), zp])
    }

    /// Whether `p` lies in the bar as the first later call left it, near its end.
    fn in_solid_a(&self, p: Vec3) -> bool {
        let ra = self.ra;
        let rho = Bar::rho(p[1], p[2]);
        let in_bar = p[1].abs() <= B && p[2] >= 0.0 && p[0] <= LONG && (p[2] <= ZC || rho <= RC);
        let (dx, dr) = (p[0] - (LONG - ra), rho - (RC - ra));
        let in_ring = dx > 0.0 && dr > 0.0 && p[2] > ZC && dx * dx + dr * dr > ra * ra;
        in_bar && !in_ring
    }

    fn cast(&self, o: Vec3, u: Vec3) -> (f64, u32) {
        let sg = o[1].signum();
        let surfs = [
            side_plane(sg),
            crown_cyl(),
            self.ring(),
            end_plane(),
            ballpath::Surf::Plane {
                o: [0.0; 3],
                n: [0.0, 0.0, -1.0],
            },
        ];
        ballpath::first_exit(o, u, 0.0, &surfs, &|p| self.in_solid_a(p))
    }

    /// What the end's round, cut from the bar, holds of the prism down the end: in its quarter
    /// spandrel about the corner (x, y) = (L, b), over the heights up to the turn above
    /// where the ring's spandrel reaches, z ≥ c + √(ρ_T(x)² − y²).
    pub(super) fn sliver(&self) -> f64 {
        let (ra, rb, z2) = (self.ra, self.rb, self.z_turn());
        let rho_t = |x: f64| {
            let d = x - (LONG - ra);
            RC - ra + (ra * ra - d * d).max(0.0).sqrt()
        };
        // Over the spandrel in polar coordinates about the ball's centre (L − r_b, b − r_b),
        // from the end's contact toward the side's.
        let (cx, cy) = (LONG - rb, B - rb);
        let ray = |a: f64| {
            let (ca, sa) = (a.cos(), a.sin());
            let end = ((LONG - cx) / ca).min((B - cy) / sa);
            let f = |t: f64| {
                let (x, y) = (cx + t * ca, cy + t * sa);
                let low = ZC + (rho_t(x) * rho_t(x) - y * y).sqrt();
                (z2 - low).max(0.0) * t
            };
            // Split where the heights cross the turn's.
            let g = |t: f64| {
                let (x, y) = (cx + t * ca, cy + t * sa);
                z2 - ZC - (rho_t(x) * rho_t(x) - y * y).sqrt()
            };
            let mut cuts = vec![rb];
            if (g(rb) > 0.0) != (g(end) > 0.0)
                && let Some(t) = crate::swept::brent(g, rb, end, 1e-16)
            {
                cuts.push(t);
            }
            cuts.push(end);
            cuts.windows(2)
                .map(|w| ballpath::adaptive(&f, w[0], w[1], 1e-16))
                .sum::<f64>()
        };
        let corner = std::f64::consts::FRAC_PI_4;
        ballpath::adaptive(&ray, 0.0, corner, 1e-15)
            + ballpath::adaptive(&ray, corner, FRAC_PI_2, 1e-15)
    }

    /// At r_b = r_a the angle about the crown's axis, from the top, of the still ball's centre,
    /// and the angle at the centre, in the plane square to x, from the side's normal to the
    /// crown's.
    fn limit_angles(&self) -> (f64, f64) {
        let (y0, h) = (B - self.ra, self.z_crown() - ZC);
        (y0.atan2(h), h.atan2(y0))
    }

    /// At r_b = r_a, the corner the still ball leaves. The balls of r_a inside the bar as the
    /// first later call left it reach everything the end's round holds, whose tube is made of
    /// them, and beside the still ball's angle about the crown's axis, toward the side, nothing
    /// past the still ball. So the corner is what the bar holds in x ≥ L − r, z ≥ the centre's,
    /// at angles from the top past the centre's, less the still ball there: of the half ball
    /// past x = L − r, the wedge between the side's normal and the crown's, r³α/3.
    pub(super) fn limit_corner(&self) -> f64 {
        let r = self.ra;
        let h = self.z_crown() - ZC;
        let (phi0, alpha) = self.limit_angles();
        // In polar coordinates (ρ, φ) about the crown's axis, square to x: from z = the centre's
        // out to the end's round or the side.
        let slice = |u: f64| {
            let ring = RC - r + r * u.cos();
            let f = |phi: f64| {
                let out = ring.min(B / phi.sin());
                let from = h / phi.cos();
                ((out * out - from * from) / 2.0).max(0.0)
            };
            let mut cuts = vec![phi0];
            if B < ring {
                cuts.push((B / ring).asin().max(phi0));
            }
            // Where z = the centre's meets the end's round or the side.
            let end = (h / ring).acos().min(B.atan2(h));
            cuts.push(end.max(phi0));
            cuts.sort_by(f64::total_cmp);
            cuts.windows(2)
                .map(|w| ballpath::adaptive(&f, w[0], w[1], 1e-16))
                .sum::<f64>()
        };
        // x = L − r + r·sin u, for the root of the ring's √ at the end.
        ballpath::adaptive(&|u| slice(u) * r * u.cos(), 0.0, FRAC_PI_2, 1e-14)
            - r * r * r * alpha / 3.0
    }

    /// At r_b = r_a, on the side `sg`, the prism past x = L − r over the wedge, square to x, from
    /// the still ball's centre between the side's normal and the ray from the crown's axis.
    fn limit_wedge(&self, sg: f64) -> Shape {
        let r = self.ra;
        let (y0, zc) = (B - r, self.z_crown());
        let top = ZC + RC + 1.0;
        let ray = y0 + (top - zc) * y0 / (zc - ZC);
        let mut p = vec![[y0, zc], [B + 1.0, zc], [B + 1.0, top], [ray, top]];
        if sg < 0.0 {
            p = p.into_iter().rev().map(|[y, z]| [-y, z]).collect();
        }
        let lp = (0..4)
            .map(|i| Seg::Line {
                a: p[i],
                b: p[(i + 1) % 4],
            })
            .collect();
        Primitive::Extrude {
            frame: Frame {
                origin: [LONG - r, 0.0, 0.0],
                x: [0.0, 1.0, 0.0],
                y: [0.0, 0.0, 1.0],
                z: [1.0, 0.0, 0.0],
            },
            profile: Profile { loops: vec![lp] },
            height: r + 1.0,
        }
        .into()
    }

    /// What the second later call takes on one side.
    pub(super) fn second_volume(&self) -> f64 {
        let rb = self.rb;
        let s = SideRound::new(rb);
        let mut v = s.area * (LONG - self.ra) + spandrel(rb) * self.z_turn() - self.sliver();
        if rb < self.ra {
            let path = self.path(1.0, 0.0, 0.0);
            let piece = ballpath::Path::new(vec![path.pieces[1]], path.at(1, path.pieces[1].t0).c);
            v += ballpath::volume(&piece, rb, &|o, u| self.cast(o, u), 1e-12);
        } else {
            v += self.limit_corner();
        }
        v
    }

    /// The faces' changes on one side from the second later call: the side, the crown, the end,
    /// the end's round, the back, the bottom, and the round gained.
    pub(super) fn second_faces(&self) -> [f64; 7] {
        let (ra, rb) = (self.ra, self.rb);
        let s = SideRound::new(rb);
        let (zp, z2) = (self.z_crown(), self.z_turn());
        let phi_c = s.on_crown[0].atan2(s.on_crown[1] - ZC);
        // The side keeps what lies under the contact, the centre's path seen square to it;
        // before, it held the strip under the crown's edge, less what the ring took.
        let mut under = zp * (LONG - ra);
        let mut round = rb * s.gamma * (LONG - ra) + FRAC_PI_2 * rb * z2;
        if rb < ra {
            let path = self.path(1.0, 0.0, 0.0);
            let p = path.pieces[1];
            under += path.over(
                |k, t| {
                    if k == 1 {
                        let c = path.at(1, t);
                        c.c[2] * c.dc[0]
                    } else {
                        0.0
                    }
                },
                1e-14,
            );
            let piece = ballpath::Path::new(vec![p], path.at(1, p.t0).c);
            round += ballpath::round_area(&piece, rb, 1e-13);
        } else {
            round += rb * rb * self.limit_angles().1;
        }
        let side = under - (LONG * z_edge() - self.a().ring_side());
        let crown = (LONG - ra) * RC * (phi_c - phi_edge());
        let end = -ballpath::adaptive(&|y| self.end_top(y), B - rb, B, 1e-15);
        let ring = -ballpath::adaptive(
            &|beta| {
                let rho = RC - ra + ra * beta.sin();
                let rho_c = RC - ra + (ra - rb) * beta.sin();
                ra * rho * ((B / rho).asin() - ((B - rb) / rho_c).asin())
            },
            0.0,
            FRAC_PI_2,
            1e-15,
        );
        [side, crown, end, ring, -s.area, -spandrel(rb), round]
    }

    /// The first later call's faces: the crown, the end, the two sides, and the ring's round.
    pub(super) fn first_faces(&self) -> [f64; 4] {
        let a = self.a();
        let ra = self.ra;
        let crown = -ra * RC * 2.0 * phi_edge();
        let end = -ballpath::adaptive(&|rho| 2.0 * (B / rho).asin() * rho, RC - ra, RC, 1e-15);
        let sides = -2.0 * a.ring_side();
        let ring = ballpath::adaptive(
            &|beta| {
                let rho = RC - ra + ra * beta.sin();
                ra * rho * 2.0 * (B / rho).asin()
            },
            0.0,
            FRAC_PI_2,
            1e-15,
        );
        [crown, end, sides, ring]
    }

    pub(super) fn measures(&self) -> (f64, f64) {
        let (v0, a0) = Bar::base_measures();
        let (vw, aw) = self.a().walls();
        let va = self.a().ring_volume();
        let fa: f64 = self.first_faces().iter().sum();
        let vb = 2.0 * self.second_volume();
        let fb: f64 = 2.0 * self.second_faces().iter().sum::<f64>();
        (v0 + vw - va - vb, a0 + aw + fa + fb)
    }

    pub(super) fn truth(&self) -> crate::swept::Truth {
        let mut sweeps = vec![ring_sweep(self.ra)];
        let mut cut = wall_cuts();
        for sg in [1.0, -1.0] {
            sweeps.push(wall_sweep(self.rw, sg));
            if self.rb < self.ra {
                // A sweep for each piece, its spine's tangents the path's own: where pieces
                // meet, or where the step along the path changes fast, chords would let the
                // cubic stray past the membership's hair-thin probe.
                let path = self.path(sg, -1.0, 1.0);
                for (k, p) in path.pieces.iter().enumerate() {
                    let piece = ballpath::Path::new(vec![*p], path.at(k, p.t0).c);
                    sweeps.push(crate::swept::Sweep {
                        spine: piece.spine_in_t(256),
                        section: crate::swept::Section::Round {
                            radius: self.rb,
                            reach: self.rb * 2.5,
                        },
                        fill: false,
                    });
                }
            } else {
                // Along the crown to the turn, down the end from it, and the corner between.
                use ballpath::{Param, Path, Piece};
                let r = self.rb;
                let zp = self.z_crown();
                let s = SideRound::new(r);
                let along = Path::new(
                    vec![Piece {
                        a: side_plane(sg),
                        sa: -r,
                        b: crown_cyl(),
                        sb: -r,
                        param: Param::Along([1.0, 0.0, 0.0]),
                        t0: -1.0,
                        t1: LONG - r,
                    }],
                    [-1.0, sg * s.c[0], s.c[1]],
                );
                let down = Path::new(
                    vec![Piece {
                        a: side_plane(sg),
                        sa: -r,
                        b: end_plane(),
                        sb: -r,
                        param: Param::Along([0.0, 0.0, -1.0]),
                        t0: -zp,
                        t1: 1.0,
                    }],
                    [LONG - r, sg * (B - r), zp],
                );
                sweeps.push(round(&along, 8, r, false));
                sweeps.push(round(&down, 8, r, false));
                cut.push(Shape::bool(
                    Op::Difference,
                    self.limit_wedge(sg),
                    sphere([LONG - r, sg * (B - r), zp], r),
                ));
            }
        }
        crate::swept::Truth {
            base: Bar::base(),
            sweeps,
            cut,
            join: vec![],
        }
    }
}

/// The cases drawn: the walls' rounds 0.8, the one call 0.4 or 0.7.
const BARS: [Bar; 2] = [Bar { rw: 0.8, r: 0.4 }, Bar { rw: 0.8, r: 0.7 }];

/// `fillets/crowned-bar-on-a-hub`: the bar's walls rounded beside the hub, then its end's top edge
/// and its crown's side edges in one call, trimmed at the end corners. Exact. The two radii are
/// taken in turn.
pub(super) fn crowned_bar_one_call(rg: &mut Rng) -> Drawn {
    let k = rg.turn(BARS.len());
    let c = BARS[k];
    let [v, a] = BAR_FIGURES[k];
    let base = Bar::base();
    let corner = (RH * RH - B * B).sqrt();
    let y = rg.range(-1.0, 1.0);
    let exact = Exact {
        result_volume: Some(v),
        result_area: Some(a),
        chain: Some(vec![
            Step::Act(rolling::blend(
                Act::Fillet,
                vec![
                    [corner, B, rg.range(0.5, 2.5)],
                    [corner, -B, rg.range(0.5, 2.5)],
                ],
                c.rw,
                vec![],
            )),
            Step::Act(rolling::blend(
                Act::Fillet,
                vec![
                    [LONG, y, crown(y)],
                    [rg.range(5.0, 12.0), B, z_edge()],
                    [rg.range(5.0, 12.0), -B, z_edge()],
                ],
                c.r,
                vec![],
            )),
        ]),
        truth: Some(c.truth()),
        variant: Some("fillets/crowned-bar-on-a-hub"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The results, volume then area, in the order of `BARS`.
const BAR_FIGURES: [[f64; 2]; 2] = [
    [341.05044795159415, 370.49347748773926],
    [340.1211502375872, 368.59464309141674],
];

/// The two-call cases: the end's round 0.8, the crown's side rounds 0.4, 0.6, a hair under 0.8
/// and 0.8.
const TWOS: [TwoCalls; 4] = [
    TwoCalls {
        rw: 0.8,
        ra: 0.8,
        rb: 0.4,
    },
    TwoCalls {
        rw: 0.8,
        ra: 0.8,
        rb: 0.6,
    },
    TwoCalls {
        rw: 0.8,
        ra: 0.8,
        rb: 0.8 * (1.0 - 1e-6),
    },
    TwoCalls {
        rw: 0.8,
        ra: 0.8,
        rb: 0.8,
    },
];

/// The three calls: the walls beside the hub, the end's top edge, the crown's side edges.
fn three_calls(rg: &mut Rng, c: &TwoCalls) -> Vec<Step> {
    let corner = (RH * RH - B * B).sqrt();
    let y = rg.range(-1.0, 1.0);
    vec![
        Step::Act(rolling::blend(
            Act::Fillet,
            vec![
                [corner, B, rg.range(0.5, 2.5)],
                [corner, -B, rg.range(0.5, 2.5)],
            ],
            c.rw,
            vec![],
        )),
        Step::Act(rolling::blend(
            Act::Fillet,
            vec![[LONG, y, crown(y)]],
            c.ra,
            vec![],
        )),
        Step::Act(rolling::blend(
            Act::Fillet,
            vec![
                [rg.range(5.0, 12.0), B, z_edge()],
                [rg.range(5.0, 12.0), -B, z_edge()],
            ],
            c.rb,
            vec![],
        )),
    ]
}

/// `fillets/crowned-bar-on-a-hub`, in two calls after the walls': the end's top edge, then the
/// crown's side edges, whose chain runs on across the end's round and down the end. Exact below
/// r_a; at r_a the ball stands still where it turns, and so a hair under it: at the limit, Formed.
/// The radii are taken in turn.
pub(super) fn crowned_bar_two_calls(rg: &mut Rng) -> Drawn {
    let k = rg.turn(TWOS.len());
    let c = TWOS[k];
    let [v, a] = TWO_FIGURES[k];
    let base = Bar::base();
    let exact = Exact {
        result_volume: Some(v),
        result_area: Some(a),
        chain: Some(three_calls(rg, &c)),
        truth: Some(c.truth()),
        variant: Some("fillets/crowned-bar-on-a-hub"),
        at_limit: (k >= 2).then_some(AtLimit::Formed),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The crown's side rounds wider than the end's, `r_a < r_b`. Their chain runs on across the end's
/// round, which no ball of `r_b` can roll along, and down the end: the path of centres, along the
/// crown at `y = ±(b − r_b)`, `z = z_c`, and down the end at `x = L − r_b`, turns there square
/// (α = 90°) at `P = (L − r_b, ±(b − r_b), z_c)`, the ball touching side, crown and end. As in
/// `fillets/crossing-an-earlier-round`, the runs are exact, and within the ball of radius
/// `r_b(1 + √2)` about each turn the result lies between what the balls leave and the bar as
/// the first two calls left it. What they leave takes, beside each side, the crown run's
/// spandrel to `x = L − r_b`, the end run's spandrel below `z_c`, and of the quadrant
/// `x ≥ L − r_b`, `y ≥ b − r_b`, `z ≥ z_c` all but the still ball there. The ball lies in the bar
/// as the first two calls left it, so the quadrant takes the bar's share less the ball's octant,
/// and the quadrant lies in the ball about the turn. A sound case: the call is built.
#[cfg_attr(not(test), allow(dead_code))]
impl TwoCalls {
    /// The radius `r_b(1 + 1/sin(α/2))` of the ball about each turn, α = 90°.
    pub(super) fn reach(&self) -> f64 {
        self.rb * (1.0 + std::f64::consts::SQRT_2)
    }

    /// The turn on the side `sg`.
    fn turn(&self, sg: f64) -> Vec3 {
        [LONG - self.rb, sg * (B - self.rb), self.z_crown()]
    }

    /// The bar's top over `(x, y)` as the first two calls left it: the crown, and past
    /// `x = L − r_a` the end's round.
    fn top(&self, x: f64, y: f64) -> f64 {
        let ra = self.ra;
        let d = x - (LONG - ra);
        if d <= 0.0 {
            return crown(y);
        }
        let rho = RC - ra + (ra * ra - d * d).max(0.0).sqrt();
        ZC + (rho * rho - y * y).max(0.0).sqrt()
    }

    /// The bar as the first two calls left it.
    fn first(&self) -> crate::swept::Truth {
        let mut sweeps = vec![ring_sweep(self.ra)];
        for sg in [1.0, -1.0] {
            sweeps.push(wall_sweep(self.rw, sg));
        }
        crate::swept::Truth {
            base: Bar::base(),
            sweeps,
            cut: wall_cuts(),
            join: vec![],
        }
    }

    /// What the balls leave: the bar as the first two calls left it, less beside each side the
    /// crown run to the turn, the end run from it, and the quadrant past it less the still ball.
    fn pivot(&self) -> crate::swept::Truth {
        use ballpath::{Param, Path, Piece};
        let mut t = self.first();
        let r = self.rb;
        let zc = self.z_crown();
        let s = SideRound::new(r);
        for sg in [1.0, -1.0] {
            let along = Path::new(
                vec![Piece {
                    a: side_plane(sg),
                    sa: -r,
                    b: crown_cyl(),
                    sb: -r,
                    param: Param::Along([1.0, 0.0, 0.0]),
                    t0: -1.0,
                    t1: LONG - r,
                }],
                [-1.0, sg * s.c[0], s.c[1]],
            );
            let down = Path::new(
                vec![Piece {
                    a: side_plane(sg),
                    sa: -r,
                    b: end_plane(),
                    sb: -r,
                    param: Param::Along([0.0, 0.0, -1.0]),
                    t0: -zc,
                    t1: 1.0,
                }],
                self.turn(sg),
            );
            t.sweeps.push(round(&along, 8, r, false));
            t.sweeps.push(round(&down, 8, r, false));
            let (y0, far) = (B - r, B + 1.0);
            let (lo, hi) = if sg > 0.0 { (y0, far) } else { (-far, -y0) };
            let quadrant = axis_box([LONG - r, lo, zc], [LONG + 1.0, hi, ZC + RC + 1.0]);
            t.cut.push(Shape::bool(
                Op::Difference,
                quadrant,
                sphere(self.turn(sg), r),
            ));
        }
        t
    }

    /// The balls about the two turns.
    fn zone(&self) -> Shape {
        let big = self.reach();
        Shape::bool(
            Op::Union,
            sphere(self.turn(1.0), big),
            sphere(self.turn(-1.0), big),
        )
    }

    /// On the side y > 0, the volumes the case is judged by, each its own quadrature: the crown
    /// run's spandrel inside the ball about the turn, in polar coordinates about its centre in
    /// the plane square to x, where the ball spans `√(R² − t²)` short of the turn at the
    /// distance t; the end run's whole and inside the ball, in polar coordinates about its
    /// centre in the plane z = const, up to the bar's top or the turn's height and down to the
    /// ball's `z_c − √(R² − t²)`; the quadrant past the turn less the still ball's octant; and
    /// the bar inside the ball about the turn, column by column, the nearer ball about a turn
    /// holding the farther one's span.
    fn side_volumes(&self) -> [f64; 5] {
        let (ra, rb) = (self.ra, self.rb);
        let (big, zc) = (self.reach(), self.z_crown());
        let (cx, y0, h) = (LONG - rb, B - rb, zc - ZC);
        let tol = 1e-14;
        let lift = |t: f64| (big * big - t * t).max(0.0).ppowf(1.5) / 3.0;
        // The crown run's spandrel inside the ball.
        let s = SideRound::new(rb);
        let reach_out = |phi: f64| {
            let (sin, cos) = phi.psin_cos();
            let side = rb / cos;
            let p = y0 * cos + h * sin;
            let crown_hit = -p + (p * p + RC * RC - (RC - rb) * (RC - rb)).sqrt();
            side.min(crown_hit)
        };
        let edge = (z_edge() - zc).patan2(B - y0);
        let along_in = [(0.0, edge), (edge, s.gamma)]
            .iter()
            .map(|&(a, b)| ballpath::adaptive(&|phi| lift(rb) - lift(reach_out(phi)), a, b, tol))
            .sum::<f64>();
        // The end run: over its spandrel in the plane z = const, about (L − r_b, b − r_b).
        let end_run = |inside: bool| {
            let ray = |psi: f64| {
                let (sin, cos) = psi.psin_cos();
                let out = rb / cos.max(sin);
                let height = |t: f64| self.top(cx + t * cos, y0 + t * sin).min(zc);
                let f = |t: f64| {
                    let low = if inside {
                        (zc - (big * big - t * t).max(0.0).sqrt()).max(0.0)
                    } else {
                        0.0
                    };
                    (height(t) - low).max(0.0) * t
                };
                let g = |t: f64| self.top(cx + t * cos, y0 + t * sin) - zc;
                let mut cuts = vec![rb];
                if (g(rb) > 0.0) != (g(out) > 0.0)
                    && let Some(t) = crate::swept::brent(g, rb, out, 1e-16)
                {
                    cuts.push(t);
                }
                cuts.push(out);
                cuts.windows(2)
                    .map(|w| ballpath::adaptive(&f, w[0], w[1], tol))
                    .sum::<f64>()
            };
            let corner = std::f64::consts::FRAC_PI_4;
            ballpath::adaptive(&ray, 0.0, corner, tol)
                + ballpath::adaptive(&ray, corner, FRAC_PI_2, tol)
        };
        let (down, down_in) = (end_run(false), end_run(true));
        // The quadrant past the turn: the bar's share, the crown's height over z_c taken in
        // y in closed form, the end's round's past x = L − r_a, less the ball's octant.
        let over = |rho: f64| {
            let reach = (rho * rho - h * h).max(0.0).sqrt().min(B);
            if reach <= y0 {
                return 0.0;
            }
            let strip =
                |y: f64| 0.5 * (y * (rho * rho - y * y).sqrt() + rho * rho * (y / rho).pasin());
            strip(reach) - strip(y0) - h * (reach - y0)
        };
        let ring = ballpath::adaptive(
            &|u| {
                let (_, cos) = u.psin_cos();
                over(RC - ra + ra * cos) * ra * cos
            },
            0.0,
            FRAC_PI_2,
            tol,
        );
        let corner = (rb - ra) * over(RC) + ring - PI * rb.ppowi(3) / 6.0;
        // The bar inside the ball, column by column, for y in [0, b].
        let column = |x: f64, y: f64| {
            let w2 = big * big - (x - cx).powi(2) - (y - y0).powi(2);
            if w2 <= 0.0 {
                return 0.0;
            }
            let w = w2.sqrt();
            (self.top(x, y).min(zc + w) - (zc - w).max(0.0)).max(0.0)
        };
        let slice = |x: f64| {
            let half = (big * big - (x - cx).powi(2)).max(0.0).sqrt();
            let (lo, hi) = ((y0 - half).max(0.0), (y0 + half).min(B));
            if hi <= lo {
                return 0.0;
            }
            // Where the ball's top meets the bar's.
            let g = |y: f64| {
                let w2 = big * big - (x - cx).powi(2) - (y - y0).powi(2);
                self.top(x, y) - zc - w2.max(0.0).sqrt()
            };
            let mut cuts = vec![lo];
            let n = 16;
            for i in 0..n {
                let (a, b) = (
                    lo + (hi - lo) * i as f64 / n as f64,
                    lo + (hi - lo) * (i + 1) as f64 / n as f64,
                );
                if (g(a) > 0.0) != (g(b) > 0.0)
                    && let Some(y) = crate::swept::brent(g, a, b, 1e-16)
                {
                    cuts.push(y);
                }
            }
            cuts.push(hi);
            cuts.windows(2)
                .map(|w| ballpath::adaptive(&|y| column(x, y), w[0], w[1], tol))
                .sum::<f64>()
        };
        let start = cx - big;
        let bar_in = ballpath::adaptive(&slice, start, LONG - ra, 1e-13)
            + ballpath::adaptive(
                &|u| {
                    let (sin, cos) = u.psin_cos();
                    slice(LONG - ra + ra * sin) * ra * cos
                },
                0.0,
                FRAC_PI_2,
                1e-13,
            );
        [along_in, down, down_in, corner, bar_in]
    }

    /// The volumes, the least and the most an acceptable result holds and what it holds
    /// outside the balls about the turns. The bar as the first two calls left it, less on each
    /// side the crown run's spandrel to the turn, the end run's below it and the quadrant's
    /// share, is the least; the most adds back what those take inside the ball; outside the
    /// balls is the least less what it holds inside them.
    pub(super) fn wide_volumes(&self) -> (f64, f64, f64) {
        let (v0, _) = Bar::base_measures();
        let (vw, _) = self.a().walls();
        let first = v0 + vw - self.a().ring_volume();
        let [along_in, down, down_in, corner, bar_in] = self.side_volumes();
        let along = SideRound::new(self.rb).area * (LONG - self.rb);
        let least = first - 2.0 * (along + down + corner);
        let taken_in = along_in + down_in + corner;
        let most = least + 2.0 * taken_in;
        let outside = least - 2.0 * (bar_in - taken_in);
        (least, most, outside)
    }

    /// The case's figures: the balls about the turns, the volumes, contacts where the exact
    /// runs touch their faces short of those balls, slivers the runs take, and the limits.
    pub(super) fn wide_sound(&self) -> Sound {
        let rb = self.rb;
        let (big, zc) = (self.reach(), self.z_crown());
        let (least, most, outside) = self.wide_volumes();
        let s = SideRound::new(rb);
        // Along the crown well short of the turns, and down the end below them.
        let x = 0.5 * (LONG - rb - big + RH);
        let z = 0.5 * (zc - big);
        let mut contacts = Vec::new();
        let mut away = Vec::new();
        for sg in [1.0, -1.0] {
            let n_crown = {
                let (y, z) = (s.on_crown[0], s.on_crown[1] - ZC);
                let l = y.hypot(z);
                [0.0, sg * y / l, z / l]
            };
            contacts.push(([x, sg * B, zc], [0.0, sg, 0.0]));
            contacts.push(([x, sg * s.on_crown[0], s.on_crown[1]], n_crown));
            contacts.push(([LONG - rb, sg * B, z], [0.0, sg, 0.0]));
            contacts.push(([LONG, sg * (B - rb), z], [1.0, 0.0, 0.0]));
            let k = 0.02;
            away.push([x, sg * (B - k), z_edge() - k]);
            away.push([LONG - k, sg * (B - k), z]);
        }
        Sound {
            zone: Some(self.zone()),
            outside,
            least,
            most,
            betti: [1, 0, 0],
            contacts,
            away,
            limits: Some(Limits::Opened {
                inner: Box::new(self.pivot()),
                first: Box::new(self.first()),
                zone: Box::new(self.zone()),
            }),
            ..Default::default()
        }
    }
}

/// `fillets/crowned-bar-on-a-hub` with the crown's side rounds past the end's, by a hair
/// (`10⁻⁵` of it, past the limit's `10·ε` margin) or by 10% to 40%: their chain runs on across
/// the end's round and down the end, and turns there more tightly than its ball, so the call is
/// built and judged as [`TwoCalls::wide_sound`] says (sound).
pub(super) fn crowned_bar_wider(rg: &mut Rng) -> Drawn {
    let ra = 0.8;
    let rb = if rg.next_u64().is_multiple_of(2) {
        ra * (1.0 + 1e-5)
    } else {
        ra * rg.range(1.1, 1.4)
    };
    let c = TwoCalls { rw: 0.8, ra, rb };
    let base = Bar::base();
    let exact = Exact {
        chain: Some(three_calls(rg, &c)),
        variant: Some("fillets/crowned-bar-on-a-hub"),
        sound: Some(c.wide_sound()),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The two-call results, volume then area, in the order of `TWOS`.
const TWO_FIGURES: [[f64; 2]; 4] = [
    [340.3993903369317, 368.0078827631189],
    [339.57319728710837, 366.20130239176547],
    [338.31485417764094, 364.1709208831893],
    [338.3148481643919, 364.1709122477282],
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::ballpath::{add, cross, mul, norm, sub};

    /// The wider side rounds' volumes against cells of the bar on the side y > 0, whose sides
    /// lie on the planes y = 0, y = b and x = L: what the balls leave is drawn there in closed
    /// form, the crown run's spandrel to the turn, the end run's below it and the quadrant past
    /// it less the still ball, and the truths the case is judged by agree with it point for
    /// point. The still ball lies in the bar as the first two calls left it, the quadrant past the
    /// turn in the ball about it, and every contact and away point outside those balls.
    #[test]
    fn the_wider_side_rounds_are_held_between_their_limits() {
        for rb in [0.8 * (1.0 + 1e-5), 0.8 * 1.25, 0.8 * 1.4] {
            let c = TwoCalls {
                rw: 0.8,
                ra: 0.8,
                rb,
            };
            let (first, pivot, big) = (c.first(), c.pivot(), c.reach());
            let p = c.turn(1.0);
            let (y0, cx, zc) = (p[1], p[0], p[2]);
            let gamma = SideRound::new(rb).gamma;
            let in_ball = |q: Vec3| (0..3).map(|a| (q[a] - p[a]).powi(2)).sum::<f64>() < big * big;
            let in_bar = |q: Vec3| {
                q[0] <= LONG && q[1].abs() <= B && q[2] >= 0.0 && q[2] <= c.top(q[0], q[1])
            };
            let gone = |q: Vec3| {
                let (dx, dy, dz) = (q[0] - cx, q[1].abs() - y0, q[2] - zc);
                let a = dz.atan2(dy);
                let along = dx <= 0.0 && a >= 0.0 && a <= gamma && dy * dy + dz * dz > rb * rb;
                let down = dx >= 0.0 && dy >= 0.0 && dz <= 0.0 && dx * dx + dy * dy > rb * rb;
                let corner =
                    dx >= 0.0 && dy >= 0.0 && dz >= 0.0 && dx * dx + dy * dy + dz * dz > rb * rb;
                along || down || corner
            };
            let [_, down, _, corner, bar_in] = c.side_volumes();
            let (least, most, outside) = c.wide_volumes();
            let taken_in = (most - least) / 2.0;
            let n = 200;
            let h = B / n as f64;
            let nx = ((rb + big) / h).ceil() as usize;
            let nz = ((ZC + RC) / h).ceil() as usize;
            let (mut bar, mut taken, mut whole) = (0.0, 0.0, 0.0);
            for i in 0..nx {
                for j in 0..n {
                    for l in 0..nz {
                        let q = [
                            LONG - h * (i as f64 + 0.5),
                            h * (j as f64 + 0.5),
                            h * (l as f64 + 0.5),
                        ];
                        if !in_bar(q) {
                            continue;
                        }
                        let (g, b) = (gone(q), in_ball(q));
                        bar += f64::from(u8::from(b));
                        taken += f64::from(u8::from(g && b));
                        whole += f64::from(u8::from(g));
                    }
                }
            }
            let cell = h * h * h;
            let along = SideRound::new(rb).area * (nx as f64 * h - rb);
            for (got, want, tol, what) in [
                (bar * cell, bar_in, 5e-4, "bar"),
                (taken * cell, taken_in, 3e-3, "taken"),
                (whole * cell, along + down + corner, 3e-3, "whole"),
            ] {
                assert!(
                    (got - want).abs() < tol * want,
                    "{rb} {what}: {got} against {want}"
                );
            }
            assert!(least <= most && outside <= least, "{rb}");
            let mut rng = Rng::new(9);
            for _ in 0..20000 {
                let q = [
                    rng.range(cx - big, LONG + 0.2),
                    rng.range(-B - 0.2, B + 0.2),
                    rng.range(0.0, ZC + RC),
                ];
                assert_eq!(first.contains(q), in_bar(q), "{rb}: {q:?} of the bar");
                assert_eq!(pivot.contains(q), in_bar(q) && !gone(q), "{rb}: {q:?} left");
            }
            for _ in 0..4000 {
                let d = [0, 1, 2].map(|_| rng.range(-1.0, 1.0));
                if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > 1.0 {
                    continue;
                }
                let q = [0, 1, 2].map(|a| p[a] + d[a] * rb * 0.999);
                assert!(first.contains(q), "{rb}: {q:?} of the still ball");
                let e = [
                    p[0] + rb * d[0].abs(),
                    p[1] + rb * d[1].abs(),
                    p[2] + 2.0 * d[2].abs(),
                ];
                if in_bar(e) {
                    assert!(in_ball(e), "{rb}: {e:?} of the quadrant");
                }
            }
            let sound = c.wide_sound();
            let zone = c.zone();
            assert!(
                sound
                    .contacts
                    .iter()
                    .all(|q| !crate::oracle::contains(&zone, q.0))
            );
            assert!(
                sound
                    .away
                    .iter()
                    .all(|&q| !crate::oracle::contains(&zone, q))
            );
            assert!(sound.away.iter().all(|&q| in_bar(q) && gone(q)));
        }
    }
    /// `∫ f(t)·t dt` over each ray from `c` at the angle a from `e0` toward `e1`, a in
    /// [0, g], out from `r` to where `holds` stops holding, found by halving: a plane region's
    /// measure in polar coordinates.
    fn polar(
        c: [f64; 2],
        e0: [f64; 2],
        e1: [f64; 2],
        r: f64,
        g: f64,
        holds: &dyn Fn([f64; 2]) -> bool,
        from: &dyn Fn(f64, [f64; 2]) -> f64,
    ) -> f64 {
        let ray = |a: f64| {
            let d = [
                e0[0] * a.cos() + e1[0] * a.sin(),
                e0[1] * a.cos() + e1[1] * a.sin(),
            ];
            let at = |t: f64| [c[0] + t * d[0], c[1] + t * d[1]];
            let (mut lo, mut hi) = (r * (1.0 + 1e-12), 4.0 * r + 1.0);
            for _ in 0..200 {
                let mid = 0.5 * (lo + hi);
                if holds(at(mid)) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let start = from(a, d).max(r);
            ((lo * lo - start * start) / 2.0).max(0.0)
        };
        // Split where the ray's far end turns a corner, found by halving the end's jump.
        let n = 64;
        (0..n)
            .map(|i| {
                ballpath::adaptive(
                    &ray,
                    g * i as f64 / n as f64,
                    g * (i + 1) as f64 / n as f64,
                    1e-16,
                )
            })
            .sum()
    }

    /// The spandrels in closed form against the plane's own measure of where they hold.
    #[test]
    fn the_spandrels_are_their_measure() {
        for r in [0.4, 0.7, 1.0] {
            let s = SideRound::new(r);
            let got = polar(
                s.c,
                [1.0, 0.0],
                [0.0, 1.0],
                r,
                s.gamma,
                &|p| s.holds(p),
                &|_, _| 0.0,
            );
            assert!((got - s.area).abs() < 1e-9, "{r}: {got} against {}", s.area);
        }
        for rw in [0.5, 0.8] {
            let w = WallRound::new(rw);
            let got = polar(
                w.c,
                [0.0, -1.0],
                [-1.0, 0.0],
                rw,
                w.gamma,
                &|p| w.holds(p),
                &|_, _| 0.0,
            );
            assert!(
                (got - w.area).abs() < 1e-9,
                "{rw}: {got} against {}",
                w.area
            );
        }
    }

    /// What the one call takes by slices square to x: short of the end's round each slice
    /// holds the two spandrels; past it the band the ring takes at that x as well, less where
    /// it meets them, measured in polar coordinates about the side round's ball.
    #[test]
    fn the_one_call_takes_the_same_by_slices() {
        for c in BARS {
            let r = c.r;
            let s = SideRound::new(r);
            let slice = |x: f64| {
                let d = x - (LONG - r);
                let low = RC - r + (r * r - d * d).max(0.0).sqrt();
                let band = ballpath::adaptive(&|rho| 2.0 * (B / rho).asin() * rho, low, RC, 1e-15);
                // Along each ray ρ grows: the part past ρ = low.
                let from = |_: f64, u: [f64; 2]| {
                    let q = [s.c[0], s.c[1] - ZC];
                    ballpath::quadratic(
                        1.0,
                        2.0 * (q[0] * u[0] + q[1] * u[1]),
                        q[0] * q[0] + q[1] * q[1] - low * low,
                    )
                    .last()
                    .copied()
                    .unwrap_or(0.0)
                };
                let both = polar(
                    s.c,
                    [1.0, 0.0],
                    [0.0, 1.0],
                    r,
                    s.gamma,
                    &|p| s.holds(p),
                    &from,
                );
                2.0 * s.area + band - 2.0 * both
            };
            // The band begins as √ of the distance past the end's round's start: x = L − r + r·sin u.
            let past = ballpath::adaptive(
                &|u| slice(LONG - r + r * u.sin()) * r * u.cos(),
                0.0,
                FRAC_PI_2,
                1e-11,
            );
            let sliced = (LONG - r) * 2.0 * s.area + past;
            let v = c.one_call_volume();
            eprintln!("{r}: {v:.12} by slices {sliced:.12}");
            assert!((v - sliced).abs() < 1e-9, "{r}: {v} against {sliced}");
        }
    }

    /// Every face measured on the suite's own membership against its closed form, and the
    /// result's area put together from them.
    #[test]
    fn the_area_is_the_sum_of_its_faces_measured_one_by_one() {
        for c in BARS {
            let t = c.truth();
            let r = c.r;
            let w = WallRound::new(c.rw);
            let s = SideRound::new(r);
            let (_, base) = Bar::base_faces();
            let [crown, side, end, back, side_round, ring_round] = c.one_call_faces();
            let wall_strip = (w.c[0] - w.corner[0]) * H;
            let plane = |o: Vec3, e1: Vec3, e2: Vec3, size: [f64; 2], n: Vec3| {
                ballpath::face_patch(
                    &t,
                    &|u, v| add(add(o, mul(e1, u)), mul(e2, v)),
                    &|_, _| n,
                    &|_| 1.0,
                    size,
                )
            };
            let (ex, ey, ez) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
            let rad = |p: f64| [p.cos(), p.sin(), 0.0];
            let faces: Vec<(&str, f64, f64)> = vec![
                (
                    "bottom",
                    plane([-5.0, -5.0, 0.0], ex, ey, [20.0, 10.0], [0.0, 0.0, -1.0]),
                    base[0] + 2.0 * w.area,
                ),
                (
                    "hub top",
                    plane([-5.0, -5.0, H], ex, ey, [20.0, 10.0], ez),
                    base[2] + 2.0 * w.area,
                ),
                (
                    "hub side",
                    ballpath::face_patch(
                        &t,
                        &|p, z| [RH * p.cos(), RH * p.sin(), z],
                        &|p, _| rad(p),
                        &|_| RH,
                        [2.0 * PI, H],
                    ),
                    base[1] - 2.0 * RH * w.hub_angle * H,
                ),
                (
                    "side +",
                    plane([-1.0, B, 0.0], ex, ez, [16.0, 6.0], ey),
                    base[3] - wall_strip + side / 2.0,
                ),
                (
                    "side −",
                    plane([-1.0, -B, 0.0], ex, ez, [16.0, 6.0], [0.0, -1.0, 0.0]),
                    base[3] - wall_strip + side / 2.0,
                ),
                (
                    "back",
                    plane([0.0, -2.0, 0.0], ey, ez, [4.0, 6.0], [-1.0, 0.0, 0.0]),
                    base[4] + back,
                ),
                (
                    "end",
                    plane([LONG, -2.0, 0.0], ey, ez, [4.0, 6.0], ex),
                    base[5] + end,
                ),
                (
                    "crown",
                    ballpath::face_patch(
                        &t,
                        &|p, x| [x - 1.0, RC * (p - 0.6).sin(), ZC + RC * (p - 0.6).cos()],
                        &|p, _| [0.0, (p - 0.6).sin(), (p - 0.6).cos()],
                        &|_| RC,
                        [1.2, 16.0],
                    ),
                    base[6] + crown,
                ),
                (
                    "walls' rounds",
                    (0..2)
                        .map(|k| {
                            let sg = if k == 0 { 1.0 } else { -1.0 };
                            ballpath::face_patch(
                                &t,
                                &|a, z| {
                                    let d = [-(a.sin()), -(a.cos())];
                                    [w.c[0] + c.rw * d[0], sg * (w.c[1] + c.rw * d[1]), z]
                                },
                                &|a, _| [a.sin(), sg * a.cos(), 0.0],
                                &|_| c.rw,
                                [w.gamma, H],
                            )
                        })
                        .sum(),
                    2.0 * c.rw * w.gamma * H,
                ),
                (
                    "side rounds",
                    (0..2)
                        .map(|k| {
                            let sg = if k == 0 { 1.0 } else { -1.0 };
                            ballpath::face_patch(
                                &t,
                                &|a, x| {
                                    [x - 1.0, sg * (s.c[0] + r * a.cos()), s.c[1] + r * a.sin()]
                                },
                                &|a, _| [0.0, sg * a.cos(), a.sin()],
                                &|_| r,
                                [s.gamma, 16.0],
                            )
                        })
                        .sum(),
                    side_round,
                ),
                (
                    "end's round",
                    ballpath::face_patch(
                        &t,
                        &|p, beta| {
                            let rho = RC - r + r * beta.sin();
                            let p = p - 0.8;
                            [LONG - r + r * beta.cos(), rho * p.sin(), ZC + rho * p.cos()]
                        },
                        &|p, beta| {
                            let p = p - 0.8;
                            [beta.cos(), beta.sin() * p.sin(), beta.sin() * p.cos()]
                        },
                        &|beta| r * (RC - r + r * beta.sin()),
                        [1.6, FRAC_PI_2],
                    ),
                    ring_round,
                ),
            ];
            let mut total = 0.0;
            let mut off = Vec::new();
            for (name, got, want) in faces {
                eprintln!("{r} {name}: {got:.6} against {want:.6}");
                if (got - want).abs() >= 5e-3 {
                    off.push(format!("{r} {name}: {got} against {want}"));
                }
                total += want;
            }
            assert!(off.is_empty(), "{off:?}");
            let (_, a) = c.measures();
            assert!((a - total).abs() < 1e-9, "{a} against {total}");
        }
    }

    #[test]
    fn the_bar_figures_are_the_rounds_own() {
        for (c, want) in BARS.iter().zip(BAR_FIGURES) {
            let (v, a) = c.measures();
            assert!(
                (v - want[0]).abs() < 1e-9 && (a - want[1]).abs() < 1e-9,
                "{c:?}: {v} {a}"
            );
        }
        for (c, want) in TWOS.iter().zip(TWO_FIGURES) {
            let (v, a) = c.measures();
            assert!(
                (v - want[0]).abs() < 1e-9 && (a - want[1]).abs() < 1e-9,
                "{c:?}: {v} {a}"
            );
        }
    }

    #[test]
    #[ignore = "prints the figures for the table"]
    fn print_bar_figures() {
        for c in BARS {
            let (v, a) = c.measures();
            eprintln!("[{v:?}, {a:?}],");
        }
        for c in TWOS {
            let (v, a) = c.measures();
            eprintln!("two [{v:?}, {a:?}],");
        }
    }

    /// The distance from `p` to the centres a ball of `rb` may take inside the bar as the end's
    /// round left it, on the side y > 0: a convex set, the slab y ≤ b − r_b and the solid of
    /// revolution about the crown's axis whose meridian is the corner of the end and the crown,
    /// rounded r_a, drawn in by r_b. Its nearest point is the nearest of the solid of revolution's,
    /// or of the slab's, if that lies in the other; else it lies on their meeting, the line of
    /// centres. Found without the path: in the meridian plane, and by search along the line.
    fn reach(c: &TwoCalls, p: Vec3) -> f64 {
        let (ra, rb) = (c.ra, c.rb);
        let (xa, rho_a, k, y0) = (LONG - ra, RC - ra, ra - rb, B - rb);
        let meridian = |x: f64, rho: f64| {
            if x > xa && rho > rho_a {
                let (dx, dr) = (x - xa, rho - rho_a);
                let n = dx.hypot(dr);
                if n > k {
                    return (xa + dx * k / n, rho_a + dr * k / n);
                }
                (x, rho)
            } else {
                (x.min(LONG - rb), rho.min(RC - rb))
            }
        };
        let rho = p[1].hypot(p[2] - ZC);
        let (qx, qr) = meridian(p[0], rho);
        let inside = qx == p[0] && qr == rho;
        if inside && p[1] <= y0 {
            return 0.0;
        }
        if qr * p[1] / rho <= y0 {
            return (p[0] - qx).hypot(rho - qr);
        }
        let r0 = y0.hypot(p[2] - ZC);
        if meridian(p[0], r0) == (p[0], r0) {
            return p[1] - y0;
        }
        let z_of = |rho: f64| ZC + (rho * rho - y0 * y0).sqrt();
        let to =
            |x: f64, z: f64| ((p[0] - x).powi(2) + (p[1] - y0).powi(2) + (p[2] - z).powi(2)).sqrt();
        let along = to(p[0].min(xa), z_of(RC - rb));
        let down = to(LONG - rb, p[2].min(z_of(rho_a)));
        let arc = |b: f64| to(xa + k * b.sin(), z_of(rho_a + k * b.cos()));
        let n = 32;
        let best = (0..=n)
            .map(|i| FRAC_PI_2 * i as f64 / n as f64)
            .min_by(|a, b| arc(*a).total_cmp(&arc(*b)))
            .unwrap();
        let step = FRAC_PI_2 / n as f64;
        let (across, _) =
            ballpath::minimum(&arc, (best - step).max(0.0), (best + step).min(FRAC_PI_2));
        along
            .min(down)
            .min(across)
            .min(arc(0.0))
            .min(arc(FRAC_PI_2))
    }

    /// What the second later call takes near the end, x ≥ L − r_a and z ≥ 3.5, measured as
    /// what of the bar, as the end's round left it, no ball of r_b inside it reaches: a rolling
    /// ball's round of convex edges is where such balls reach. By slices square to y: at each
    /// (x, z) the run of y from where `reach` passes r_b to the bar's side or its crown.
    #[test]
    fn the_second_call_takes_what_no_ball_inside_reaches() {
        let z_lo = 3.5;
        for c in TWOS {
            let (ra, rb) = (c.ra, c.rb);
            let (xa, y0) = (LONG - ra, B - rb);
            let run = |x: f64, z: f64| {
                let d = x - xa;
                let rho_max = if d <= 0.0 {
                    RC
                } else {
                    RC - ra + (ra * ra - d * d).max(0.0).sqrt()
                };
                let dz = z - ZC;
                if rho_max <= dz {
                    return 0.0;
                }
                let top = B.min((rho_max * rho_max - dz * dz).sqrt());
                // At y ≤ b − r_b the bar's points lie within r_b of a centre.
                let gone = |y: f64| reach(&c, [x, y, z]) > rb;
                if top <= y0 || !gone(top) {
                    return 0.0;
                }
                let (mut lo, mut hi) = (y0, top);
                assert!(!gone(lo));
                for _ in 0..60 {
                    let m = 0.5 * (lo + hi);
                    if gone(m) {
                        hi = m;
                    } else {
                        lo = m;
                    }
                }
                top - 0.5 * (lo + hi)
            };
            let got = ballpath::adaptive(
                &|z| ballpath::adaptive(&|x| run(x, z), xa, LONG, 1e-10),
                z_lo,
                ZC + RC,
                1e-9,
            );
            let s = SideRound::new(rb);
            let want = c.second_volume() - s.area * (LONG - ra) - spandrel(rb) * z_lo;
            eprintln!("{rb}: {got:.12} against {want:.12}");
            assert!((got - want).abs() < 1e-8, "{rb}: {got} against {want}");
        }
    }

    /// A hair under r_a the second call takes what it takes at r_a, to the hair.
    #[test]
    fn a_hair_under_the_limit_is_the_limit() {
        let (a, b) = (TWOS[2].measures(), TWOS[3].measures());
        assert!(
            (a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5,
            "{a:?} {b:?}"
        );
    }

    /// Every face of the two-call results measured on the suite's own membership against its
    /// share of the area.
    #[test]
    fn the_two_call_area_is_the_sum_of_its_faces_measured_one_by_one() {
        // Below the limit and at it; a hair under it is the limit's, to the hair.
        for c in [TWOS[0], TWOS[3]] {
            let t = c.truth();
            let (ra, rb) = (c.ra, c.rb);
            let w = WallRound::new(c.rw);
            let s = SideRound::new(rb);
            let (_, base) = Bar::base_faces();
            let [crown_a, end_a, sides_a, ring_a] = c.first_faces();
            let [side_b, crown_b, end_b, ring_b, back_b, bottom_b, round_b] = c.second_faces();
            let wall_strip = (w.c[0] - w.corner[0]) * H;
            let plane = |o: Vec3, e1: Vec3, e2: Vec3, size: [f64; 2], n: Vec3| {
                ballpath::face_patch(
                    &t,
                    &|u, v| add(add(o, mul(e1, u)), mul(e2, v)),
                    &|_, _| n,
                    &|_| 1.0,
                    size,
                )
            };
            let (ex, ey, ez) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
            let (zp, z2) = (c.z_crown(), c.z_turn());
            // The second round on the side y > 0, piece by piece.
            let along = ballpath::face_patch(
                &t,
                &|a, x| [x - 1.0, s.c[0] + rb * a.cos(), s.c[1] + rb * a.sin()],
                &|a, _| [0.0, a.cos(), a.sin()],
                &|_| rb,
                [s.gamma, LONG - ra + 1.0],
            );
            let down = ballpath::face_patch(
                &t,
                &|a, z| [LONG - rb + rb * a.cos(), y0(rb) + rb * a.sin(), z],
                &|a, _| [a.cos(), a.sin(), 0.0],
                &|_| rb,
                [FRAC_PI_2, z2],
            );
            // A hair under r_a the turn is a hair long: its round is the limit's, to the hair,
            // as `a_hair_under_the_limit_is_the_limit` checks, and measured there.
            let turn = if ra - rb < 1e-3 && rb < ra {
                let path = c.path(1.0, 0.0, 0.0);
                let p = path.pieces[1];
                ballpath::round_area(&ballpath::Path::new(vec![p], path.at(1, p.t0).c), rb, 1e-13)
            } else if rb < ra {
                let path = c.path(1.0, 0.0, 0.0);
                let p = path.pieces[1];
                let at = |a: f64, v: f64| {
                    let k = path.at(1, p.t0 + v);
                    let (e2, th) = ballpath::frame(k.d1, k.d2);
                    let d = add(mul(k.d1, (a * th).cos()), mul(e2, (a * th).sin()));
                    (add(k.c, mul(d, rb)), d)
                };
                let h = 1e-6;
                let element = |a: f64, v: f64| {
                    let da = sub(at((a + h).min(1.0), v).0, at((a - h).max(0.0), v).0);
                    let da = mul(da, 1.0 / ((a + h).min(1.0) - (a - h).max(0.0)));
                    let (v0, v1) = ((v - h).max(0.0), (v + h).min(p.t1 - p.t0));
                    let dv = mul(sub(at(a, v1).0, at(a, v0).0), 1.0 / (v1 - v0));
                    norm(cross(da, dv))
                };
                ballpath::region(
                    &|a, v| {
                        let (q, d) = at(a, v);
                        let e = mul(d, 1e-9);
                        t.contains(sub(q, e)) && !t.contains(add(q, e))
                    },
                    &element,
                    [1.0, p.t1 - p.t0],
                )
            } else {
                ballpath::face_patch(
                    &t,
                    &|th, ph| {
                        let d = [ph.sin() * th.cos(), ph.sin() * th.sin(), ph.cos()];
                        add([LONG - rb, y0(rb), zp], mul(d, rb))
                    },
                    &|th, ph| [ph.sin() * th.cos(), ph.sin() * th.sin(), ph.cos()],
                    &|ph| rb * rb * ph.sin(),
                    [FRAC_PI_2, FRAC_PI_2],
                )
            };
            let faces: Vec<(&str, f64, f64)> = vec![
                (
                    "bottom",
                    plane([-5.0, -5.0, 0.0], ex, ey, [20.0, 10.0], [0.0, 0.0, -1.0]),
                    base[0] + 2.0 * w.area + 2.0 * bottom_b,
                ),
                (
                    "side +",
                    plane([-1.0, B, 0.0], ex, ez, [16.0, 6.0], ey),
                    base[3] - wall_strip + sides_a / 2.0 + side_b,
                ),
                (
                    "back",
                    plane([0.0, -2.0, 0.0], ey, ez, [4.0, 6.0], [-1.0, 0.0, 0.0]),
                    base[4] + 2.0 * back_b,
                ),
                (
                    "end",
                    plane([LONG, -2.0, 0.0], ey, ez, [4.0, 6.0], ex),
                    base[5] + end_a + 2.0 * end_b,
                ),
                (
                    "crown",
                    ballpath::face_patch(
                        &t,
                        &|p, x| [x - 1.0, RC * (p - 0.6).sin(), ZC + RC * (p - 0.6).cos()],
                        &|p, _| [0.0, (p - 0.6).sin(), (p - 0.6).cos()],
                        &|_| RC,
                        [1.2, 16.0],
                    ),
                    base[6] + crown_a + 2.0 * crown_b,
                ),
                (
                    "end's round",
                    ballpath::face_patch(
                        &t,
                        &|p, beta| {
                            let rho = RC - ra + ra * beta.sin();
                            let p = p - 0.8;
                            [
                                LONG - ra + ra * beta.cos(),
                                rho * p.sin(),
                                ZC + rho * p.cos(),
                            ]
                        },
                        &|p, beta| {
                            let p = p - 0.8;
                            [beta.cos(), beta.sin() * p.sin(), beta.sin() * p.cos()]
                        },
                        &|beta| ra * (RC - ra + ra * beta.sin()),
                        [1.6, FRAC_PI_2],
                    ),
                    ring_a + 2.0 * ring_b,
                ),
                ("second round, one side", along + turn + down, round_b),
            ];
            let mut off = Vec::new();
            for (name, got, want) in faces {
                eprintln!("{rb} {name}: {got:.6} against {want:.6}");
                if (got - want).abs() >= 5e-3 {
                    off.push(format!("{rb} {name}: {got} against {want}"));
                }
            }
            assert!(off.is_empty(), "{off:?}");
            // The faces the later calls leave alone are the one call's, checked there.
            let (_, a) = c.measures();
            let (_, a0) = Bar::base_measures();
            let (_, aw) = c.a().walls();
            let changed = crown_a
                + end_a
                + sides_a
                + ring_a
                + 2.0 * (side_b + crown_b + end_b + ring_b + back_b + bottom_b + round_b);
            assert!((a - (a0 + aw + changed)).abs() < 1e-9);
        }
    }

    fn y0(rb: f64) -> f64 {
        B - rb
    }
}
