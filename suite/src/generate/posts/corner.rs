//! The corners of a post's rounded feet. Near each end of a wall's foot the ball's contact on the
//! wall, wider about the turning axis than the edge, reaches the post's upright corner edge
//! before the foot edge ends; from there, by the rim rule of `fillet`, the ball rides that convex
//! edge, touching it and the sphere, its centre on the curve where the cylinder of the radius
//! about the corner edge meets the sphere of `R + r` about the ball's centre. Where the side wall
//! is rounded too, at the same radius in the same call, the corner table's row for two named
//! edges of one convexity and a sharp third of the other has the ball roll round the corner edge
//! on that same curve onto the side wall's round. Where the side is not rounded, the ride ends
//! where the ball meets the side wall's plane at the corner edge: any run on past that lies
//! beyond the side face, which cuts it. A wall whose contact stays on it to its edge's end (the
//! side face on the near side of the turning axis) rides nothing: its round runs on and the side
//! face cuts it.
//!
//! Each corner is worked in its own frame: the post at `X ≥ x0`, `Y ≤ y1`, the ball about the
//! origin, the rounded wall A the plane `X = x0` and the side B the plane `Y = y1`. The corner's
//! piece of the fill, between two planes through the origin where each wall's round is still the
//! turned one, is found by the divergence theorem, `V = ⅓ ∮ p·n dA` (the planes through the
//! origin add nothing): the sphere's patch at `p·n = −R`, each wall's at its distance, the side's
//! cut at `y1`, and the ball's canal surface, whose element is `r(|C′| − r m·C″/|C′|)`
//! (M. P. do Carmo, *Differential Geometry of Curves and Surfaces*, 1976, §2-8) with
//! `p·n = −(C·m + r)`. The sphere's patch is `R ∬ dx dθ` in the coordinates `x` and the angle
//! about the X axis (Archimedes' hat-box theorem), by Green's theorem round its outline; the cut
//! on the side's plane by Green's theorem round its outline.

use super::*;
use crate::swept::{Section, Spine, Sweep};

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// `∫ s·acos(a/s) ds`: `(s²/2)·acos(a/s) − (a/2)·√(s² − a²)`.
fn wall_antiderivative(s: f64, a: f64) -> f64 {
    s * s / 2.0 * (a / s).clamp(-1.0, 1.0).pacos() - a / 2.0 * (s * s - a * a).max(0.0).sqrt()
}

/// The unit vector of `d2` square to the unit `d1`, and the angle from `d1` to `d2`.
fn arc(d1: Vec3, d2: Vec3) -> (Vec3, f64) {
    let k = dot(d1, d2).clamp(-1.0, 1.0);
    let w = sub(d2, scale(d1, k));
    (scale(w, 1.0 / norm(w)), k.pacos())
}

/// A ball of radius `r` whose centre runs on a spine `C` with derivatives `c1`, `c2`, over the arc
/// of its characteristic circle from `d1` through `t` toward `e2`, `t` from 0 to `upto`: the area
/// it sweeps and the integral of `p·n` over it, `n` the normal out of the fill (into the ball),
/// each per unit of the spine's parameter. With `m = cos t d1 + sin t e2`, `∫ m dt` and
/// `∫ m mᵀ dt` are elementary.
fn canal(r: f64, c: Vec3, c1: Vec3, c2: Vec3, d1: Vec3, e2: Vec3, upto: f64) -> (f64, f64) {
    let sp = norm(c1);
    let (s, co) = upto.psin_cos();
    let im = [0, 1, 2].map(|k| s * d1[k] + (1.0 - co) * e2[k]);
    let s2 = (2.0 * upto).psin();
    let a = upto / 2.0 + s2 / 4.0;
    let b = upto / 2.0 - s2 / 4.0;
    let g = s * s / 2.0;
    // cᵀ (∫ m mᵀ) c″
    let (cd, ce) = (dot(c, d1), dot(c, e2));
    let (dd, de) = (dot(c2, d1), dot(c2, e2));
    let cmmc = a * cd * dd + b * ce * de + g * (cd * de + ce * dd);
    let imc = dot(im, c2);
    let area = r * (upto * sp - r * imc / sp);
    let pn = -r * (dot(c, im) * sp + r * upto * sp - r / sp * cmmc - r * r / sp * imc);
    (area, pn)
}

/// A post's corner in its own frame, as the module says. `two`: the side is rounded too, at the
/// same radius, in the same call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::generate) struct Corner {
    pub big: f64,
    pub x0: f64,
    pub y1: f64,
    pub r: f64,
    pub two: bool,
}

/// What a corner adds to the result: its piece of the fill's volume, and the change in area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::generate) struct Measures {
    pub volume: f64,
    pub area: f64,
}

impl Corner {
    fn q(&self) -> f64 {
        self.big + self.r
    }

    /// The radii about the X axis of A's centre circle and edge, and about the Y axis of B's.
    fn sc_a(&self) -> f64 {
        (self.q().ppowi(2) - (self.x0 - self.r).ppowi(2)).sqrt()
    }

    fn se_a(&self) -> f64 {
        (self.big * self.big - self.x0 * self.x0).sqrt()
    }

    fn sc_b(&self) -> f64 {
        (self.q().ppowi(2) - (self.y1 + self.r).ppowi(2)).sqrt()
    }

    fn se_b(&self) -> f64 {
        (self.big * self.big - self.y1 * self.y1).sqrt()
    }

    /// The angle about the X axis (from Y toward Z) where A's contact reaches the side's plane,
    /// and where A's edge ends; about the Y axis (from X toward Z), where B's contact reaches A's
    /// plane and where B's edge ends.
    fn ts_a(&self) -> f64 {
        (self.y1 / self.sc_a()).pacos()
    }

    fn te_a(&self) -> f64 {
        (self.y1 / self.se_a()).pacos()
    }

    fn ps_b(&self) -> f64 {
        (self.x0 / self.sc_b()).pacos()
    }

    fn pe_b(&self) -> f64 {
        (self.x0 / self.se_b()).pacos()
    }

    /// Where A's round is still the turned one: from the middle of the wall up to this angle.
    pub fn cut_a(&self) -> f64 {
        self.ts_a().max(self.te_a())
    }

    fn cut_b(&self) -> f64 {
        self.ps_b().min(self.pe_b())
    }

    /// Whether A's contact reaches the side before its edge ends, so that the ball rides.
    pub fn rides(&self) -> bool {
        self.y1 > 0.0
    }

    /// The ride: the ball's centre at `f` from A's round (0) to B's (π/2), with its first and
    /// second derivatives.
    pub fn ride(&self, f: f64) -> (Vec3, Vec3, Vec3) {
        let r = self.r;
        let (s, c) = f.psin_cos();
        let (x, y) = (self.x0 - r * c, self.y1 + r * s);
        let z = (self.q().ppowi(2) - x * x - y * y).sqrt();
        let (dx, dy) = (r * s, r * c);
        let dz = -(x * dx + y * dy) / z;
        let (ddx, ddy) = (r * c, -r * s);
        let ddz = -(dx * dx + x * ddx + dy * dy + y * ddy + dz * dz) / z;
        ([x, y, z], [dx, dy, dz], [ddx, ddy, ddz])
    }

    /// The unit directions from the riding ball's centre to its contacts: the corner edge and the
    /// sphere.
    pub fn ride_sides(&self, f: f64) -> [Vec3; 2] {
        let (s, c) = f.psin_cos();
        let (p, ..) = self.ride(f);
        [[c, -s, 0.0], scale(p, -1.0 / self.q())]
    }

    /// `y1 cos f + x0 sin f`: the sign of how the ride's arc leaves the side's plane at the edge.
    fn h(&self, f: f64) -> f64 {
        self.y1 * f.pcos() + self.x0 * f.psin()
    }

    /// Where the ride's contact on the sphere crosses the side's plane, `sin f = y1/R`, and where
    /// its whole arc has left for the side's far side, `tan f = −y1/x0` (π/2 if `x0 ≥ 0`).
    fn phi_c(&self) -> f64 {
        (self.y1 / self.big).pasin()
    }

    fn phi_0(&self) -> f64 {
        if self.x0 < 0.0 {
            self.y1.patan2(-self.x0)
        } else {
            FRAC_PI_2
        }
    }

    /// The angle of the ride's arc, from the corner edge, that lies on the post's side of the
    /// side's plane, `t₁ = 2·atan2(cos f · h/q, sin Θ · sin f)`, within `[0, Θ]`.
    fn kept(&self, f: f64) -> f64 {
        let [d1, d2] = self.ride_sides(f);
        let (_, th) = arc(d1, d2);
        let t1 = 2.0 * (f.pcos() * self.h(f) / self.q()).patan2(th.psin() * f.psin());
        t1.clamp(0.0, th)
    }

    /// The ride's canal per unit `f`, over the arc `upto` (the whole arc where `None`).
    fn ride_canal(&self, f: f64, upto: Option<f64>) -> (f64, f64) {
        let (c, c1, c2) = self.ride(f);
        let [d1, d2] = self.ride_sides(f);
        let (e2, th) = arc(d1, d2);
        canal(self.r, c, c1, c2, d1, e2, upto.unwrap_or(th))
    }

    /// A's turned round at `t` about the X axis, B's at `t` about the Y axis: the centre, its
    /// derivatives, and the direction to the wall's contact.
    fn turned(&self, b: bool, t: f64) -> (Vec3, Vec3, Vec3, Vec3) {
        let (s, c) = t.psin_cos();
        if b {
            let w = self.sc_b();
            (
                [w * c, self.y1 + self.r, w * s],
                [-w * s, 0.0, w * c],
                [-w * c, 0.0, -w * s],
                [0.0, -1.0, 0.0],
            )
        } else {
            let w = self.sc_a();
            (
                [self.x0 - self.r, w * c, w * s],
                [0.0, -w * s, w * c],
                [0.0, -w * c, -w * s],
                [1.0, 0.0, 0.0],
            )
        }
    }

    fn turned_canal(&self, b: bool, t: f64) -> (f64, f64) {
        let (c, c1, c2, d1) = self.turned(b, t);
        let (e2, th) = arc(d1, scale(c, -1.0 / self.q()));
        canal(self.r, c, c1, c2, d1, e2, th)
    }

    /// The area of wall A's patch the corner's piece covers, `∬ s ds dθ` for `s` from the edge to
    /// the contact and `θ` from the side's plane (`acos(y1/s)`) to the cut, and B's alike.
    fn wall_a(&self) -> f64 {
        let (sc, se, y1) = (self.sc_a(), self.se_a(), self.y1);
        self.cut_a() * (sc * sc - se * se) / 2.0
            - (wall_antiderivative(sc, y1) - wall_antiderivative(se, y1))
    }

    fn wall_b(&self) -> f64 {
        let (sc, se, x0) = (self.sc_b(), self.se_b(), self.x0);
        (wall_antiderivative(sc, x0) - wall_antiderivative(se, x0))
            - self.cut_b() * (sc * sc - se * se) / 2.0
    }

    /// The sphere's patch the corner's piece covers, `R ∮ x dθ` in A's chart round its outline:
    /// the cut through the X axis (no change in θ), A's edge to the corner, B's edge (or the side's
    /// plane) to the cut through the Y axis or to where the ride's contact crosses the side's
    /// plane, that cut's trace, B's contacts beyond it, the ride's contacts and A's beyond its cut.
    fn sphere(&self) -> f64 {
        let (big, x0, y1, r, q) = (self.big, self.x0, self.y1, self.r, self.q());
        let se_b = self.se_b();
        let mut g = x0 * (self.te_a() - self.cut_a());
        let edge_b = |p: f64| {
            let (s, c) = p.psin_cos();
            let z = se_b * s;
            se_b * c * (y1 * se_b * c) / (y1 * y1 + z * z)
        };
        let ride_q = |f: f64| {
            let (c, c1, _) = self.ride(f);
            big * c[0] / q * (c[1] * c1[2] - c[2] * c1[1]) / (c[1] * c[1] + c[2] * c[2])
        };
        if self.two {
            let cut = self.cut_b();
            g += integrate(edge_b, self.pe_b(), cut);
            let (sn, cs) = cut.psin_cos();
            g += integrate(
                |y| {
                    let rho = (big * big - y * y).sqrt();
                    let (z, dz) = (rho * sn, -y / rho * sn);
                    rho * cs * (y * dz - z) / (y * y + z * z)
                },
                y1,
                big * (y1 + r) / q,
            );
            let (s, yb) = (self.sc_b() * big / q, (y1 + r) * big / q);
            g += integrate(
                |p| {
                    let (sn, cs) = p.psin_cos();
                    s * cs * (yb * s * cs) / (yb * yb + s * s * sn * sn)
                },
                cut,
                self.ps_b(),
            );
            g += integrate(ride_q, FRAC_PI_2, 0.0);
        } else {
            let fc = self.phi_c();
            let (c, ..) = self.ride(fc);
            let pc = (c[0] * big / q / se_b).pacos();
            g += integrate(edge_b, self.pe_b(), pc);
            g += integrate(ride_q, fc, 0.0);
        }
        g += (x0 - r) * big / q * (self.cut_a() - self.ts_a());
        big * g.abs()
    }

    /// Where the riding ball's arc meets the side's plane, as `(X, Z, dZ/df)` in that plane: on
    /// the disc the ball leaves there, of radius `r cos f` about `(Cx, Cz)`, at the angle `β` with
    /// `tan(β/2) = −h/(Cz sin f)`, where the disc's boundary is tangent to the next disc's.
    fn meets_side(&self, f: f64) -> (f64, f64, f64) {
        let r = self.r;
        let (c, c1, _) = self.ride(f);
        let h = self.h(f);
        let (sn, co) = f.psin_cos();
        let dh = -self.y1 * sn + self.x0 * co;
        let (cz, dcz) = (c[2], c1[2]);
        let u = -h / (cz * sn);
        let du = -(dh * cz * sn - h * (dcz * sn + cz * co)) / (cz * sn).ppowi(2);
        let b = 2.0 * u.patan();
        let db = 2.0 * du / (1.0 + u * u);
        let (sb, cb) = b.psin_cos();
        (
            self.x0 - r * co * (1.0 - cb),
            cz + r * co * sb,
            dcz + r * (-sn * sb + co * cb * db),
        )
    }

    /// The side's plane's cut of the fill, `∮ X dZ` round its outline: up the corner edge from
    /// the corner to where the ride leaves the side's plane, along where the ball meets that plane
    /// back to the sphere, and round the sphere's circle in it.
    fn side_cut(&self) -> f64 {
        let (big, x0, y1, q) = (self.big, self.x0, self.y1, self.q());
        let zv = (big * big - x0 * x0 - y1 * y1).sqrt();
        let (fc, f0) = (self.phi_c(), self.phi_0());
        let mut k = x0 * (self.ride(f0).0[2] - zv);
        k += integrate(
            |f| {
                let (x, _, dz) = self.meets_side(f);
                x * dz
            },
            f0,
            fc,
        );
        let (c, ..) = self.ride(fc);
        let b0 = (c[2] * big / q).patan2(c[0] * big / q);
        let b1 = zv.patan2(x0);
        let prim = |b: f64| b / 2.0 + (2.0 * b).psin() / 4.0;
        k += (big * big - y1 * y1) * (prim(b1) - prim(b0));
        k.abs()
    }

    /// The corner's piece: its volume and its change to the area. Only for a corner that rides
    /// or is rounded on both walls.
    pub fn piece(&self) -> Measures {
        assert!(self.two || self.rides(), "a corner that rides nothing has no piece");
        let (big, x0, y1) = (self.big, self.x0, self.y1);
        let sphere = self.sphere();
        let wall = self.wall_a();
        let (mut canal_a, mut canal_pn) = (0.0, 0.0);
        let mut add = |a: f64, b: f64, f: &dyn Fn(f64) -> (f64, f64)| {
            if b > a {
                canal_a += integrate(|t| f(t).0, a, b);
                canal_pn += integrate(|t| f(t).1, a, b);
            }
        };
        let mut volume = -big * sphere + x0 * wall;
        let mut area = -sphere - wall;
        if self.two {
            add(0.0, FRAC_PI_2, &|f| self.ride_canal(f, None));
            add(self.ts_a(), self.cut_a(), &|t| self.turned_canal(false, t));
            add(self.cut_b(), self.ps_b(), &|t| self.turned_canal(true, t));
            let wb = self.wall_b();
            volume -= y1 * wb;
            area -= wb;
        } else {
            let (fc, f0) = (self.phi_c(), self.phi_0());
            add(0.0, fc, &|f| self.ride_canal(f, None));
            add(fc, f0, &|f| self.ride_canal(f, Some(self.kept(f))));
            let k = self.side_cut();
            volume += y1 * k;
            area += k;
        }
        Measures {
            volume: (volume + canal_pn) / 3.0,
            area: area + canal_a,
        }
    }

    /// The farthest a ride's section reaches from the ball's centre: the most, over a grid of the
    /// ride and of each section's arc, of the distance along the ray from the centre to the first
    /// face it meets, with 2% to spare.
    pub fn ride_reach(&self) -> f64 {
        let mut most: f64 = 0.0;
        for i in 0..=32 {
            let f = FRAC_PI_2 * i as f64 / 32.0;
            let (c, ..) = self.ride(f);
            let [d1, d2] = self.ride_sides(f);
            let (e2, th) = arc(d1, d2);
            for j in 1..64 {
                let (s, co) = (th * j as f64 / 64.0).psin_cos();
                let u = [0, 1, 2].map(|k| co * d1[k] + s * e2[k]);
                let b = dot(c, u);
                let disc = b * b - (dot(c, c) - self.big * self.big);
                let hs = if disc >= 0.0 && b < 0.0 {
                    -b - disc.sqrt()
                } else {
                    f64::INFINITY
                };
                let rx = if u[0] > 0.0 {
                    (self.x0 - c[0]) / u[0]
                } else {
                    f64::INFINITY
                };
                let ry = if u[1] < 0.0 {
                    (self.y1 - c[1]) / u[1]
                } else {
                    f64::INFINITY
                };
                let hi = hs.min(rx.max(ry));
                if hi.is_finite() {
                    most = most.max(hi);
                }
            }
        }
        1.02 * most
    }

    /// The ride as a sweep, placed by `place`.
    pub fn ride_sweep(&self, place: impl Fn(Vec3) -> Vec3) -> Sweep {
        Sweep {
            spine: Spine::sample(
                |f| {
                    let (c, c1, _) = self.ride(f);
                    (place(c), place(c1), self.ride_sides(f).map(&place))
                },
                0.0,
                FRAC_PI_2,
                256,
                false,
            ),
            section: Section::Round {
                radius: self.r,
                reach: self.ride_reach(),
            },
            fill: true,
        }
    }

    /// Past a lone wall's ride where `x0 > 0`: B's turned centre from where B's edge would end to
    /// where it meets the ride, whose sections, on the post's side of the side's plane, hold the
    /// sliver between the wall and the last section of the ride.
    pub fn sliver_sweep(&self, place: impl Fn(Vec3) -> Vec3) -> Option<Sweep> {
        if self.two || self.x0 <= 0.0 {
            return None;
        }
        let q = self.q();
        Some(Sweep {
            spine: Spine::sample(
                |t| {
                    let (c, c1, _, d1) = self.turned(true, t);
                    (place(c), place(c1), [place(d1), place(scale(c, -1.0 / q))])
                },
                self.pe_b(),
                self.ps_b(),
                64,
                false,
            ),
            section: Section::Round {
                radius: self.r,
                reach: self.r.phypot(self.sc_b() - self.se_b()) * 1.01,
            },
            fill: true,
        })
    }
}

/// What a lone wall's round adds past its cut at an end that rides nothing (`y1 ≤ 0`): the turned
/// section, run on and cut by the side's plane. Each point of the section at `s` from the X axis
/// turns from the side's plane, `acos(y1/s)`, to the cut, and the side's plane takes the section's
/// image, `s/√(s² − y1²)` an element.
pub(in crate::generate) fn run_on(foot: &Foot, y1: f64) -> Measures {
    let c = Corner {
        big: foot.big,
        x0: foot.x0,
        y1,
        r: foot.r,
        two: false,
    };
    assert!(!c.rides(), "a run on that rides");
    let cut = c.cut_a();
    let turn = |s: f64| cut - (y1 / s).clamp(-1.0, 1.0).pacos();
    let volume = foot.fill_by(|s| s * turn(s));
    let (big, x0, r) = (foot.big, foot.x0, foot.r);
    let sc = foot.centre();
    let xq = foot.sphere_contact()[0];
    let phi0 = ((xq - (x0 - r)) / r).pasin();
    let canal = integrate(
        |p| {
            let s = sc - r * p.pcos();
            r * s * turn(s)
        },
        phi0,
        FRAC_PI_2,
    );
    let sphere = big * integrate(|x| turn((big * big - x * x).sqrt()), xq, x0);
    let side = foot.fill_by(|s| s / (s * s - y1 * y1).sqrt());
    Measures {
        volume,
        area: canal - c.wall_a() - sphere + side,
    }
}

/// The turned middle of a wall's round between the angles `from` and `to` about the X axis, by
/// Pappus: the section's moment, its arc's and the strips it covers, each times the angle.
pub(in crate::generate) fn turned_middle(foot: &Foot, from: f64, to: f64) -> Measures {
    let (big, x0, r) = (foot.big, foot.x0, foot.r);
    let (sc, se) = (foot.centre(), foot.edge());
    let xq = foot.sphere_contact()[0];
    let phi0 = ((xq - (x0 - r)) / r).pasin();
    let moment = integrate(
        |p| {
            let (s, c) = p.psin_cos();
            let x = x0 - r + r * s;
            let (sphere, arc) = ((big * big - x * x).sqrt(), sc - r * c);
            r * c * (arc * arc - sphere * sphere) / 2.0
        },
        phi0,
        FRAC_PI_2,
    );
    let face = r * (sc * (FRAC_PI_2 - phi0) - r * (1.0 - phi0.psin()));
    let turn = to - from;
    Measures {
        volume: turn * moment,
        area: turn * (face - (sc * sc - se * se) / 2.0 - big * (x0 - xq)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_pieces_print() {
        for (big, x0, r, y1, two) in [
            (7.0, 0.0, 0.6, 1.5, false),
            (7.0, -1.0, 0.5, 2.0, false),
            (9.0, -2.0, 0.3, 0.4, false),
            (6.0, 0.01, 0.4, 0.9, false),
            (7.0, -1.0, 0.5, 1.5, true),
            (7.0, 0.01, 0.5, 1.5, true),
            (7.0, -1.0, 0.5, -0.5, true),
            (7.0, 0.01, 0.5, -0.5, true),
            (7.0, 0.0, 0.5, 1.5, true),
            (9.0, -2.0, 0.4, 0.3, true),
        ] {
            let c = Corner { big, x0, y1, r, two };
            let m = c.piece();
            println!("{big} {x0} {r} {y1} {two} V {:.15e} A {:.15e}", m.volume, m.area);
        }
    }
}
