//! A bore slanted through a block's side so that its mouth runs from the flat side onto the
//! rounded upright corner beside it, across the line where the two meet tangentially, and then its
//! mouth's rim rounded: the ball, inside the block, touches the bore and the side, and its contact
//! with the side rolls over that tangent line onto the corner's cylinder and back. The rim is one
//! closed chain, so the round has no end: the volume it takes is the tube formula round the whole
//! loop of centres.

#[cfg(test)]
use super::ballpath::norm;
use super::ballpath::{self, Param, Path, Piece, Surf, add, cross, dot, mul, sub, unit};
use super::*;
use crate::portable::Portable;

/// The block `[0, 40] × [0, 24] × [0, 24]`, its upright edge at x = 40, y = 24 rounded `rho`, and
/// a bore of radius `rb` about the line through `m` (on the side's plane y = 24) along unit `a`,
/// which leans into the block (−y) by `alpha` toward +x in plan and `beta` up; its rim on the side
/// rounded `r`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BoreCorner {
    pub rho: f64,
    pub rb: f64,
    pub r: f64,
    pub m: Vec3,
    pub a: Vec3,
    pub e1: Vec3,
}

const LEN: f64 = 40.0;
const DEEP: f64 = 24.0;
const TALL: f64 = 24.0;

#[cfg_attr(not(test), allow(dead_code))]
impl BoreCorner {
    pub(super) fn new(rho: f64, rb: f64, r: f64, mx: f64, mz: f64, alpha: f64, beta: f64) -> Self {
        let (sa, ca) = alpha.psin_cos();
        let (sb, cb) = beta.psin_cos();
        let a = [sa * cb, -ca * cb, sb];
        let e1 = unit(cross(a, [0.0, 0.0, 1.0]));
        BoreCorner {
            rho,
            rb,
            r,
            m: [mx, DEEP, mz],
            a,
            e1,
        }
    }

    /// Where the side's plane meets the corner's cylinder.
    fn xt(&self) -> f64 {
        LEN - self.rho
    }

    fn axis(&self) -> Vec3 {
        [self.xt(), DEEP - self.rho, 0.0]
    }

    fn e2(&self) -> Vec3 {
        cross(self.a, self.e1)
    }

    fn w(&self, phi: f64) -> Vec3 {
        let (s, c) = phi.psin_cos();
        add(mul(self.e1, c), mul(self.e2(), s))
    }

    fn plane(&self) -> Surf {
        Surf::Plane {
            o: [0.0, DEEP, 0.0],
            n: [0.0, 1.0, 0.0],
        }
    }

    fn corner(&self) -> Surf {
        Surf::Cyl {
            o: self.axis(),
            a: [0.0, 0.0, 1.0],
            r: self.rho,
        }
    }

    fn bore(&self) -> Surf {
        Surf::Cyl {
            o: self.m,
            a: self.a,
            r: self.rb,
        }
    }

    /// How far along `a` from the point `p` the line through it leaves the block by its side or
    /// corner (the block is convex there, so once), and whether it leaves by the corner.
    fn out_along(&self, p: Vec3) -> (f64, bool) {
        let s = (DEEP - p[1]) / self.a[1];
        let q = add(p, mul(self.a, s));
        if q[0] <= self.xt() {
            return (s, false);
        }
        // The line meets the round where it comes in, in the quarter beyond the side and the end.
        let yt = DEEP - self.rho;
        let s = self
            .corner()
            .hits(p, self.a)
            .into_iter()
            .filter(|&s| {
                let q = add(p, mul(self.a, s));
                q[0] >= self.xt() - 1e-9 && q[1] >= yt - 1e-9
            })
            .fold(f64::INFINITY, f64::min);
        assert!(s.is_finite(), "the line meets the corner");
        (s, true)
    }

    /// The line at `w` off the bore's axis leaves the side at `s_out` (toward −a) and the far face
    /// y = 0 at `s_far`: the length of the bore within the block there.
    fn bore_length(&self, off: Vec3) -> f64 {
        let p = add(self.m, off);
        let far = -p[1] / self.a[1];
        far - self.out_along(p).0
    }

    /// The path of the round's centres: `rb + r` from the bore's axis and `r` inside the side or
    /// the corner, by angle about the bore's axis, the corner's piece first.
    pub(super) fn path(&self) -> Path {
        let off = self.rb + self.r;
        // The centre at an angle, had the side run on as a plane.
        let on_plane = |phi: f64| {
            let p = add(self.m, mul(self.w(phi), off));
            add(p, mul(self.a, (DEEP - self.r - p[1]) / self.a[1]))
        };
        let past = |phi: f64| on_plane(phi)[0] - self.xt();
        // The angle of the centre farthest toward +x, then where it crosses x = xt on either side.
        let n = 720;
        let k = (0..n)
            .max_by(|&i, &j| {
                let f = |i: usize| past(std::f64::consts::TAU * i as f64 / n as f64);
                f(i).total_cmp(&f(j))
            })
            .unwrap();
        let top = std::f64::consts::TAU * k as f64 / n as f64;
        assert!(past(top) > 0.0, "the round never reaches the corner");
        let root = |lo: f64, hi: f64| {
            crate::swept::brent(past, lo, hi, 1e-15).expect("the round crosses onto the corner")
        };
        let p0 = root(top - std::f64::consts::PI, top);
        let p1 = root(top, top + std::f64::consts::PI);
        let param = Param::Turn {
            o: self.m,
            a: self.a,
            x: self.e1,
        };
        let piece = |b: Surf, t0: f64, t1: f64| Piece {
            a: self.bore(),
            sa: self.r,
            b,
            sb: -self.r,
            param,
            t0,
            t1,
        };
        Path::new(
            vec![
                piece(self.corner(), p0, p1),
                piece(self.plane(), p1, p0 + std::f64::consts::TAU),
            ],
            on_plane(p0),
        )
    }

    /// Along the ray `o + λu` from a centre, where it leaves the block past the ball: into the
    /// bore (0), through the side (1) or through the corner (2).
    pub(super) fn cast(&self, o: Vec3, u: Vec3) -> (f64, u32) {
        let min = self.r * (1.0 - 1e-9);
        let mut best = (f64::INFINITY, 0);
        if let Some(&l) = self.bore().hits(o, u).iter().find(|&&l| l >= min) {
            best = (l, 0);
        }
        if u[1] > 0.0 {
            let l = (DEEP - o[1]) / u[1];
            if l >= min && o[0] + l * u[0] <= self.xt() && l < best.0 {
                best = (l, 1);
            }
        }
        if let Some(&l) = self.corner().hits(o, u).last()
            && l >= min
            && o[0] + l * u[0] >= self.xt()
            && l < best.0
        {
            best = (l, 2);
        }
        best
    }

    /// The volume and area of the block with its corner rounded and the bore through it.
    pub(super) fn base_measures(&self) -> (f64, f64) {
        let (rho, rb) = (self.rho, self.rb);
        let spandrel = rho * rho * (1.0 - std::f64::consts::FRAC_PI_4);
        let block = LEN * DEEP * TALL - spandrel * TALL;
        let block_area = 2.0 * (LEN * DEEP - spandrel)
            + TALL * (2.0 * LEN + 2.0 * DEEP - 2.0 * rho + std::f64::consts::FRAC_PI_2 * rho);
        let tol = 1e-12;
        // The line at q·w off the axis leaves by the corner past q*, where it would leave the
        // side's plane at x = xt: x along the plane is linear in the offset.
        let switch = |w: Vec3| (self.xt() - self.m[0]) / (w[0] - w[1] * self.a[0] / self.a[1]);
        let disc = |f: &dyn Fn(Vec3) -> f64| {
            let inner = |psi: f64| {
                let w = self.w(psi);
                let q = switch(w);
                let g = |q: f64| q * f(mul(w, q));
                if q > 0.0 && q < rb {
                    ballpath::adaptive(&g, 0.0, q, tol) + ballpath::adaptive(&g, q, rb, tol)
                } else {
                    ballpath::adaptive(&g, 0.0, rb, tol)
                }
            };
            let kind = |psi: f64| {
                let q = switch(self.w(psi));
                u32::from(q > 0.0 && q < rb)
            };
            ballpath::breaks(&kind, 0.0, std::f64::consts::TAU)
                .windows(2)
                .map(|k| ballpath::adaptive(&inner, k[0], k[1], tol))
                .sum::<f64>()
        };
        let bored = disc(&|off| self.bore_length(off));
        // The mouths: on the far face the ellipse πrb²/|a_y|, on the side and corner each element
        // of the bore's section over the cosine where its line leaves.
        let out_mouth = disc(&|off| {
            let p = add(self.m, off);
            let (s, round) = self.out_along(p);
            let q = add(p, mul(self.a, s));
            let n = if round {
                self.corner().grad(q)
            } else {
                [0.0, 1.0, 0.0]
            };
            1.0 / dot(n, self.a).abs()
        });
        let far_mouth = std::f64::consts::PI * rb * rb / self.a[1].abs();
        let rim = |psi: f64| u32::from(switch(self.w(psi)) < rb && switch(self.w(psi)) > 0.0);
        let wall: f64 = ballpath::breaks(&rim, 0.0, std::f64::consts::TAU)
            .windows(2)
            .map(|k| {
                ballpath::adaptive(
                    &|psi: f64| rb * self.bore_length(mul(self.w(psi), rb)),
                    k[0],
                    k[1],
                    tol,
                )
            })
            .sum();
        (block - bored, block_area - out_mouth - far_mouth + wall)
    }

    /// A point of the side or corner `p` in the side and corner unrolled flat: x along the side,
    /// then on round the corner by arc length, and z.
    fn unrolled(&self, p: Vec3, dp: Vec3) -> ([f64; 2], [f64; 2]) {
        if p[0] <= self.xt() {
            return ([p[0], p[2]], [dp[0], dp[2]]);
        }
        let h = [p[0] - self.xt(), p[1] - (DEEP - self.rho)];
        let g = h[0].patan2(h[1]);
        let dg = (h[1] * dp[0] - h[0] * dp[1]) / (h[0] * h[0] + h[1] * h[1]);
        ([self.xt() + self.rho * g, p[2]], [self.rho * dg, dp[2]])
    }

    /// The rim, where the bore's wall meets the side or corner, at angle `phi`, and its
    /// derivative in `phi`.
    fn rim(&self, phi: f64) -> (Vec3, Vec3) {
        let w = self.w(phi);
        let dw = cross(self.a, w);
        let p = add(self.m, mul(w, self.rb));
        let (s, round) = self.out_along(p);
        let q = add(p, mul(self.a, s));
        let dp = mul(dw, self.rb);
        let n = if round {
            self.corner().grad(q)
        } else {
            [0.0, 1.0, 0.0]
        };
        let ds = -dot(n, dp) / dot(n, self.a);
        (q, add(dp, mul(self.a, ds)))
    }

    /// The area of the side and corner the round takes: between the rim and the ball's contacts,
    /// unrolled flat, each loop's area by Green's theorem, `∮ x dz`.
    fn outer_strip(&self, path: &Path) -> f64 {
        let tol = 1e-13;
        let contact = path.over(
            |k, t| {
                let c = path.at(k, t);
                let p = add(c.c, mul(c.d2, self.r));
                // The contact stands level with the centre, on the side or round the corner.
                self.unrolled(p, c.dc).0[0] * c.dc[2]
            },
            tol,
        );
        let kind = |phi: f64| u32::from(self.rim(phi).0[0] > self.xt());
        let cuts = ballpath::breaks(&kind, 0.0, std::f64::consts::TAU);
        let rim: f64 = cuts
            .windows(2)
            .map(|w| {
                ballpath::adaptive(
                    &|phi: f64| {
                        let (p, dp) = self.rim(phi);
                        let (q, dq) = self.unrolled(p, dp);
                        q[0] * dq[1]
                    },
                    w[0],
                    w[1],
                    tol,
                )
            })
            .sum();
        contact.abs() - rim.abs()
    }

    /// The bore's wall the round takes: between the rim and the ball's contact, which lies at the
    /// centre's angle and depth along the axis.
    fn bore_strip(&self, path: &Path) -> f64 {
        path.over(
            |k, t| {
                let c = path.at(k, t);
                let s_c = dot(sub(c.c, self.m), self.a);
                let (q, _) = self.rim(t);
                let s_r = dot(sub(q, self.m), self.a);
                self.rb * (s_c - s_r)
            },
            1e-13,
        )
    }

    /// What the round takes, and the area it leaves: `(removed, area after)`.
    pub(super) fn rounded(&self) -> (f64, f64) {
        let path = self.path();
        let cast = |o: Vec3, u: Vec3| self.cast(o, u);
        let removed = ballpath::volume(&path, self.r, &cast, 1e-12);
        let round = ballpath::round_area(&path, self.r, 1e-13);
        let (_, area) = self.base_measures();
        (
            removed,
            area - self.bore_strip(&path) - self.outer_strip(&path) + round,
        )
    }

    /// The block with its rounded corner, less the bore.
    pub(super) fn base(&self) -> Shape {
        let rho = self.rho;
        let outline = crate::profile::rounded(
            &[[0.0, 0.0], [LEN, 0.0], [LEN, DEEP], [0.0, DEEP]],
            &[0.0, 0.0, rho, 0.0],
        );
        let block = Primitive::Extrude {
            frame: Frame::at([0.0; 3]),
            profile: Profile {
                loops: vec![outline],
            },
            height: TALL,
        };
        let from = sub(self.m, mul(self.a, 8.0));
        let to = add(self.m, mul(self.a, -1.5 * DEEP / self.a[1]));
        Shape::bool(Op::Difference, block, rod(from, to, self.rb))
    }

    /// A point on the rim, on the flat side, to name it by: `shift` of a radian or less round
    /// the rim from the point farthest from the corner.
    pub(super) fn rim_point(&self, shift: f64) -> Vec3 {
        let far = (0..64)
            .map(|i| std::f64::consts::TAU * i as f64 / 64.0)
            .min_by(|&p, &q| self.rim(p).0[0].total_cmp(&self.rim(q).0[0]))
            .unwrap();
        self.rim(far + shift).0
    }

    /// The suite's membership for the result.
    pub(super) fn truth(&self, path: &Path) -> crate::swept::Truth {
        crate::swept::Truth {
            base: self.base(),
            sweeps: vec![crate::swept::Sweep {
                spine: path.spine(256, true),
                section: crate::swept::Section::Round {
                    radius: self.r,
                    reach: self.r * 2.5,
                },
                fill: false,
            }],
            cut: vec![],
            join: vec![],
        }
    }
}

/// The configurations drawn: corner radius, bore radius, round radius, the mouth's centre on the
/// side's plane (x, z), and the bore's lean in plan and up, in degrees.
pub(super) const BORES: [[f64; 7]; 4] = [
    [8.0, 3.0, 1.0, 31.0, 12.0, 10.0, -8.0],
    [8.0, 3.0, 1.5, 31.0, 12.0, 10.0, -8.0],
    [6.0, 2.5, 0.8, 33.0, 10.0, -15.0, 6.0],
    [8.0, 3.0, 1.0, 31.5, 12.0, 0.0, 0.0],
];

fn config(k: usize) -> BoreCorner {
    let b = BORES[k];
    BoreCorner::new(
        b[0],
        b[1],
        b[2],
        b[3],
        b[4],
        b[5].to_radians(),
        b[6].to_radians(),
    )
}

/// Each configuration's result, volume then area, from `BoreCorner::rounded`; the tests compute
/// them again and check them by a second method.
const BORE_FIGURES: [[f64; 2]; 4] = [
    [22008.45348803053, 5275.489004625905],
    [21997.750063578278, 5269.141815340527],
    [22361.357430002474, 5259.354796827514],
    [22026.88467428895, 5265.885304483528],
];

/// `fillets/rim-of-a-bore-across-a-tangent-edge`: a bore slanted through a block's side beside
/// its rounded upright corner, so that its mouth runs across the tangent edge onto the corner
/// round; its rim rounded in one call (exact, by the tube formula round the loop of centres). The
/// bores are taken in turn.
pub(super) fn rim_across_a_tangent_edge(r: &mut Rng) -> Drawn {
    let k = r.turn(BORES.len());
    let b = config(k);
    let path = b.path();
    let base = b.base();
    let exact = Exact {
        result_volume: Some(BORE_FIGURES[k][0]),
        result_area: Some(BORE_FIGURES[k][1]),
        chain: Some(vec![Step::Act(rolling::blend(
            Act::Fillet,
            vec![b.rim_point(r.range(-1.0, 1.0))],
            b.r,
            vec![],
        ))]),
        truth: Some(b.truth(&path)),
        variant: Some("fillets/rim-of-a-bore-across-a-tangent-edge"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swept::mesh_area;
    use std::f64::consts::{PI, TAU};

    #[test]
    fn the_bore_figures_are_the_rounds_own() {
        for (k, want) in BORE_FIGURES.iter().enumerate() {
            let b = config(k);
            let (v0, _) = b.base_measures();
            let (rem, a1) = b.rounded();
            assert!((v0 - rem - want[0]).abs() < 1e-9, "{k}: {}", v0 - rem);
            assert!((a1 - want[1]).abs() < 1e-9, "{k}: {a1}");
        }
    }

    #[test]
    #[ignore = "prints the figures for the table"]
    fn print_bore_figures() {
        for k in 0..BORES.len() {
            let b = config(k);
            let (v0, a0) = b.base_measures();
            let (rem, a1) = b.rounded();
            eprintln!(
                "bore {k}: base V {v0:.12} A {a0:.12}  removed {rem:.12}  V {:.12} A {a1:.12}",
                v0 - rem
            );
        }
    }

    /// The bore's volume within the block by slices y = const: each slice of the bore is an
    /// ellipse, cut by the block's end x = 40 or its corner round, and an ellipse cut by a line
    /// across its axis has a closed-form area.
    fn bore_by_slices(b: &BoreCorner) -> f64 {
        let yt = DEEP - b.rho;
        // In the slice, with d = p − (axis point), |d|² − (d·a)² = rb²: a quadratic form in (x, z).
        let (ax, az) = (b.a[0], b.a[2]);
        let (qxx, qxz, qzz) = (1.0 - ax * ax, -ax * az, 1.0 - az * az);
        let det = qxx * qzz - qxz * qxz;
        // The ellipse's reach in x, and its area left of x = X, by its chord's closed integral.
        let xmax = b.rb * (qzz / det).sqrt();
        let height = 2.0 * b.rb / qzz.sqrt();
        let seg = |y: f64| {
            let centre = b.m[0] + ax * (y - DEEP) / b.a[1];
            let end = if y <= yt {
                LEN
            } else {
                b.xt() + (b.rho * b.rho - (y - yt) * (y - yt)).sqrt()
            };
            let u = ((end - centre) / xmax).clamp(-1.0, 1.0);
            xmax * height * (0.5 * (u.asin() + u * (1.0 - u * u).sqrt()) + PI / 4.0)
        };
        let cut = |y: f64| {
            let centre = b.m[0] + ax * (y - DEEP) / b.a[1];
            let end = if y <= yt {
                LEN
            } else {
                b.xt() + (b.rho * b.rho - (y - yt) * (y - yt)).sqrt()
            };
            end - centre - xmax
        };
        let mut knots = vec![0.0, yt, DEEP];
        if cut(yt) * cut(DEEP) < 0.0 {
            knots.push(crate::swept::brent(cut, yt, DEEP, 1e-15).unwrap());
        }
        knots.sort_by(f64::total_cmp);
        knots
            .windows(2)
            .map(|w| ballpath::adaptive(&seg, w[0], w[1], 1e-13))
            .sum()
    }

    /// The removed volume by lines along the bore's axis: on the line at `rho_l` from the axis at
    /// angle `phi`, from where it leaves the block back to where it first meets a ball, the
    /// least over the ball centres; out to the ball's contact with the side, where that length
    /// falls to nothing.
    fn removed_by_lines(b: &BoreCorner, path: &Path) -> f64 {
        let r = b.r;
        let off = b.rb + r;
        let env = |rho_l: f64, phi: f64| {
            let w = b.w(phi);
            let f = |t: f64| {
                let c = path.at_any(t);
                let d = norm(sub(mul(b.w(t), off), mul(w, rho_l)));
                let axial = dot(sub(c.c, b.m), b.a);
                if d < r {
                    axial - (r * r - d * d).sqrt()
                } else {
                    axial + (d - r) * 1e3
                }
            };
            let s_env = ballpath::minimum(&f, phi - 1.2, phi + 1.2).0;
            s_env - b.out_along(add(b.m, mul(w, rho_l))).0
        };
        let inner = |phi: f64| {
            let (_, contact) = ballpath::minimum(&|q| env(q, phi), b.rb, b.rb + 2.0 * r);
            ballpath::adaptive(&|q| q * env(q, phi), b.rb, contact, 1e-10)
        };
        ballpath::adaptive(&inner, 0.0, TAU, 1e-9)
    }

    /// The round's surface and the two strips it takes, as fine meshes of flat triangles.
    fn areas_by_mesh(b: &BoreCorner, path: &Path) -> (f64, f64, f64) {
        let t0 = path.pieces[0].t0;
        let n = 800;
        let round = mesh_area(
            &|t, u| {
                let c = path.at_any(t);
                let (e2, th) = ballpath::frame(c.d1, c.d2);
                let (s, co) = (u * th).sin_cos();
                add(c.c, mul(add(mul(c.d1, co), mul(e2, s)), b.r))
            },
            t0,
            t0 + TAU,
            n,
            16,
        );
        let bore = mesh_area(
            &|t, u| {
                let c = path.at_any(t);
                let s_c = dot(sub(c.c, b.m), b.a);
                let s_r = dot(sub(b.rim(t).0, b.m), b.a);
                add(add(b.m, mul(b.w(t), b.rb)), mul(b.a, s_r + u * (s_c - s_r)))
            },
            t0,
            t0 + TAU,
            n,
            16,
        );
        let yt = DEEP - b.rho;
        let rolled = |q: [f64; 2]| {
            if q[0] <= b.xt() {
                [q[0], DEEP, q[1]]
            } else {
                let g = (q[0] - b.xt()) / b.rho;
                [b.xt() + b.rho * g.sin(), yt + b.rho * g.cos(), q[1]]
            }
        };
        let outer = mesh_area(
            &|t, u| {
                let c = path.at_any(t);
                let p = add(c.c, mul(c.d2, b.r));
                let q0 = b.unrolled(b.rim(t).0, [0.0; 3]).0;
                let q1 = b.unrolled(p, [0.0; 3]).0;
                rolled([q0[0] + u * (q1[0] - q0[0]), q0[1] + u * (q1[1] - q0[1])])
            },
            t0,
            t0 + TAU,
            n,
            16,
        );
        (round, bore, outer)
    }

    #[test]
    fn the_bore_figures_agree_with_a_second_method() {
        for k in [2] {
            let b = config(k);
            let path = b.path();
            // The block's volume is a closed form; the bore's by slices against the disc.
            let spandrel = b.rho * b.rho * (1.0 - std::f64::consts::FRAC_PI_4);
            let block = LEN * DEEP * TALL - spandrel * TALL;
            let block_area = 2.0 * (LEN * DEEP - spandrel)
                + TALL * (2.0 * LEN + 2.0 * DEEP - 2.0 * b.rho + PI / 2.0 * b.rho);
            let (v0, a0) = b.base_measures();
            let sliced = block - bore_by_slices(&b);
            assert!((v0 - sliced).abs() < 1e-9, "{k}: {v0} against {sliced}");
            // The base's area: the mouth on the side and corner as the polygon of its rim
            // unrolled, the far mouth an ellipse, the bore's wall a mesh.
            let mouth = |n: usize| {
                let q: Vec<[f64; 2]> = (0..n)
                    .map(|i| b.unrolled(b.rim(TAU * i as f64 / n as f64).0, [0.0; 3]).0)
                    .collect();
                (0..n)
                    .map(|i| {
                        let (p, w) = (q[i], q[(i + 1) % n]);
                        p[0] * w[1] - w[0] * p[1]
                    })
                    .sum::<f64>()
                    .abs()
                    / 2.0
            };
            let mouth = (4.0 * mouth(40000) - mouth(20000)) / 3.0;
            let wall = mesh_area(
                &|t, u| {
                    let p = add(b.m, mul(b.w(t), b.rb));
                    let s0 = b.out_along(p).0;
                    let s1 = -p[1] / b.a[1];
                    add(p, mul(b.a, s0 + u * (s1 - s0)))
                },
                0.0,
                TAU,
                4000,
                4,
            );
            let far = PI * b.rb * b.rb / b.a[1].abs();
            let meshed = block_area - mouth - far + wall;
            eprintln!("bore {k}: base area {a0:.12} by mesh {meshed:.12}");
            assert!(
                (a0 - meshed).abs() < 1e-7 * a0,
                "{k}: {a0} against {meshed}"
            );
            let cast = |o: Vec3, u: Vec3| b.cast(o, u);
            let removed = ballpath::volume(&path, b.r, &cast, 1e-12);
            let lines = removed_by_lines(&b, &path);
            eprintln!("bore {k}: removed {removed:.13} by lines {lines:.13}");
            assert!(
                (removed - lines).abs() < 1e-8 * removed,
                "{k}: {removed} against {lines}"
            );
            let (round, bore, outer) = areas_by_mesh(&b, &path);
            let want = (
                ballpath::round_area(&path, b.r, 1e-13),
                b.bore_strip(&path),
                b.outer_strip(&path),
            );
            eprintln!(
                "bore {k}: areas {want:?} by mesh {:?}",
                (round, bore, outer)
            );
            for (x, y) in [(want.0, round), (want.1, bore), (want.2, outer)] {
                assert!((x - y).abs() < 1e-7 * x, "{k}: {x} against {y}");
            }
        }
    }
}
