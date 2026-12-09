//! A pocket's floor loop with sharp corners, rounded in one call: the concave twin of a box's top
//! loop, closed or opened at one end by a slot. And runs along a pocket's floor that end on narrow
//! chamfers in its upright corners, run on and cut by the chamfers' planes.

use super::*;
use std::f64::consts::SQRT_2;

/// The spandrel `S = r²(1 − π/4)` and the corner term `c = r³(5/3 − π/2)`: what two runs crossing
/// in a corner share there, `∫₀ʳ w(h)² dh` with `w(h) = r − √(r² − (r − h)²)` the depth a run
/// reaches at height `h`.
fn spandrel(r: f64) -> (f64, f64) {
    (
        r * r * (1.0 - FRAC_PI_4),
        r.ppowi(3) * (5.0 / 3.0 - FRAC_PI_2),
    )
}

/// The fill a concave round of radius `r` leaves along the floor edge from `a` to `b` at height
/// `z`, the wall standing on the edge and the pocket's space lying to the edge's left: the strip
/// `r` wide and `r` high less the rod the ball's centre runs along.
fn fill(a: [f64; 2], b: [f64; 2], z: f64, r: f64) -> Shape {
    let len = (b[0] - a[0]).phypot(b[1] - a[1]);
    let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let n = [-u[1], u[0]];
    let strip = Primitive::Box {
        frame: Frame {
            origin: [a[0], a[1], z],
            x: [u[0], u[1], 0.0],
            y: [n[0], n[1], 0.0],
            z: [0.0, 0.0, 1.0],
        },
        size: [len, r, r],
    };
    let c = [n[0] * r, n[1] * r];
    let line = rod(
        [a[0] + c[0] - u[0], a[1] + c[1] - u[1], z + r],
        [b[0] + c[0] + u[0], b[1] + c[1] + u[1], z + r],
        r,
    );
    Shape::bool(Op::Difference, strip, line)
}

/// What the ball leaves where it swings round a convex upright at `o` on the floor at `z`, between
/// the pocket's directions `lo` and `hi`, a right angle apart: the quarter of the can of radius
/// and height `r` there less the horn torus about the upright.
fn swing(o: [f64; 2], lo: [f64; 2], hi: [f64; 2], z: f64, r: f64) -> Shape {
    // Right-handed with z up.
    let (lo, hi) = if lo[0] * hi[1] - lo[1] * hi[0] > 0.0 {
        (lo, hi)
    } else {
        (hi, lo)
    };
    let quarter = Primitive::Box {
        frame: Frame {
            origin: [o[0], o[1], z],
            x: [lo[0], lo[1], 0.0],
            y: [hi[0], hi[1], 0.0],
            z: [0.0, 0.0, 1.0],
        },
        size: [r, r, r],
    };
    let can = Primitive::Cylinder {
        frame: Frame::at([o[0], o[1], z]),
        radius: r,
        height: r,
    };
    let horn = Primitive::Revolve {
        frame: Frame::at([o[0], o[1], z + r]),
        profile: Profile {
            loops: vec![circle([r, 0.0], r, true)],
        },
        angle: TAU,
    };
    Shape::bool(
        Op::Difference,
        Shape::bool(Op::Intersection, quarter, can),
        horn,
    )
}

/// What a round of radius `r` along `len` of right-angled concave edges adds to the area, with
/// `crossed` corners where two runs meet in the corner of the pocket and `swung` where the ball
/// swings round a convex upright, by the exchange of solid and space the same as the convex twin's:
/// each face loses a strip `r` wide and the round gains `(π/2)·r` a unit of edge; at a crossing the
/// strips share an `r` square and each quarter cylinder ends `r²(π/2 − 1)` short; at a swing the
/// floor loses a quarter disc and the horn torus gains `(π/2)·r²(π/2 − 1)`.
fn area_change(r: f64, len: f64, crossed: f64, swung: f64) -> f64 {
    -(2.0 - FRAC_PI_2) * r * len
        + (3.0 - PI) * r * r * crossed
        + FRAC_PI_4 * (PI - 3.0) * r * r * swung
}

/// `fillets/pocket-floor-loop` with sharp corners: a block `w × d × h` less a box pocket sunk
/// `depth`, its floor loop rounded `r` in one call naming every edge by its middle. At each corner
/// two named concave edges meet the concave upright, so the two runs are trimmed against each
/// other and fill the corner once: added `= S·ΣL − 4c`. Or a slot opens the pocket's end wall at
/// `x = x0`, its floor the pocket's: naming the pocket's edges alone, each stub of the end wall is
/// the one named edge at the slot's side, so its run is cut flush by the side's plane and shows a
/// spandrel `S` there; naming the slot's floor edges too, the ball swings round the slot's two
/// convex uprights, adding `(π/4)·c` each, and the slot's runs are cut flush by the block's end.
pub(super) fn pocket_floor_loop_sharp(rng: &mut Rng) -> Drawn {
    let (w, d, h) = (rng.range(26.0, 34.0), rng.range(18.0, 24.0), 10.0);
    let r = rng.range(1.0, 2.0);
    let depth = rng.range(5.0, 7.0);
    let z = h - depth;
    let (x0, y0) = (rng.range(4.0, 6.0), rng.range(4.0, 6.0));
    let (x1, y1) = (w - rng.range(4.0, 6.0), d - rng.range(4.0, 6.0));
    let (s, c) = spandrel(r);
    let block = axis_box([0.0; 3], [w, d, h]);
    let pocket = axis_box([x0, y0, z], [x1, y1, h + 1.0]);
    let kind = rng.next_u64() % 3;
    let mut base = Shape::bool(Op::Difference, block, pocket);
    let mut v = w * d * h - (x1 - x0) * (y1 - y0) * depth;
    let mut a = 2.0 * (w * d + w * h + d * h) + 2.0 * (x1 - x0 + y1 - y0) * depth;
    // The pocket's floor loop, counter-clockwise round its space.
    let mut runs = vec![
        ([x0, y0], [x1, y0]),
        ([x1, y0], [x1, y1]),
        ([x1, y1], [x0, y1]),
    ];
    let (mut pieces, mut swung, mut cut) = (Vec::new(), 0.0, 0.0);
    if kind == 0 {
        runs.push(([x0, y1], [x0, y0]));
    } else {
        // The slot, at least `r + 1` from each corner, through the end wall.
        let width = rng.range(3.0, 5.0);
        let s0 = rng.range(y0 + r + 1.0, y1 - r - 1.0 - width);
        let s1 = s0 + width;
        base = Shape::bool(
            Op::Difference,
            base,
            axis_box([-1.0, s0, z], [x0 + 0.5, s1, h + 1.0]),
        );
        v -= x0 * width * depth;
        // The slot's floor takes the place of the top it cuts away; its sides are new, and the
        // block's end face and the pocket's end wall each lose where the slot opens them.
        a += 2.0 * x0 * depth - 2.0 * width * depth;
        runs.push(([x0, y1], [x0, s1]));
        runs.push(([x0, s0], [x0, y0]));
        if kind == 1 {
            cut = 2.0;
        } else {
            runs.push(([x0, s1], [0.0, s1]));
            runs.push(([0.0, s0], [x0, s0]));
            pieces.push(swing([x0, s1], [1.0, 0.0], [0.0, -1.0], z, r));
            pieces.push(swing([x0, s0], [1.0, 0.0], [0.0, 1.0], z, r));
            swung = 2.0;
            cut = 2.0;
        }
    }
    let len: f64 = runs
        .iter()
        .map(|(p, q)| (q[0] - p[0]).phypot(q[1] - p[1]))
        .sum();
    pieces.extend(runs.iter().map(|&(p, q)| fill(p, q, z, r)));
    let want = pieces
        .into_iter()
        .fold(base.clone(), |acc, p| Shape::bool(Op::Union, acc, p));
    let volume = v + s * len - 4.0 * c + swung * FRAC_PI_4 * c;
    let area = a + area_change(r, len, 4.0, swung) + cut * s;
    let points = runs
        .iter()
        .map(|(p, q)| [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, z])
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
        variant: Some("fillets/pocket-floor-loop"),
        ..Default::default()
    };
    (base, want, exact)
}

/// `∫₀ʳ w(y)·min(y, c) dy` and `∫₀ʳ w(y) dy` split at `c`, `w(y) = r − √(2ry − y²)` a fill's
/// height at depth `y` from its wall, in closed form: with `t = y − r`, `√(r² − t²)` integrates to
/// `½(t√(r² − t²) + r² asin(t/r))` and `t√(r² − t²)` to `−⅓(r² − t²)^{3/2}`.
fn end_integrals(r: f64, c: f64) -> (f64, f64, f64) {
    let c = c.min(r);
    let root = |y: f64| (2.0 * r * y - y * y).max(0.0).sqrt();
    // ∫ √(2ry − y²) dy and ∫ y √(2ry − y²) dy, from 0.
    let disc = |y: f64| {
        let t = y - r;
        0.5 * (t * root(y) + r * r * (t / r).clamp(-1.0, 1.0).pasin()) + r * r * FRAC_PI_4
    };
    let first = |y: f64| -(root(y).ppowi(3)) / 3.0 + r * disc(y);
    // ∫₀ᶜ w, ∫ᶜʳ w, ∫₀ᶜ y·w.
    let w_lo = r * c - disc(c);
    let w_hi = r * (r - c) - (disc(r) - disc(c));
    let yw_lo = r * c * c / 2.0 - first(c);
    (yw_lo + c * w_hi, w_lo, w_hi)
}

/// `fillets/runs-on-past-a-narrow-chamfer`: a block less a box pocket whose four upright corners
/// are chamfered by a leg `c`, the floor edges along its two long sides rounded `r` in one call.
/// Each run ends at a chamfer's foot, the one named edge there, so it runs on and is cut by the
/// chamfer's plane continued; past the chamfer the end wall takes the rest. At depth `y` from the
/// side wall the fill reaches `min(y, c)` past the chamfer's foot, so each end adds
/// `E = ∫₀ʳ w(y)·min(y, c) dy`. A chamfer narrower than the round leaves the fill against the end
/// wall too; a wider one is the control.
pub(super) fn runs_on_past_a_narrow_chamfer(rng: &mut Rng) -> Drawn {
    let (w, d, h) = (rng.range(26.0, 34.0), rng.range(18.0, 24.0), 10.0);
    let r = rng.range(1.0, 2.0);
    let leg = r * if rng.next_u64().is_multiple_of(3) {
        rng.range(1.1, 1.6)
    } else {
        rng.range(0.15, 0.85)
    };
    let depth = rng.range(5.0, 7.0);
    let z = h - depth;
    let (x0, y0) = (rng.range(4.0, 6.0), rng.range(4.0, 6.0));
    let (x1, y1) = (w - rng.range(4.0, 6.0), d - rng.range(4.0, 6.0));
    let outline = [
        [x0 + leg, y0],
        [x1 - leg, y0],
        [x1, y0 + leg],
        [x1, y1 - leg],
        [x1 - leg, y1],
        [x0 + leg, y1],
        [x0, y1 - leg],
        [x0, y0 + leg],
    ];
    let pocket = Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, z]),
        profile: Profile {
            loops: vec![super::plane::sharp(&outline)],
        },
        height: depth + 1.0,
    };
    let base = Shape::bool(Op::Difference, axis_box([0.0; 3], [w, d, h]), pocket);
    let (s, _) = spandrel(r);
    let (e, w_lo, w_hi) = end_integrals(r, leg);
    let (lx, ly) = (x1 - x0, y1 - y0);
    let plan = lx * ly - 2.0 * leg * leg;
    let rim = 2.0 * (lx + ly) - 8.0 * leg + 4.0 * leg * SQRT_2;
    let v0 = w * d * h - plan * depth;
    let a0 = 2.0 * (w * d + w * h + d * h) + rim * depth;
    let run = lx - 2.0 * leg;
    // Along the round's arc, from the wall's contact, the depth is `r(1 − cos β)`.
    let knee = (1.0 - leg.min(r) / r).pacos();
    let arc_reach = r * r * (knee - knee.psin()) + leg.min(r) * r * (FRAC_PI_2 - knee);
    let floor_reach = if leg < r {
        leg * leg / 2.0 + leg * (r - leg)
    } else {
        r * r / 2.0
    };
    let per_run = -r * run - 2.0 * floor_reach - r * run + FRAC_PI_2 * r * run + 2.0 * arc_reach
        - 2.0 * SQRT_2 * w_lo
        - 2.0 * w_hi;
    // The two named runs, each its strip along the side wall from end wall to end wall, cut by
    // the chamfers' planes: the pocket's side of each.
    let cutters = |y_wall: f64, inward: f64| {
        let corner = |x: f64, out: f64| {
            let n = [-out / SQRT_2, inward / SQRT_2, 0.0];
            halfspace([x, y_wall, 0.0], n, [0.0, 0.0, 1.0])
        };
        // The chamfer's plane through (x0 + leg, y0) and (x0, y0 + leg), and its twin at x1.
        Shape::bool(
            Op::Intersection,
            corner(x0 + leg, -1.0),
            corner(x1 - leg, 1.0),
        )
    };
    let front = Shape::bool(
        Op::Intersection,
        fill([x0, y0], [x1, y0], z, r),
        cutters(y0, 1.0),
    );
    let back = Shape::bool(
        Op::Intersection,
        fill([x1, y1], [x0, y1], z, r),
        cutters(y1, -1.0),
    );
    let want = Shape::bool(Op::Union, Shape::bool(Op::Union, base.clone(), front), back);
    let points = vec![[(x0 + x1) / 2.0, y0, z], [(x0 + x1) / 2.0, y1, z]];
    let exact = Exact {
        result_volume: Some(v0 + 2.0 * (s * run + 2.0 * e)),
        result_area: Some(a0 + 2.0 * per_run),
        chain: Some(vec![Step::Act(super::rolling::blend(
            Act::Fillet,
            points,
            r,
            vec![],
        ))]),
        separate: true,
        variant: Some("fillets/runs-on-past-a-narrow-chamfer"),
        ..Default::default()
    };
    (base, want, exact)
}

/// A pocket `a × b` in a block, its floor at z = 0, its walls drafted outward by `alpha` up to the
/// block's top at `h`, its upright corners cones of radius `rho` at the floor, and its floor loop
/// rounded by a ball of radius `r` whose inset `d = r(1 − sin α)/cos α` from the walls exceeds
/// `rho`. At height z the pocket is the rectangle grown by `z·tan α`, its corners rounded
/// `rho + z·tan α`, which is a support function: a ball of radius `r` resting on the floor stays
/// in the pocket where its centre is `d` in from every wall's foot, and so `d − rho` in from the
/// cones' axes, the sharp rectangle `F = [d, a − d] × [d, b − d]` at height `r`. Its corners are
/// where the chain turns more tightly than the ball.
#[derive(Clone, Copy, Debug)]
pub(super) struct Drafted {
    pub a: f64,
    pub b: f64,
    pub h: f64,
    pub alpha: f64,
    pub rho: f64,
    pub r: f64,
}

/// `∫₀ᶻ (e + t·w)² dw`.
fn square_grown(e: f64, t: f64, z: f64) -> f64 {
    e * e * z + e * t * z * z + t * t * z.ppowi(3) / 3.0
}

/// Whether a ball of radius `r` centred at height `level` over a point of the rectangle `lo..hi`
/// reaches `p`: its distance in plan from the rectangle is at most `√(r² − (z − level)²)`. The
/// balls that touch the face a chain runs along, with their centres where they fit, as the
/// contract's outer limit takes them.
#[cfg(test)]
fn reached(lo: [f64; 2], hi: [f64; 2], level: f64, r: f64, p: Vec3) -> bool {
    let up = p[2] - level;
    if up.abs() > r {
        return false;
    }
    let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
    let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
    dx * dx + dy * dy <= r * r - up * up
}

impl Drafted {
    fn tan(&self) -> f64 {
        self.alpha.ptan()
    }

    pub(super) fn inset(&self) -> f64 {
        let (s, c) = self.alpha.psin_cos();
        self.r * (1.0 - s) / c
    }

    /// The radius `r(1 + √2)` of the ball about each turn within which the result is open.
    pub(super) fn reach(&self) -> f64 {
        self.r * (1.0 + SQRT_2)
    }

    /// How far each corner's zone runs in from the pocket's walls, past the ball about the turn.
    fn far(&self) -> f64 {
        self.inset() + self.reach()
    }

    /// The top of each corner's zone.
    fn top(&self) -> f64 {
        self.r + self.reach()
    }

    /// The fill along a run: between the floor, the drafted wall and the ball's arc,
    /// `kite − sector = r·d − (π/2 − α)r²/2`.
    pub(super) fn spandrel(&self) -> f64 {
        let r = self.r;
        r * self.inset() - (FRAC_PI_2 - self.alpha) * r * r / 2.0
    }

    fn block(&self) -> Primitive {
        axis_box([-4.0, -4.0, -4.0], [self.a + 4.0, self.b + 4.0, self.h])
    }

    /// The pocket's space, up through the block's top: the two cross pieces, each between two
    /// upright planes and two drafted ones, and a cone at each corner.
    pub(super) fn space(&self) -> Shape {
        let (a, b, rho, t) = (self.a, self.b, self.rho, self.tan());
        let (s, c) = self.alpha.psin_cos();
        let top = self.h + 1.0;
        let along_x = [
            axis_box([rho, -10.0, 0.0], [a - rho, b + 10.0, top]),
            halfspace([0.0; 3], [0.0, c, s], [1.0, 0.0, 0.0]),
            halfspace([0.0, b, 0.0], [0.0, -c, s], [1.0, 0.0, 0.0]),
        ];
        let along_y = [
            axis_box([-10.0, rho, 0.0], [a + 10.0, b - rho, top]),
            halfspace([0.0; 3], [c, 0.0, s], [0.0, 1.0, 0.0]),
            halfspace([a, 0.0, 0.0], [-c, 0.0, s], [0.0, 1.0, 0.0]),
        ];
        let meet = |ps: [Primitive; 3]| {
            let [p, q, w] = ps;
            Shape::bool(Op::Intersection, Shape::bool(Op::Intersection, p, q), w)
        };
        let mut out = Shape::bool(Op::Union, meet(along_x), meet(along_y));
        for o in [
            [rho, rho],
            [a - rho, rho],
            [a - rho, b - rho],
            [rho, b - rho],
        ] {
            let cone = Primitive::Cone {
                frame: Frame::at([o[0], o[1], 0.0]),
                bottom: rho,
                top: rho + top * t,
                height: top,
            };
            out = Shape::bool(Op::Union, out, cone);
        }
        out
    }

    /// Whether `p` lies in the pocket's space: within `rho + z·tan α` in plan of the rectangle of
    /// the cones' axes.
    #[cfg(test)]
    fn in_space(&self, p: Vec3) -> bool {
        let (a, b, rho) = (self.a, self.b, self.rho);
        if p[2] < 0.0 || p[2] > self.h + 1.0 {
            return false;
        }
        let dx = (rho - p[0]).max(p[0] - (a - rho)).max(0.0);
        let dy = (rho - p[1]).max(p[1] - (b - rho)).max(0.0);
        dx.phypot(dy) <= rho + p[2] * self.tan()
    }

    /// The fill along each run, `cut` short of either end, as the run's section extruded along it.
    pub(super) fn strips(&self, cut: f64) -> Shape {
        let (a, b, r, d) = (self.a, self.b, self.r, self.inset());
        let (s, c) = self.alpha.psin_cos();
        let contact = [d - r * c, r - r * s];
        let section = Profile {
            loops: vec![vec![
                Seg::Line {
                    a: [0.0, 0.0],
                    b: [d, 0.0],
                },
                Seg::Arc {
                    center: [d, r],
                    radius: r,
                    start: -FRAC_PI_2,
                    sweep: -(FRAC_PI_2 - self.alpha),
                },
                Seg::Line {
                    a: contact,
                    b: [0.0, 0.0],
                },
            ]],
        };
        let runs: [(Vec3, Vec3, Vec3, f64); 4] = [
            ([cut, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], a),
            ([a, cut, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], b),
            ([a - cut, b, 0.0], [0.0, -1.0, 0.0], [-1.0, 0.0, 0.0], a),
            ([0.0, b - cut, 0.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0], b),
        ];
        runs.into_iter()
            .map(|(origin, x, z, len)| -> Shape {
                Primitive::Extrude {
                    frame: Frame {
                        origin,
                        x,
                        y: [0.0, 0.0, 1.0],
                        z,
                    },
                    profile: section.clone(),
                    height: len - 2.0 * cut,
                }
                .into()
            })
            .reduce(|s, p| Shape::bool(Op::Union, s, p))
            .unwrap()
    }

    /// Each corner's zone, from below the block up past the ball about its turn, `far` in from
    /// the walls, with its corner's sign along x and y.
    fn zones(&self, top: f64) -> Vec<Primitive> {
        let (a, b, e) = (self.a, self.b, self.far());
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .map(|(sx, sy)| {
                let (x0, x1) = if sx < 0.0 {
                    (-5.0, e)
                } else {
                    (a - e, a + 5.0)
                };
                let (y0, y1) = if sy < 0.0 {
                    (-5.0, e)
                } else {
                    (b - e, b + 5.0)
                };
                axis_box([x0, y0, -5.0], [x1, y1, top])
            })
            .collect()
    }

    /// What the balls on the floor reach: the box over `F` and, about its edges and corners, the
    /// rods and balls the centres run along at height `r`.
    fn reach_shape(&self) -> Shape {
        let (a, b, r, d) = (self.a, self.b, self.r, self.inset());
        let f = [[d, d, r], [a - d, d, r], [a - d, b - d, r], [d, b - d, r]];
        let mut out: Shape = axis_box([d, d, 0.0], [a - d, b - d, 2.0 * r]).into();
        for k in 0..4 {
            out = Shape::bool(Op::Union, out, rod(f[k], f[(k + 1) % 4], r));
            out = Shape::bool(Op::Union, out, sphere(f[k], r));
        }
        out
    }

    /// In each zone, the pocket's space below height `r` that no ball resting on the floor reaches:
    /// what the outer limit fills.
    pub(super) fn unreached(&self) -> Shape {
        let space = self.space();
        let reach = self.reach_shape();
        self.zones(self.r)
            .into_iter()
            .map(|z| {
                Shape::bool(
                    Op::Difference,
                    Shape::bool(Op::Intersection, z, space.clone()),
                    reach.clone(),
                )
            })
            .reduce(|s, p| Shape::bool(Op::Union, s, p))
            .unwrap()
    }

    /// The pocket's space below `z`.
    fn space_volume(&self, z: f64) -> f64 {
        let (a, b, t, rho) = (self.a, self.b, self.tan(), self.rho);
        a * b * z + (a + b) * t * z * z + 4.0 * t * t * z.ppowi(3) / 3.0
            - (4.0 - PI) * square_grown(rho, t, z)
    }

    /// The pocket's space in one corner's zone below `z`: at each height the zone's square
    /// `far + z·tan α` on a side less the corner's `(1 − π/4)(rho + z·tan α)²`.
    fn corner_space(&self, z: f64) -> f64 {
        let t = self.tan();
        square_grown(self.far(), t, z) - (1.0 - FRAC_PI_4) * square_grown(self.rho, t, z)
    }

    /// The unreached space in one corner's zone: the corner's space below `r` less what the balls
    /// reach there, at each height the square `R + s` on a side less `(1 − π/4)s²`, `s² = 2rz −
    /// z²`, `∫ s = πr²/4`, `∫ s² = 2r³/3`.
    pub(super) fn corner_unreached(&self) -> f64 {
        let (r, big) = (self.r, self.reach());
        self.corner_space(r) - (big * big * r + big * PI * r * r / 2.0 + PI * r.ppowi(3) / 6.0)
    }

    /// `(least, most, outside)`: the block less the pocket with the runs' fill outside the zones,
    /// that with the unreached space in each zone filled, and the result outside the zones, where
    /// it is exact.
    pub(super) fn volumes(&self) -> (f64, f64, f64) {
        let (a, b, h, e, top) = (self.a, self.b, self.h, self.far(), self.top());
        let block = (a + 8.0) * (b + 8.0) * (h + 4.0);
        let runs = self.spandrel() * (2.0 * (a - 2.0 * e) + 2.0 * (b - 2.0 * e));
        let least = block - self.space_volume(h) + runs;
        let most = least + 4.0 * self.corner_unreached();
        let outside = block
            - 4.0 * (e + 4.0) * (e + 4.0) * (top + 4.0)
            - (self.space_volume(h) - 4.0 * self.corner_space(top))
            + runs;
        (least, most, outside)
    }
}

/// `fillets/pocket-floor-loop` past drafted corners: a pocket whose walls draft outward by 3° to
/// 10°, its upright corners cones, its floor loop rounded in one call by a ball larger than the
/// cones' foot: the ball's inset from the walls exceeds the cones' radius, so the chain turns more
/// tightly than the ball at each corner. The runs are exact; within each corner's zone the result
/// lies between the solid and the solid with the pocket's space below the ball's centre that no
/// ball resting on the floor reaches filled (sound).
pub(super) fn pocket_floor_past_drafted_corners(rng: &mut Rng) -> Drawn {
    let r = rng.range(1.0, 2.0);
    let alpha = rng.range(3.0, 10.0).to_radians();
    let mut p = Drafted {
        a: 0.0,
        b: 0.0,
        h: 0.0,
        alpha,
        rho: 0.0,
        r,
    };
    let d = p.inset();
    p.rho = d * rng.range(0.2, 0.8);
    let e = p.far();
    p.a = 2.0 * e + rng.range(3.0, 8.0);
    p.b = 2.0 * e + rng.range(2.0, 6.0);
    p.h = p.top() + rng.range(1.5, 3.0);
    let base = Shape::bool(Op::Difference, p.block(), p.space());
    let runs = p.strips(e);
    let inner = Shape::bool(Op::Union, base.clone(), runs.clone());
    let outer = Shape::bool(Op::Union, inner.clone(), p.unreached());
    let zone = p
        .zones(p.top())
        .into_iter()
        .map(Shape::from)
        .reduce(|s, q| Shape::bool(Op::Union, s, q))
        .unwrap();
    let (least, most, outside) = p.volumes();
    let (s, c) = alpha.psin_cos();
    let x = p.a / 2.0;
    // Where the fill meets the floor and the drafted wall along y = 0, square to the run; the
    // result's outward normal points into the pocket.
    let contacts = vec![
        ([x, d, 0.0], [0.0, 0.0, 1.0]),
        ([x, d - r * c, r * (1.0 - s)], [0.0, c, s]),
    ];
    // Inside the ball that rolls along that run, which the fill never reaches.
    let away = vec![[x, d - 0.5 * r, 0.4 * r]];
    let feature = super::rolling::blend(Act::Fillet, vec![[x, 0.0, 0.0]], r, vec![]);
    let exact = Exact {
        variant: Some("fillets/pocket-floor-loop"),
        chain: Some(vec![Step::Act(feature)]),
        sound: Some(Sound {
            zone: Some(zone),
            outside,
            least,
            most,
            betti: [1, 0, 0],
            contacts,
            away,
            limits: Some(Limits::Between {
                inner: Box::new(inner),
                outer: Box::new(outer),
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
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

    /// The depth a run of radius `r` reaches at height `h` above the floor.
    fn reach(r: f64, h: f64) -> f64 {
        r - (r * r - (r - h) * (r - h)).max(0.0).sqrt()
    }

    /// The pocket, its floor and the named runs, read back from a draw.
    fn parts(e: &Exact) -> (f64, Vec<Vec3>) {
        let Some([Step::Act(f)]) = e.chain.as_deref() else {
            unreachable!()
        };
        (f.size, f.points.clone())
    }

    /// The corner term is what two runs crossing in a corner share: at each height the square of
    /// the depth both reach.
    #[test]
    fn the_corner_term_is_the_square_of_the_reach() {
        for r in [1.0, 1.5, 2.0] {
            let (_, c) = spandrel(r);
            let got = ends(|h| reach(r, h).powi(2), 0.0, r);
            assert!((got - c).abs() < 1e-13, "{got} {c}");
        }
    }

    /// The floor loop's figures taken another way: slice by slice. At height `h` the fill is the
    /// band of plan within the depth `w(h)` of the named walls, of area `P(w)`, so the volume adds
    /// `∫₀ʳ P(w(h)) dh`; the round's area is `∫ ℓ(y) ds` over its arc, `ℓ = P′` the length of the
    /// band's inner edge at depth `y` (the coarea formula); the floor loses `P(r)`, each wall an
    /// `r` high strip, and each run cut flush shows its section. No corner term appears: the
    /// crossings are the band's squares at the corners, the swings its quarter discs.
    #[test]
    fn pocket_floor_loops_meet_their_slices() {
        let mut rng = Rng::new(7);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..60 {
            let (base, want, e) = pocket_floor_loop_sharp(&mut rng);
            let (r, points) = parts(&e);
            let z = points[0][2];
            // The pocket's box and the slot, if any, from the base.
            let Shape::Bool(_, inner, last) = &base else {
                unreachable!()
            };
            let (pocket, slot) = match &**inner {
                Shape::Bool(_, _, p) => (&**p, Some(&**last)),
                _ => (&**last, None),
            };
            let corners = |s: &Shape| match s {
                Shape::Prim(Primitive::Box { frame, size }) => (frame.origin, *size),
                _ => unreachable!(),
            };
            let (po, ps) = corners(pocket);
            let (lx, ly) = (ps[0], ps[1]);
            let depth = 10.0 - z;
            let (x0, y0) = (po[0], po[1]);
            let len: f64 = points.len() as f64;
            // The band's area is `lin·y − quad·y²`: its strips, less a square at each crossing,
            // plus a quarter disc at each swing.
            let (lin, quad, kind) = match slot {
                None => (2.0 * (lx + ly), 4.0, 0),
                Some(s) => {
                    let (_, ss) = corners(s);
                    let stubs = ly - ss[1];
                    if len == 5.0 {
                        (2.0 * lx + ly + stubs, 4.0, 1)
                    } else {
                        (2.0 * lx + ly + stubs + 2.0 * x0, 4.0 - FRAC_PI_2, 2)
                    }
                }
            };
            let p = |y: f64| lin * y - quad * y * y;
            let ell = |y: f64| lin - 2.0 * quad * y;
            let added = ends(|h| p(reach(r, h)), 0.0, r);
            let round = integrate(|b| ell(r - r * b.pcos()) * r, 0.0, FRAC_PI_2);
            let (v_base, a_base) = match slot {
                None => (
                    oracle_box(&base) - lx * ly * depth,
                    2.0 * (oracle_area(&base)) + 2.0 * (lx + ly) * depth,
                ),
                Some(s) => {
                    let (so, ss) = corners(s);
                    let (wd, x) = (ss[1], so[0] + ss[0] - 0.5);
                    (
                        oracle_box(&base) - lx * ly * depth - x * wd * depth,
                        2.0 * oracle_area(&base) + 2.0 * (lx + ly) * depth + 2.0 * x * depth
                            - 2.0 * wd * depth,
                    )
                }
            };
            let (s, _) = spandrel(r);
            let cut = if kind == 0 { 0.0 } else { 2.0 };
            let want_v = v_base + added;
            let want_a = a_base - p(r) - lin * r + round + cut * s;
            let (got_v, got_a) = (e.result_volume.unwrap(), e.result_area.unwrap());
            assert!(
                (got_v - want_v).abs() < 1e-11 * want_v,
                "{kind}: {got_v} {want_v}"
            );
            assert!(
                (got_a - want_a).abs() < 1e-11 * want_a,
                "{kind}: {got_a} {want_a}"
            );
            seen.insert(kind);
            // The shape holds the fill as the runs define it, in the closed pocket.
            if kind == 0 {
                let x1 = x0 + lx;
                let y1 = y0 + ly;
                let mut sampler = Rng::new(3);
                for _ in 0..400 {
                    let q = [
                        sampler.range(x0, x1),
                        sampler.range(y0, y1),
                        sampler.range(z, z + r),
                    ];
                    let hz = q[2] - z;
                    let depths = [q[1] - y0, x1 - q[0], y1 - q[1], q[0] - x0];
                    let filled = depths.iter().any(|&d| d <= reach(r, hz));
                    let margin = depths
                        .iter()
                        .map(|&d| (d - reach(r, hz)).abs())
                        .fold(f64::INFINITY, f64::min);
                    if margin > 1e-6 {
                        assert_eq!(oracle::contains(&want, q), filled, "{q:?}");
                    }
                }
            }
        }
        assert_eq!(seen.len(), 3, "{seen:?}");
    }

    /// The block's volume, and half its area: the base's first part.
    fn oracle_box(base: &Shape) -> f64 {
        block_of(base).iter().product()
    }

    fn oracle_area(base: &Shape) -> f64 {
        let b = block_of(base);
        b[0] * b[1] + b[0] * b[2] + b[1] * b[2]
    }

    fn block_of(base: &Shape) -> Vec3 {
        let mut s = base;
        loop {
            match s {
                Shape::Bool(_, a, _) => s = a,
                Shape::Prim(Primitive::Box { size, .. }) => return *size,
                _ => unreachable!(),
            }
        }
    }

    /// The chamfered pocket's runs taken slice by slice: at height `h` each run's fill reaches
    /// `w(h)` from its side wall, along its run and `min(t, c)` past each chamfer's foot at depth
    /// `t`; it covers the chamfer `√2·min(w, c)` across and the end wall `max(w − c, 0)`.
    #[test]
    fn runs_past_chamfers_meet_their_slices() {
        let mut rng = Rng::new(9);
        let (mut narrow, mut wide) = (0, 0);
        for _ in 0..40 {
            let (base, want, e) = runs_on_past_a_narrow_chamfer(&mut rng);
            let (r, points) = parts(&e);
            let z = points[0][2];
            let Shape::Bool(_, block, pocket) = &base else {
                unreachable!()
            };
            let Shape::Prim(Primitive::Extrude { profile, .. }) = &**pocket else {
                unreachable!()
            };
            let Shape::Prim(Primitive::Box { size, .. }) = &**block else {
                unreachable!()
            };
            let lp = &profile.loops[0];
            let (Seg::Line { a: p0, b: p1 }, Seg::Line { b: p2, .. }) = (&lp[0], &lp[1]) else {
                unreachable!()
            };
            let (run, c) = (p1[0] - p0[0], p2[1] - p1[1]);
            let depth = 10.0 - z;
            let v0 = size.iter().product::<f64>() - profile.area() * depth;
            let a0 = 2.0 * (size[0] * size[1] + size[0] * size[2] + size[1] * size[2])
                + profile.perimeter() * depth;
            let p = |y: f64| {
                y * run
                    + 2.0
                        * if y < c {
                            y * y / 2.0
                        } else {
                            c * c / 2.0 + c * (y - c)
                        }
            };
            let ell = |y: f64| run + 2.0 * y.min(c);
            // Split where the reach passes the chamfer's leg, and where the arc's depth does.
            let hc = if c < r { reach(r, c) } else { 0.0 };
            let split = |f: &dyn Fn(f64) -> f64| ends(f, 0.0, hc) + ends(f, hc, r);
            let added = split(&|h| p(reach(r, h)));
            let bc = if c < r {
                (1.0 - c / r).acos()
            } else {
                FRAC_PI_2
            };
            let round = integrate(|b| ell(r - r * b.pcos()) * r, 0.0, bc)
                + integrate(|b| ell(r - r * b.pcos()) * r, bc, FRAC_PI_2);
            let chamfer = split(&|h| SQRT_2 * reach(r, h).min(c));
            let end = split(&|h| (reach(r, h) - c).max(0.0));
            let want_v = v0 + 2.0 * added;
            let want_a = a0 + 2.0 * (-p(r) - r * run + round - 2.0 * chamfer - 2.0 * end);
            let (got_v, got_a) = (e.result_volume.unwrap(), e.result_area.unwrap());
            assert!((got_v - want_v).abs() < 1e-11 * want_v, "{got_v} {want_v}");
            assert!((got_a - want_a).abs() < 1e-11 * want_a, "{got_a} {want_a}");
            if c < r {
                narrow += 1
            } else {
                wide += 1
            }
            // The shape: a point by the front run is filled where its depth from the side wall is
            // within the reach and it lies on the pocket's side of each chamfer.
            let (x0, y0) = (p0[0] - c, p0[1]);
            let x1 = p1[0] + c;
            let mut sampler = Rng::new(4);
            for _ in 0..300 {
                let q = [
                    sampler.range(x0, x1),
                    sampler.range(y0, y0 + r),
                    sampler.range(z, z + r),
                ];
                let (d, hz) = (q[1] - y0, q[2] - z);
                let past = (x0 + c - q[0]).max(q[0] - (x1 - c));
                let in_pocket = past <= d.min(c);
                let filled = d <= reach(r, hz);
                let held = !in_pocket || filled;
                let margin = (d - reach(r, hz)).abs().min((past - d.min(c)).abs());
                if margin > 1e-6 {
                    assert_eq!(oracle::contains(&want, q), held, "{q:?}");
                }
            }
        }
        assert!(narrow > 10 && wide > 5, "{narrow} {wide}");
    }

    /// The worked figures of the spec, from an independent script: block 30 × 20 × 10, pocket
    /// [5, 25] × [5, 15] from z = 4, r = 1.5; and its corners chamfered 0.6, two runs named.
    #[test]
    fn the_spec_s_worked_figures() {
        let (s, c) = spandrel(1.5);
        let v = 4800.0 + 60.0 * s - 4.0 * c;
        let a = 2560.0 + area_change(1.5, 60.0, 4.0, 0.0);
        assert!((v - 4827.676998353076).abs() < 1e-9, "{v}");
        assert!((a - 2520.0973355292326).abs() < 1e-9, "{a}");
        let (e, _, _) = end_integrals(1.5, 0.6);
        assert!((e - 0.1428260711868124).abs() < 1e-13, "{e}");
        let slot = 4680.0 + 66.0 * s - 4.0 * c + FRAC_PI_2 * c;
        assert!((slot - 4711.082373772012).abs() < 1e-9, "{slot}");
    }

    fn drafted(rng: &mut Rng) -> Drafted {
        let r = rng.range(1.0, 2.0);
        let mut p = Drafted {
            a: 0.0,
            b: 0.0,
            h: 0.0,
            alpha: rng.range(3.0, 10.0).to_radians(),
            rho: 0.0,
            r,
        };
        p.rho = p.inset() * rng.range(0.2, 0.8);
        let e = p.far();
        p.a = 2.0 * e + rng.range(3.0, 8.0);
        p.b = 2.0 * e + rng.range(2.0, 6.0);
        p.h = p.top() + rng.range(1.5, 3.0);
        p
    }

    /// The pocket's space in the zone of the corner at the origin at height `z`, less what the
    /// balls on the floor reach there if `less_reach`, as `∫ length dx` across the zone: the space
    /// runs from the cone's arc or the drafted wall up to the zone's edge, and the reach from its
    /// own rounded corner or edge, `F`'s corner `(d, d)` swelled by `s = √(r² − (r − z)²)`.
    fn corner_slice(p: &Drafted, z: f64, less_reach: bool) -> f64 {
        let (rho, d, e, r) = (p.rho, p.inset(), p.far(), p.r);
        let g = z * p.tan();
        let round = rho + g;
        let from_space = |x: f64| {
            if x < rho {
                rho - (round * round - (rho - x) * (rho - x)).max(0.0).sqrt()
            } else {
                -g
            }
        };
        let s = if less_reach && z <= r {
            (r * r - (r - z) * (r - z)).max(0.0).sqrt()
        } else {
            0.0
        };
        let from_reach = |x: f64| {
            if x < d {
                d - (s * s - (d - x) * (d - x)).max(0.0).sqrt()
            } else {
                d - s
            }
        };
        let length = |x: f64| {
            let mut l = e - from_space(x);
            if less_reach && x >= d - s {
                l -= e - from_reach(x);
            }
            l
        };
        let mut knots = vec![-g, rho, e];
        if less_reach {
            knots.extend([d - s, d]);
        }
        knots.sort_by(f64::total_cmp);
        knots.windows(2).map(|k| ends(length, k[0], k[1])).sum()
    }

    /// The drafted pocket's figures against its slices: the space's volume as the rounded
    /// rectangle's area integrated up the pocket, the run's fill as its width integrated up the
    /// wall, and in a corner's zone the space and the unreached space by slices taken across it.
    #[test]
    fn a_drafted_pocket_s_volumes_meet_their_slices() {
        let mut rng = Rng::new(41);
        for _ in 0..6 {
            let p = drafted(&mut rng);
            let (a, b, rho, t, r, d) = (p.a, p.b, p.rho, p.tan(), p.r, p.inset());
            let plan = |z: f64| {
                let g = z * t;
                Profile {
                    loops: vec![rounded(&rect([-g, -g], [a + g, b + g]), &[rho + g; 4])],
                }
                .area()
            };
            let got = integrate(plan, 0.0, p.h);
            let want = p.space_volume(p.h);
            assert!((got - want).abs() < 1e-11 * want, "{p:?}: {got} {want}");
            // The fill's width at height z: from the drafted wall out to the ball's arc.
            let (sin, _) = p.alpha.psin_cos();
            let width = |z: f64| d - (r * r - (r - z) * (r - z)).sqrt() + z * t;
            let got = ends(width, 0.0, r * (1.0 - sin));
            assert!((got - p.spandrel()).abs() < 1e-12, "{p:?}: {got}");
            let top = p.top();
            let got = integrate(|z| corner_slice(&p, z, false), 0.0, top);
            let want = p.corner_space(top);
            assert!((got - want).abs() < 1e-10 * want, "{p:?}: {got} {want}");
            // Split where the reach's rounded corner passes the cone's foot in plan.
            let knee = r - (r * r - (d - rho) * (d - rho)).sqrt();
            let slice = |z: f64| corner_slice(&p, z, true);
            let got = ends(slice, 0.0, knee) + ends(slice, knee, r);
            let want = p.corner_unreached();
            assert!((got - want).abs() < 1e-10, "{p:?}: {got} {want}");
            assert!(want > 0.0);
        }
    }

    /// The fill along a run, from its section: inside the kite of the wall's foot, the two
    /// contacts and the ball's centre, and outside the ball.
    fn in_strips(p: &Drafted, q: Vec3) -> bool {
        let (a, b, r, d, e) = (p.a, p.b, p.r, p.inset(), p.far());
        let (s, c) = p.alpha.psin_cos();
        let kite = Profile {
            loops: vec![super::super::plane::sharp(&[
                [0.0, 0.0],
                [d, 0.0],
                [d, r],
                [d - r * c, r - r * s],
            ])],
        };
        [
            (q[0], q[1], a),
            (q[1], a - q[0], b),
            (a - q[0], b - q[1], a),
            (b - q[1], q[0], b),
        ]
        .iter()
        .any(|&(along, u, len)| {
            (e..=len - e).contains(&along)
                && kite.contains([u, q[2]])
                && (u - d).hypot(q[2] - r) > r
        })
    }

    type Holds<'a> = Box<dyn Fn(Vec3) -> bool + 'a>;

    /// The drafted pocket's shapes hold what their definitions say: the space, the runs' fill and,
    /// in the zones, the unreached space below the balls' centres.
    #[test]
    fn a_drafted_pocket_s_shapes_are_their_definitions() {
        let mut rng = Rng::new(43);
        let mut held = [0; 3];
        for _ in 0..4 {
            let p = drafted(&mut rng);
            let (space, strips, unreached) = (p.space(), p.strips(p.far()), p.unreached());
            let d = p.inset();
            let f = ([d, d], [p.a - d, p.b - d]);
            let e = p.far();
            let in_zone = |q: Vec3| {
                (q[0] <= e || q[0] >= p.a - e) && (q[1] <= e || q[1] >= p.b - e) && q[2] <= p.r
            };
            let predicates: [(&Shape, Holds); 3] = [
                (&space, Box::new(|q| p.in_space(q))),
                (&strips, Box::new(|q| in_strips(&p, q))),
                (
                    &unreached,
                    Box::new(|q| in_zone(q) && p.in_space(q) && !reached(f.0, f.1, p.r, p.r, q)),
                ),
            ];
            let mut sampler = Rng::new(9);
            for _ in 0..3000 {
                let q = [
                    sampler.range(-1.0, p.a + 1.0),
                    sampler.range(-1.0, p.b + 1.0),
                    sampler.range(-0.5, 2.5 * p.r),
                ];
                for (k, (shape, want)) in predicates.iter().enumerate() {
                    let steady = [[1e-6, 0.0, 0.0], [0.0, 1e-6, 0.0], [0.0, 0.0, 1e-6]]
                        .iter()
                        .flat_map(|o| {
                            [1.0, -1.0].map(|m| [q[0] + m * o[0], q[1] + m * o[1], q[2] + m * o[2]])
                        })
                        .all(|n| want(n) == want(q));
                    if steady {
                        let w = want(q);
                        assert_eq!(oracle::contains(shape, q), w, "{k} {q:?} {p:?}");
                        held[k] += w as usize;
                    }
                }
            }
        }
        assert!(held.iter().all(|&n| n > 50), "{held:?}");
    }

    /// With upright walls the outer limit's definition, the balls of radius `r` resting on the
    /// face the chain runs along, centred where they fit, is the pivot the tight chains take:
    /// tested on `fillets/crossing-an-earlier-round`'s convex corner, where the balls hang from
    /// the box's top and fit over `[0, a − r] × [r, b]`, and the pivot is built from a box, rods
    /// and a ball. The balls' inset from upright walls is `r` itself.
    #[test]
    fn upright_walls_reduce_the_outer_limit_to_the_pivot() {
        let upright = Drafted {
            a: 10.0,
            b: 10.0,
            h: 10.0,
            alpha: 0.0,
            rho: 0.5,
            r: 1.5,
        };
        assert_eq!(upright.inset(), 1.5);
        let mut rng = Rng::new(47);
        let mut checked = 0;
        for _ in 0..6 {
            let r = rng.range(1.0, 3.0);
            let turn = super::super::tight::SquareTurn {
                r,
                rho: r * rng.range(0.1, 0.8),
            };
            let cr = super::super::tight::Crossing {
                a: r + turn.reach() + rng.range(2.0, 8.0),
                b: r + turn.reach() + rng.range(2.0, 8.0),
                h: r + turn.reach() + rng.range(1.0, 5.0),
                turn,
            };
            let (a, b, h, rho) = (cr.a, cr.b, cr.h, turn.rho);
            let pivot = cr.pivot();
            let in_box = |q: Vec3| {
                let dx = (q[0] - (a - rho)).max(0.0);
                let dy = (rho - q[1]).max(0.0);
                (0.0..=a).contains(&q[0])
                    && (0.0..=b).contains(&q[1])
                    && (0.0..=h).contains(&q[2])
                    && dx.hypot(dy) <= rho
            };
            let want = |q: Vec3| {
                in_box(q) && (q[2] <= h - r || reached([0.0, r], [a - r, b], h - r, r, q))
            };
            let mut sampler = Rng::new(3);
            for _ in 0..4000 {
                let q = [
                    sampler.range(a - 3.0 * r, a + 0.5),
                    sampler.range(-0.5, 3.0 * r),
                    sampler.range(h - 2.0 * r, h + 0.5),
                ];
                let steady = [[1e-6, 0.0, 0.0], [0.0, 1e-6, 0.0], [0.0, 0.0, 1e-6]]
                    .iter()
                    .flat_map(|o| {
                        [1.0, -1.0].map(|m| [q[0] + m * o[0], q[1] + m * o[1], q[2] + m * o[2]])
                    })
                    .all(|n| want(n) == want(q));
                if steady {
                    assert_eq!(oracle::contains(&pivot, q), want(q), "{q:?} {cr:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 20000, "{checked}");
    }
}
