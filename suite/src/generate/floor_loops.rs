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
/// `crossed` corners where two runs meet in the corner of the pocket and `parted` where they part
/// at a convex upright, by the exchange of solid and space the same as the convex twin's: each
/// face loses a strip `r` wide and the round gains `(π/2)·r` a unit of edge; at a crossing the
/// strips share an `r` square and each quarter cylinder ends `r²(π/2 − 1)` short. Where they part
/// and are mitered, the floor loses the `r` square both runs continued fill and each quarter
/// cylinder runs on `r²(π/2 − 1)`; where the ball swings instead, the floor loses a quarter disc
/// and the horn torus gains `(π/2)·r²(π/2 − 1)`.
fn area_change(r: f64, len: f64, crossed: f64, parted: f64, corner: CornerOther) -> f64 {
    let at_part = match corner {
        CornerOther::Miter => PI - 3.0,
        CornerOther::Sweep => FRAC_PI_4 * (PI - 3.0),
    };
    -(2.0 - FRAC_PI_2) * r * len + (3.0 - PI) * r * r * crossed + at_part * r * r * parted
}

/// `fillets/pocket-floor-loop` with sharp corners: a block `w × d × h` less a box pocket sunk
/// `depth`, its floor loop rounded `r` in one call naming every edge by its middle. At each corner
/// two named concave edges meet the concave upright, so the two runs are trimmed against each
/// other and fill the corner once: added `= S·ΣL − 4c`. Or a slot opens the pocket's end wall at
/// `x = x0`, its floor the pocket's: naming the pocket's edges alone, each stub of the end wall is
/// the one named edge at the slot's side, so its run is cut flush by the side's plane and shows a
/// spandrel `S` there; naming the slot's floor edges too, the runs part at the slot's two convex
/// uprights, the other convexity, and are trimmed against each other there, each run going on past
/// the upright and filling the square both reach, `c` each; the slot's runs are cut flush by the
/// block's end.
pub(super) fn pocket_floor_loop_sharp(rng: &mut Rng) -> Drawn {
    pocket_floor_loop_sharp_at(rng, CornerOther::Miter)
}

/// [`pocket_floor_loop_sharp`] at either value of `corner_other`: under `Sweep` the ball swings
/// round the slot's two convex uprights, adding `(π/4)·c` each.
fn pocket_floor_loop_sharp_at(rng: &mut Rng, corner: CornerOther) -> Drawn {
    let (w, d, h) = (rng.range(26.0, 34.0), rng.range(18.0, 24.0), 10.0);
    let r = rng.range(1.0, 2.0);
    let depth = rng.range(5.0, 7.0);
    let z = h - depth;
    let (x0, y0) = (rng.range(4.0, 6.0), rng.range(4.0, 6.0));
    let (x1, y1) = (w - rng.range(4.0, 6.0), d - rng.range(4.0, 6.0));
    let (s, c) = spandrel(r);
    let block = axis_box([0.0; 3], [w, d, h]);
    let pocket = axis_box([x0, y0, z], [x1, y1, h + 1.0]);
    let mut kind = rng.turn(3);
    let mut base = Shape::bool(Op::Difference, block, pocket);
    let mut v = w * d * h - (x1 - x0) * (y1 - y0) * depth;
    let mut a = 2.0 * (w * d + w * h + d * h) + 2.0 * (x1 - x0 + y1 - y0) * depth;
    // The pocket's floor loop, counter-clockwise round its space.
    let mut runs = vec![
        ([x0, y0], [x1, y0]),
        ([x1, y0], [x1, y1]),
        ([x1, y1], [x0, y1]),
    ];
    let (mut pieces, mut parted, mut cut) = (Vec::new(), 0.0, 0.0);
    // The slot, at least `r + 1` from each corner, through the end wall: no wider than leaves that
    // room, and where its floor edges are named, wider than the ball, `2r`. A slot that cannot be
    // both is not cut, and the loop is closed instead; its draws are still taken, so that the
    // family's later cases draw what they did.
    let (width, s0) = if kind == 0 {
        (0.0, 0.0)
    } else {
        let room = (y1 - y0) - 2.0 * (r + 1.0);
        let least = if kind == 2 { 2.0 * r } else { 0.0 };
        let width = rng.range(3.0, 5.0).min(room);
        let s0 = rng.range(y0 + r + 1.0, y1 - r - 1.0 - width);
        if width <= least {
            kind = 0;
        }
        (width, s0)
    };
    if kind == 0 {
        runs.push(([x0, y1], [x0, y0]));
    } else {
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
            for (o, hi) in [([x0, s1], [0.0, -1.0]), ([x0, s0], [0.0, 1.0])] {
                pieces.push(match corner {
                    CornerOther::Miter => miter_piece(o, [1.0, 0.0], hi, z, z + r, r),
                    CornerOther::Sweep => swing(o, [1.0, 0.0], hi, z, r),
                });
            }
            parted = 2.0;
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
    let at_part = match corner {
        CornerOther::Miter => c,
        CornerOther::Sweep => FRAC_PI_4 * c,
    };
    let volume = v + s * len - 4.0 * c + parted * at_part;
    let area = a + area_change(r, len, 4.0, parted, corner) + cut * s;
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

/// `fillets/ends-against-a-narrow-corner-chamfer`: a block less a box pocket whose four upright
/// corners are chamfered by a leg `c`, the floor edges along its two long sides rounded `r` in one
/// call. Each round stops at a corner chamfer's foot, the one named edge there: it runs straight on
/// past its edge's end and is cut by the chamfer's plane continued, and does not turn round the
/// chamfer; past the chamfer the end wall takes the rest. At depth `y` from the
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
        variant: Some("fillets/ends-against-a-narrow-corner-chamfer"),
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

    /// The turns of the path of centres, the corners of `F` at height `r`.
    pub(super) fn turns(&self) -> [Vec3; 4] {
        let (a, b, r, d) = (self.a, self.b, self.r, self.inset());
        [[d, d, r], [a - d, d, r], [a - d, b - d, r], [d, b - d, r]]
    }

    /// The contract's window at each turn: the ball of radius `r(1 + 1/sin(α/2))` about it, the
    /// path's branches meeting at α = 90°.
    fn zone(&self) -> Shape {
        let big = self.reach();
        self.turns()
            .into_iter()
            .map(|c| Shape::from(sphere(c, big)))
            .reduce(|s, q| Shape::bool(Op::Union, s, q))
            .unwrap()
    }

    /// What the balls on the floor reach: the box over `F` and, about its edges and corners, the
    /// rods and balls the centres run along at height `r`.
    fn reach_shape(&self) -> Shape {
        let (a, b, r, d) = (self.a, self.b, self.r, self.inset());
        let f = self.turns();
        let mut out: Shape = axis_box([d, d, 0.0], [a - d, b - d, 2.0 * r]).into();
        for k in 0..4 {
            out = Shape::bool(Op::Union, out, rod(f[k], f[(k + 1) % 4], r));
            out = Shape::bool(Op::Union, out, sphere(f[k], r));
        }
        out
    }

    /// In each window, the pocket's space below height `r` that no ball resting on the floor
    /// reaches: what the outer limit fills.
    pub(super) fn unreached(&self) -> Shape {
        let (a, b, r) = (self.a, self.b, self.r);
        let low = Shape::bool(
            Op::Intersection,
            axis_box([-10.0, -10.0, -1.0], [a + 10.0, b + 10.0, r]),
            self.space(),
        );
        Shape::bool(
            Op::Difference,
            Shape::bool(Op::Intersection, self.zone(), low),
            self.reach_shape(),
        )
    }

    /// The pocket's space below `z`.
    fn space_volume(&self, z: f64) -> f64 {
        let (a, b, t, rho) = (self.a, self.b, self.tan(), self.rho);
        a * b * z + (a + b) * t * z * z + 4.0 * t * t * z.ppowi(3) / 3.0
            - (4.0 - PI) * square_grown(rho, t, z)
    }

    /// The window's radius at height `z`, about the turn's upright.
    fn disc(&self, z: f64) -> f64 {
        let big = self.reach();
        (big * big - (z - self.r) * (z - self.r)).max(0.0).sqrt()
    }

    /// The pocket's space in one window between heights `z0` and `z1`, slice by slice, each slice
    /// split where the window's circle meets a wall's foot line, passes where a wall meets the
    /// cone, or meets the cone's circle: there the slice changes how it is bounded.
    fn space_in_window(&self, z0: f64, z1: f64) -> f64 {
        let (r, d, rho, t, big) = (self.r, self.inset(), self.rho, self.tan(), self.reach());
        let apart = SQRT_2 * (d - rho);
        // Each event is where the circle's radius² `R² − (z − r)²` meets `(p + q·z)² + c`.
        let events = [
            (d, t, 0.0),
            (d, t, (d - rho) * (d - rho)),
            (apart - rho, -t, 0.0),
            (apart + rho, t, 0.0),
        ];
        let mut cuts = vec![z0, z1];
        for (p, q, c) in events {
            let (qa, qb, qc) = (
                1.0 + q * q,
                2.0 * p * q - 2.0 * r,
                r * r - big * big + p * p + c,
            );
            let disc = qb * qb - 4.0 * qa * qc;
            if disc > 0.0 {
                for k in [-1.0, 1.0] {
                    let z = (-qb + k * disc.sqrt()) / (2.0 * qa);
                    if z > z0 && z < z1 {
                        cuts.push(z);
                    }
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        let slice = |z: f64| {
            let g = z * t;
            polar_area(d, self.disc(z), Corner { c: rho, k: rho + g })
        };
        cuts.windows(2).map(|w| ends(slice, w[0], w[1])).sum()
    }

    /// What the balls on the floor reach in one window: at height `z ≤ r` the turn's quadrant of
    /// `F` swelled by `s = √(r² − (r − z)²)`, within the window's circle, which holds the swelled
    /// corner whole.
    fn reach_in_window(&self) -> f64 {
        let (r, d) = (self.r, self.inset());
        let slice = |z: f64| {
            let s = (r * r - (r - z) * (r - z)).max(0.0).sqrt();
            polar_area(d, self.disc(z), Corner { c: d, k: s })
        };
        ends(slice, 0.0, r)
    }

    /// One run's fill within one window: over the fill's section, the window's chord along the
    /// run from the turn's plane on, `√(K − (u − d)²)` with `K = R² − (z − r)²`, closed across the
    /// section and integrated up it.
    fn strip_in_window(&self) -> f64 {
        let (r, d, t, big) = (self.r, self.inset(), self.tan(), self.reach());
        let (sin, _) = self.alpha.psin_cos();
        let slice = |z: f64| {
            let k = big * big - (z - r) * (z - r);
            let root = k.sqrt();
            let g = |v: f64| 0.5 * (v * (k - v * v).max(0.0).sqrt() + k * (v / root).pasin());
            let wall = -z * t - d;
            let arc = -(r * r - (r - z) * (r - z)).max(0.0).sqrt();
            g(arc) - g(wall)
        };
        ends(slice, 0.0, r * (1.0 - sin))
    }

    /// `(least, most, outside)`: the block less the pocket with the runs' fill outside the
    /// windows, that with the unreached space below height `r` in each window filled, and the
    /// result outside the windows, where it is exact.
    pub(super) fn volumes(&self) -> (f64, f64, f64) {
        let (a, b, h, r, d, big) = (self.a, self.b, self.h, self.r, self.inset(), self.reach());
        let block = (a + 8.0) * (b + 8.0) * (h + 4.0);
        let runs = self.spandrel() * (2.0 * (a - 2.0 * d) + 2.0 * (b - 2.0 * d))
            - 8.0 * self.strip_in_window();
        let least = block - self.space_volume(h) + runs;
        let low = self.space_in_window(0.0, r);
        let most = least + 4.0 * (low - self.reach_in_window());
        let window = 4.0 * PI * big.ppowi(3) / 3.0;
        let space = low + self.space_in_window(r, r + big);
        let outside = block - 4.0 * window - (self.space_volume(h) - 4.0 * space) + runs;
        (least, most, outside)
    }
}

/// ∫ f over [a, b] in `x = m − h·cos t`, which takes out a square root at either end.
fn ends(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    let (m, h) = ((a + b) / 2.0, (b - a) / 2.0);
    crate::swept::integrate(|t| f(m - h * t.pcos()) * h * t.psin(), 0.0, PI)
}

/// A slice's region about a corner: beyond the lines `x = c − k` and `y = c − k` and, where both
/// `x` and `y` are below `c`, within `k` of `(c, c)`. The pocket's slice at height `z` near its
/// corner is one (`c = rho`, `k = rho + z·tan α`), and so is what the balls reach there
/// (`c = d`, `k = s`).
#[derive(Clone, Copy, Debug)]
struct Corner {
    c: f64,
    k: f64,
}

impl Corner {
    /// How far the region runs from `(m, m)`, inside it, along the bearing `t`.
    fn exit(&self, m: f64, t: f64) -> f64 {
        let (sin, cos) = t.psin_cos();
        let edge = self.c - self.k;
        let mut far = f64::INFINITY;
        if cos < 0.0 {
            far = far.min((m - edge) / -cos);
        }
        if sin < 0.0 {
            far = far.min((m - edge) / -sin);
        }
        if far.is_finite() && m + far * cos < self.c && m + far * sin < self.c {
            let w = m - self.c;
            let along = w * (cos + sin);
            far = -along
                + (along * along - 2.0 * w * w + self.k * self.k)
                    .max(0.0)
                    .sqrt();
        }
        far
    }

    /// The bearings from `(m, m)` where the region's boundary changes from line to arc or
    /// crosses the circle of radius `b` about `(m, m)`.
    fn bearings(&self, m: f64, b: f64, out: &mut Vec<f64>) {
        let edge = self.c - self.k;
        let mut at = |x: f64, y: f64| out.push((y - m).patan2(x - m));
        at(self.c, edge);
        at(edge, self.c);
        let q = m - edge;
        if q < b {
            let h = (b * b - q * q).sqrt();
            at(edge, m + h);
            at(edge, m - h);
            at(m + h, edge);
            at(m - h, edge);
        }
        let w = SQRT_2 * (m - self.c).abs();
        if w > 1e-12 && w < b + self.k && w > (b - self.k).abs() {
            let a = (b * b - self.k * self.k + w * w) / (2.0 * w);
            let h = (b * b - a * a).max(0.0).sqrt();
            let u = (self.c - m) / w;
            at(m + a * u - h * u, m + a * u + h * u);
            at(m + a * u + h * u, m + a * u - h * u);
        }
    }
}

/// The area of `region` within `b` of `(m, m)`, a point inside it, in polar coordinates about that
/// point: `∫ min(b, exit)²/2 dθ`, split wherever either changes.
fn polar_area(m: f64, b: f64, region: Corner) -> f64 {
    let mut cuts = vec![-PI, -FRAC_PI_2, 0.0, FRAC_PI_2, PI];
    region.bearings(m, b, &mut cuts);
    cuts.retain(|t| (-PI..=PI).contains(t));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    cuts.windows(2)
        .map(|w| {
            crate::swept::integrate(
                |t| {
                    let e = region.exit(m, t).min(b);
                    0.5 * e * e
                },
                w[0],
                w[1],
            )
        })
        .sum()
}

/// `fillets/pocket-floor-loop` past drafted corners: a pocket whose walls draft outward by 3° to
/// 10°, its upright corners cones, its floor loop rounded in one call by a ball larger than the
/// cones' foot: the ball's inset from the walls exceeds the cones' radius, so the chain turns more
/// tightly than the ball at each corner. Outside the contract's window at each turn, the ball of
/// radius `r(1 + √2)` about it, the result is exact; within it, it lies between the solid and the
/// solid with the pocket's space below the balls' centres that no ball resting on the floor
/// reaches filled (sound).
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
    let e = d + p.reach();
    p.a = 2.0 * e + rng.range(3.0, 8.0);
    p.b = 2.0 * e + rng.range(2.0, 6.0);
    p.h = r + p.reach() + rng.range(1.5, 3.0);
    let base = Shape::bool(Op::Difference, p.block(), p.space());
    let zone = p.zone();
    let runs = p.strips(d);
    let inner = Shape::bool(
        Op::Union,
        base.clone(),
        Shape::bool(Op::Difference, runs.clone(), zone.clone()),
    );
    let outer = Shape::bool(
        Op::Union,
        Shape::bool(Op::Union, base.clone(), runs),
        p.unreached(),
    );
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
    /// crossings are the band's squares at the corners, and where the runs part at the slot's
    /// uprights, the squares both runs continued fill where mitered, or the swings' quarter discs.
    /// And the shape holds the fill as the runs define it, in the closed pocket and at the slot's
    /// uprights.
    ///
    /// The closed form holds only for a slot `r + 1` clear of each corner, and one wider than the
    /// ball where its floor edges are named: the default seed's cases are taken too.
    #[test]
    fn pocket_floor_loops_meet_their_slices() {
        let default = 1 ^ fnv("fillet-pocket-floor-loop-sharp");
        let mut seen = std::collections::BTreeSet::new();
        for corner in [CornerOther::Miter, CornerOther::Sweep] {
            for (seed, cases) in [(7, 60), (default, 12)] {
                let mut rng = Rng::new(seed);
                for case in 0..cases {
                    rng.at_case(case);
                    one(&mut rng, corner, &mut seen);
                }
            }
        }
        assert_eq!(seen.len(), 3, "{seen:?}");
    }

    /// One case of [`pocket_floor_loops_meet_their_slices`].
    fn one(rng: &mut Rng, corner: CornerOther, seen: &mut std::collections::BTreeSet<usize>) {
        {
            let (base, want, e) = pocket_floor_loop_sharp_at(rng, corner);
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
            // plus at each upright where the runs part a square, mitered, or a quarter disc,
            // swept.
            let part = match corner {
                CornerOther::Miter => 1.0,
                CornerOther::Sweep => FRAC_PI_4,
            };
            let (lin, quad, kind) = match slot {
                None => (2.0 * (lx + ly), 4.0, 0),
                Some(s) => {
                    let (so, ss) = corners(s);
                    let stubs = ly - ss[1];
                    let (s0, s1) = (so[1], so[1] + ss[1]);
                    assert!(s0 - y0 >= r + 1.0 - 1e-12, "{s0} {y0} {r}");
                    assert!(y0 + ly - s1 >= r + 1.0 - 1e-12, "{s1} {} {r}", y0 + ly);
                    if len == 5.0 {
                        (2.0 * lx + ly + stubs, 4.0, 1)
                    } else {
                        assert!(ss[1] > 2.0 * r, "{} {r}", ss[1]);
                        (2.0 * lx + ly + stubs + 2.0 * x0, 4.0 - 2.0 * part, 2)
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
            // At the slot's uprights, a point is filled where both runs on reach it, mitered, or
            // where it lies within the reach of the upright, swept.
            if let (Some(s), 2) = (slot, kind) {
                let (so, ss) = corners(s);
                let mut sampler = Rng::new(5);
                for (yo, sign) in [(so[1] + ss[1], -1.0), (so[1], 1.0)] {
                    for _ in 0..400 {
                        let (dx, dy) = (sampler.range(0.0, r), sampler.range(0.0, r));
                        let q = [x0 + dx, yo + sign * dy, sampler.range(z, z + r)];
                        let depth = match corner {
                            CornerOther::Miter => dx.max(dy),
                            CornerOther::Sweep => dx.hypot(dy),
                        };
                        let w = reach(r, q[2] - z);
                        if (depth - w).abs() > 1e-6 {
                            assert_eq!(oracle::contains(&want, q), depth < w, "{q:?} {corner:?}");
                        }
                    }
                }
            }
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
        let a = 2560.0 + area_change(1.5, 60.0, 4.0, 0.0, CornerOther::Miter);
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
        let e = p.inset() + p.reach();
        p.a = 2.0 * e + rng.range(3.0, 8.0);
        p.b = 2.0 * e + rng.range(2.0, 6.0);
        p.h = r + p.reach() + rng.range(1.5, 3.0);
        p
    }

    /// Adaptive Simpson's rule, which takes kinks and square-root ends by halving.
    fn simpson(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tol: f64) -> f64 {
        fn step(
            f: &dyn Fn(f64) -> f64,
            [a, b]: [f64; 2],
            [fa, fm, fb]: [f64; 3],
            whole: f64,
            tol: f64,
            depth: u32,
        ) -> f64 {
            let m = 0.5 * (a + b);
            let (flm, frm) = (f(0.5 * (a + m)), f(0.5 * (m + b)));
            let left = (m - a) / 6.0 * (fa + 4.0 * flm + fm);
            let right = (b - m) / 6.0 * (fm + 4.0 * frm + fb);
            if depth == 0 || (left + right - whole).abs() <= 15.0 * tol {
                return left + right + (left + right - whole) / 15.0;
            }
            step(f, [a, m], [fa, flm, fm], left, tol / 2.0, depth - 1)
                + step(f, [m, b], [fm, frm, fb], right, tol / 2.0, depth - 1)
        }
        if b <= a {
            return 0.0;
        }
        let (fa, fm, fb) = (f(a), f(0.5 * (a + b)), f(b));
        let whole = (b - a) / 6.0 * (fa + 4.0 * fm + fb);
        step(f, [a, b], [fa, fm, fb], whole, tol, 40)
    }

    /// The pocket's space within the window at the corner by the origin at height `z`, less what
    /// the balls on the floor reach there if `less_reach`, as `∫ length dx` across the window's
    /// circle: from the cone's arc, the drafted wall's foot or the circle up to the circle, and
    /// the reach from `F`'s corner `(d, d)` swelled by `s = √(r² − (r − z)²)`.
    fn window_slice(p: &Drafted, z: f64, less_reach: bool) -> f64 {
        let (rho, d, r, big) = (p.rho, p.inset(), p.r, p.reach());
        let b2 = big * big - (z - r) * (z - r);
        if b2 <= 0.0 {
            return 0.0;
        }
        let b = b2.sqrt();
        let g = z * p.tan();
        let round = rho + g;
        let half = |x: f64| (b2 - (x - d) * (x - d)).max(0.0).sqrt();
        let from_space = |x: f64| {
            if x < rho {
                rho - (round * round - (rho - x) * (rho - x)).max(0.0).sqrt()
            } else {
                -g
            }
        };
        let s = (r * r - (r - z) * (r - z)).max(0.0).sqrt();
        let from_reach = |x: f64| {
            if x < d {
                d - (s * s - (d - x) * (d - x)).max(0.0).sqrt()
            } else {
                d - s
            }
        };
        let length = |x: f64| {
            let w = half(x);
            let top = d + w;
            if less_reach {
                if x < d - s {
                    return 0.0;
                }
                top - from_reach(x).max(d - w)
            } else {
                (top - from_space(x).max(d - w)).max(0.0)
            }
        };
        let lo = if less_reach { d - s } else { (-g).max(d - b) };
        simpson(&length, lo, d + b, 1e-13)
    }

    /// The drafted pocket's figures against their slices: the space's volume as the rounded
    /// rectangle's area integrated up the pocket, the run's fill as its width integrated up the
    /// wall, and in a window the space, the reach and the run's fill by Cartesian slices taken
    /// across it, against the polar ones of the draw.
    #[test]
    fn a_drafted_pocket_s_volumes_meet_their_slices() {
        let mut rng = Rng::new(41);
        for _ in 0..4 {
            let p = drafted(&mut rng);
            let (a, b, rho, t, r, d, big) = (p.a, p.b, p.rho, p.tan(), p.r, p.inset(), p.reach());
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
            let (sin, _) = p.alpha.psin_cos();
            let width = |z: f64| d - (r * r - (r - z) * (r - z)).sqrt() + z * t;
            let got = ends(width, 0.0, r * (1.0 - sin));
            assert!((got - p.spandrel()).abs() < 1e-12, "{p:?}: {got}");
            let space = |z: f64| window_slice(&p, z, false);
            let got = simpson(&space, 0.0, r, 1e-11);
            let want = p.space_in_window(0.0, r);
            assert!((got - want).abs() < 1e-8 * want, "{p:?}: {got} {want}");
            let got = simpson(&space, r, r + big, 1e-11);
            let want = p.space_in_window(r, r + big);
            assert!((got - want).abs() < 1e-8 * want, "{p:?}: {got} {want}");
            let got = simpson(&|z| window_slice(&p, z, true), 0.0, r, 1e-11);
            let want = p.reach_in_window();
            assert!((got - want).abs() < 1e-8 * want, "{p:?}: {got} {want}");
            // The run's fill along y = 0 from x = d on: its section's chord in the window.
            let chord = |z: f64| {
                let k = big * big - (z - r) * (z - r);
                let arc = d - (r * r - (r - z) * (r - z)).max(0.0).sqrt();
                simpson(
                    &|u: f64| (k - (u - d) * (u - d)).max(0.0).sqrt(),
                    -z * t,
                    arc,
                    1e-13,
                )
            };
            let got = simpson(&chord, 0.0, r * (1.0 - sin), 1e-11);
            let want = p.strip_in_window();
            assert!((got - want).abs() < 1e-8 * want, "{p:?}: {got} {want}");
            let (least, most, outside) = p.volumes();
            assert!(outside < least && least < most, "{least} {most} {outside}");
        }
    }

    /// The fill along a run, from its section: inside the kite of the wall's foot, the two
    /// contacts and the ball's centre, outside the ball, and `d` in from either end of the run.
    fn in_strips(p: &Drafted, q: Vec3) -> bool {
        let (a, b, r, d) = (p.a, p.b, p.r, p.inset());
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
            (d..=len - d).contains(&along)
                && kite.contains([u, q[2]])
                && (u - d).hypot(q[2] - r) > r
        })
    }

    type Holds<'a> = Box<dyn Fn(Vec3) -> bool + 'a>;

    /// The drafted pocket's shapes hold what their definitions say: the space, the runs' fill,
    /// the windows and, in them, the unreached space below the balls' centres.
    #[test]
    fn a_drafted_pocket_s_shapes_are_their_definitions() {
        let mut rng = Rng::new(43);
        let mut held = [0; 4];
        for _ in 0..4 {
            let p = drafted(&mut rng);
            let (space, strips, zone, unreached) =
                (p.space(), p.strips(p.inset()), p.zone(), p.unreached());
            let d = p.inset();
            let f = ([d, d], [p.a - d, p.b - d]);
            let big = p.reach();
            let in_window = |q: Vec3| {
                p.turns().iter().any(|c| {
                    (q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2) + (q[2] - c[2]).powi(2)
                        <= big * big
                })
            };
            let predicates: [(&Shape, Holds); 4] = [
                (&space, Box::new(|q| p.in_space(q))),
                (&strips, Box::new(|q| in_strips(&p, q))),
                (&zone, Box::new(in_window)),
                (
                    &unreached,
                    Box::new(|q| {
                        in_window(q)
                            && q[2] <= p.r
                            && p.in_space(q)
                            && !reached(f.0, f.1, p.r, p.r, q)
                    }),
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
