//! The corners of a post's rounded feet where two walls meeting at an upright edge are rounded in
//! one call at one radius: `fillet`'s corner row for two named edges of one convexity, the third
//! edge sharp, of the other, where the ball rolls round the sharp edge touching it. The ball
//! touches the sphere all the way, so its centre leaves wall A's centre circle where A's contact
//! reaches the corner edge, runs on the curve where the cylinder of the radius about that edge
//! meets the sphere of `R + r` about the ball's centre, and joins wall B's centre circle where B's
//! contact leaves the edge. The fill is what the balls outside the solid leave.
//!
//! Each corner is worked in its own frame: the post at `X ≥ x0`, `Y ≤ y1`, the ball about the
//! origin, the rounded wall A the plane `X = x0` and the rounded wall B the plane `Y = y1`. The
//! corner's piece of the fill, between the plane through the X axis where A's round is still the
//! turned one and the plane through the Y axis where B's is, is found by the divergence theorem,
//! `V = ⅓ ∮ p·n dA` (the planes through the origin add nothing): the sphere's patch at
//! `p·n = −R`, each wall's at its distance, and the balls' canal surface, whose element is
//! `r(|C′| − r m·C″/|C′|)` (M. P. do Carmo, *Differential Geometry of Curves and Surfaces*, 1976,
//! §2-8) with `p·n = −(C·m + r)`. The sphere's patch is `R ∬ dx dθ` in the coordinates `x` and
//! the angle about the X axis (Archimedes' hat-box theorem), by Green's theorem round its outline.

use super::*;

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

/// A post's corner in its own frame, as the module says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::generate) struct Corner {
    pub big: f64,
    pub x0: f64,
    pub y1: f64,
    pub r: f64,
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

    /// The ride's canal per unit `f`, over the whole arc between its contacts.
    fn ride_canal(&self, f: f64) -> (f64, f64) {
        let (c, c1, c2) = self.ride(f);
        let [d1, d2] = self.ride_sides(f);
        let (e2, th) = arc(d1, d2);
        canal(self.r, c, c1, c2, d1, e2, th)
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
    /// the cut through the X axis (no change in θ), A's edge to the corner, B's edge to the cut
    /// through the Y axis, that cut's trace, B's contacts beyond it, the ride's contacts and A's
    /// beyond its cut.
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
        g += (x0 - r) * big / q * (self.cut_a() - self.ts_a());
        big * g.abs()
    }

    /// The corner's piece: its volume and its change to the area.
    pub fn piece(&self) -> Measures {
        let (big, x0, y1) = (self.big, self.x0, self.y1);
        let sphere = self.sphere();
        let (wa, wb) = (self.wall_a(), self.wall_b());
        let (mut canal_a, mut canal_pn) = (0.0, 0.0);
        let mut add = |a: f64, b: f64, f: &dyn Fn(f64) -> (f64, f64)| {
            if b > a {
                canal_a += integrate(|t| f(t).0, a, b);
                canal_pn += integrate(|t| f(t).1, a, b);
            }
        };
        add(0.0, FRAC_PI_2, &|f| self.ride_canal(f));
        add(self.ts_a(), self.cut_a(), &|t| self.turned_canal(false, t));
        add(self.cut_b(), self.ps_b(), &|t| self.turned_canal(true, t));
        Measures {
            volume: (-big * sphere + x0 * wa - y1 * wb + canal_pn) / 3.0,
            area: canal_a - sphere - wa - wb,
        }
    }

    /// The fill's membership, placed by the unit axes `axes` of the corner's frame, within `m` of
    /// the corner edge across and above the ball.
    fn fill(&self, axes: [Vec3; 3], m: f64) -> crate::swept::PostCorner {
        let (x0, y1, r) = (self.x0, self.y1, self.r);
        let (dx, dy) = (x0.abs() + m, y1.abs() + m);
        let low = self.big * self.big - dx * dx - dy * dy;
        crate::swept::PostCorner {
            big: self.big,
            x0,
            y1,
            r,
            axes,
            lo: [x0 - m, y1 - m, low.max(0.0).sqrt() - r],
            hi: [x0 + m, y1 + m, self.q() + m],
        }
    }
}

impl Foot {
    /// The corner at the end by `ys[e]` where the wall beside it is rounded at `rho` too, as
    /// [`Corner`] works it: the wall's frame, turned over about the X axis at the end by `Y0`.
    pub(super) fn corner(&self, e: usize, rho: f64) -> Corner {
        Corner {
            big: self.big,
            x0: self.x0,
            y1: if e == 1 { self.ys[1] } else { -self.ys[0] },
            r: rho,
        }
    }

    /// The angle about the X axis, in the wall's frame, where the round stops at that corner.
    pub(super) fn corner_stop(&self, e: usize, rho: f64) -> f64 {
        let cut = self.corner(e, rho).cut_a();
        if e == 1 { cut } else { PI - cut }
    }

    /// The angle about the X axis, in the wall's frame, past which the round lies wholly more
    /// than `m` back from the end by `ys[e]`: in the corner's frame, where each point of the
    /// section, from `s` its least distance from the axis to `s_c` its greatest, lies at
    /// `Y = s cos θ ≤ Y1 − m`.
    pub(super) fn clear_stop(&self, e: usize, m: f64) -> f64 {
        let y = self.corner(e, self.r).y1 - m;
        let least = self.edge().min(self.sphere_contact()[1]);
        let at = |s: f64| (y / s).clamp(-1.0, 1.0).pacos();
        let t = at(least).max(at(self.centre()));
        if e == 1 { t } else { PI - t }
    }

    /// The corner's fill at `rho`, within `m` of the corner, as a sweep where it lies.
    pub(super) fn corner_sweep(&self, e: usize, rho: f64, m: f64) -> crate::swept::Sweep {
        let w = self.wall;
        let s = if e == 1 { 1.0 } else { -1.0 };
        let axes = [
            w.place([1.0, 0.0, 0.0]),
            w.place([0.0, s, 0.0]),
            w.place([0.0, 0.0, 1.0]),
        ];
        crate::swept::Sweep {
            spine: crate::swept::Spine {
                points: vec![],
                tangents: vec![],
                sides: vec![],
                closed: false,
            },
            section: crate::swept::Section::Corner(Box::new(self.corner(e, rho).fill(axes, m))),
            fill: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The piece worked from either wall: turned so that B is A, `(X, Y) → (−Y, −X)`, the
    /// corner is the one at `(−Y1, −X0)`. The two sums run over different patches and curves.
    #[test]
    fn a_corners_piece_is_the_same_from_either_wall() {
        for (big, x0, r, y1) in [
            (7.0, -1.0, 0.5, 1.5),
            (7.0, 0.01, 0.5, 1.5),
            (7.0, -1.0, 0.5, -0.5),
            (7.0, 0.01, 0.5, -0.5),
            (7.0, 0.0, 0.5, 1.5),
            (9.0, -2.0, 0.4, 0.3),
        ] {
            let a = Corner { big, x0, y1, r }.piece();
            let b = Corner {
                big,
                x0: -y1,
                y1: -x0,
                r,
            }
            .piece();
            assert!(
                (a.volume - b.volume).abs() < 1e-11 * a.volume,
                "{a:?} {b:?}"
            );
            assert!(
                (a.area - b.area).abs() < 1e-11 * a.area.abs(),
                "{a:?} {b:?}"
            );
        }
    }

    /// The fill within the box `m = 3r` about the corner by an independent method: the closing,
    /// the air no ball of radius `r` in the air holds ([`crate::swept::PostCorner`], which tries
    /// each face and curve of the set of free centres for the nearest), summed by vertical
    /// columns, each from the sphere up to where a ball first holds it, found by bisection; the
    /// columns by composite Gauss–Legendre. Against A's and B's turned rounds from the box's
    /// faces to their stops, and the piece.
    #[test]
    fn a_corners_fill_is_the_closing_by_columns() {
        use crate::swept::gauss;
        for (big, x0, r, y1, panels) in [
            (7.0, -1.0, 0.5, 1.5, 6),
            (7.0, 0.01, 0.5, 1.5, 6),
            (7.0, -1.0, 0.5, -0.5, 6),
            (9.0, -2.0, 0.4, 0.3, 6),
        ] {
            let c = Corner { big, x0, y1, r };
            let m = 3.0 * r;
            let q = c.q();
            let a = Foot {
                big,
                x0,
                ys: [y1 - m, y1],
                r,
                hole: false,
                wall: Wall::XLow,
                stops: [None, Some(c.cut_a())],
            };
            let b = Foot {
                big,
                x0: -y1,
                ys: [-x0 - m, -x0],
                r,
                hole: false,
                wall: Wall::XLow,
                stops: [None, Some(PI - c.cut_b())],
            };
            let want = a.fill() + b.fill() + c.piece().volume;
            let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            let fill = c.fill(axes, m);
            let length = |x: f64, y: f64| {
                if x >= x0 && y <= y1 {
                    return 0.0;
                }
                let z0 = (big * big - x * x - y * y).sqrt();
                if fill.held([x, y, z0 + 1e-12]) {
                    return 0.0;
                }
                let (mut lo, mut hi) = (z0, q + r);
                for _ in 0..44 {
                    let mid = 0.5 * (lo + hi);
                    if fill.held([x, y, mid]) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                0.5 * (lo + hi) - z0
            };
            // Split where the columns' fill starts or stops: at the walls, and at the balls'
            // contacts with the sphere.
            let xa = ((x0 - r) * big / q).min(x0);
            let yb = ((y1 + r) * big / q).max(y1);
            let xs = [x0 - m, xa, x0, x0 + m];
            let ys = [y1 - m, y1, yb, y1 + m];
            // A wall's fill ends square at the wall, where its height runs as the root of the
            // distance: `x = w + (o − w)u²` takes the root out at `w`.
            let toward = |f: &dyn Fn(f64) -> f64, a: f64, b: f64, wall: Option<f64>| match wall {
                Some(w) => {
                    let o = if w == a { b } else { a };
                    let sign = if w == a { 1.0 } else { -1.0 };
                    sign * gauss(
                        &|u: f64| 2.0 * u * (o - w) * f(w + (o - w) * u * u),
                        0.0,
                        1.0,
                        panels,
                    )
                }
                None => gauss(&|x: f64| f(x), a, b, panels),
            };
            // The area: the face over each column, `r/(c_z − z)` from the holding ball's centre
            // `c`, less the sphere under it, `R/z₀`; less the walls' strips, the columns'
            // heights at the walls.
            let face = |x: f64, y: f64| {
                let l = length(x, y);
                if l == 0.0 {
                    return 0.0;
                }
                let z0 = (big * big - x * x - y * y).sqrt();
                let (_, c) = fill.nearest([x, y, z0 + l], 0.0);
                r / (c[2] - z0 - l) - big / z0
            };
            let (mut got, mut got_a) = (0.0, 0.0);
            for i in 0..3 {
                for j in 0..3 {
                    if xs[i + 1] > xs[i] && ys[j + 1] > ys[j] {
                        let wx = (xs[i + 1] == x0)
                            .then_some(x0)
                            .or((xs[i] == x0).then_some(x0));
                        let wy = (ys[j] == y1)
                            .then_some(y1)
                            .or((ys[j + 1] == y1).then_some(y1));
                        let over = |f: &dyn Fn(f64, f64) -> f64| {
                            toward(
                                &|x| toward(&|y| f(x, y), ys[j], ys[j + 1], wy),
                                xs[i],
                                xs[i + 1],
                                wx,
                            )
                        };
                        got += over(&length);
                        got_a += over(&face);
                    }
                }
            }
            let tiny = 1e-12;
            got_a -= gauss(&|y| length(x0 - tiny, y), y1 - m, y1, 4 * panels);
            got_a -= gauss(&|x| length(x, y1 + tiny), x0, x0 + m, 4 * panels);
            let ends = |f: &Foot| f.fill_by(|s| f.ends_weight(s));
            let want_a =
                a.area_change(None) - ends(&a) + b.area_change(None) - ends(&b) + c.piece().area;
            // Seen: within 5·10⁻⁸ for the volume, and 4·10⁻⁵ for the area, whose face's slope
            // runs to the root of the distance near where the ball touches the corner edge.
            assert!((got - want).abs() < 1e-7 * want, "{got} {want}");
            assert!(
                (got_a - want_a).abs() < 1e-4 * want_a.abs(),
                "{got_a} {want_a}"
            );
        }
    }

    /// The truth about a corner: the walls' rounds stopped at their cuts, with the corner's own
    /// fill, hold just what the closing does within the corner's box: the rounds take in no
    /// point that the balls hold.
    #[test]
    fn a_corners_rounds_and_fill_are_the_closing() {
        for (big, x0, r, y1) in [
            (7.0, -1.0, 0.5, 1.5),
            (7.0, 0.01, 0.5, 1.5),
            (7.0, -1.0, 0.5, -0.5),
            (9.0, -2.0, 0.4, 0.3),
        ] {
            let c = Corner { big, x0, y1, r };
            let m = 3.0 * r;
            let wall = |x0: f64, y1: f64, stop: f64| Foot {
                big,
                x0,
                ys: [y1 - 4.0 * m, y1],
                r,
                hole: false,
                wall: Wall::XLow,
                stops: [None, Some(stop)],
            };
            let a = wall(x0, y1, c.cut_a()).round_sweep();
            // B in its own frame, where (X, Y) is (−Y, −X) of the corner's.
            let b = wall(-y1, -x0, PI - c.cut_b()).round_sweep();
            let fill = c.fill([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], m);
            let (lo, hi) = (fill.lo, fill.hi);
            let mut off = 0;
            let mut held = 0;
            for p in crate::oracle::samples((lo, hi), 80000) {
                let air = norm(p) > big && !(p[0] >= x0 && p[1] <= y1);
                if !air {
                    continue;
                }
                let closing = fill.fills(p);
                let rounds = a.holds(p) || b.holds([-p[1], -p[0], p[2]]);
                held += usize::from(closing);
                off += usize::from(rounds && !closing);
            }
            assert!(held > 150, "{held}");
            assert_eq!(off, 0, "{big} {x0} {r} {y1}");
        }
    }
}
