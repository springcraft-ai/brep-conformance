//! Rounds left open within limits: where a chain turns more tightly than its ball, the contract
//! bounds each such turn by a ball about it, and the volumes inside that ball are worked here; and
//! a variable round along a curved edge, between the edge rounded at its least and greatest radius.

use super::*;

/// A square convex corner of a prism, its upright edge rounded `rho`, under a top loop rounded by a
/// larger `r`. In the corner's own frame the turn of the trimmed path of centres is the origin,
/// `u` and `v` run square to the two walls, which stand at `u = r` and `v = r`, the top is at
/// `w = r`, and the upright round's axis is at `u = v = r − rho`. The figures hold while the ball
/// of radius [`SquareTurn::reach`] about the turn meets nothing else of the prism: no other
/// corner, no end of either run and not the bottom.
#[derive(Clone, Copy, Debug)]
pub(super) struct SquareTurn {
    pub r: f64,
    pub rho: f64,
}

impl SquareTurn {
    /// The radius `r(1 + 1/sin(α/2))` of the ball about the turn within which the result is open,
    /// with α = 90° the angle between the path's two branches.
    pub(super) fn reach(&self) -> f64 {
        self.r * (1.0 + std::f64::consts::SQRT_2)
    }

    /// The volume inside the ball that the prism holds and the pivoting ball's result does not.
    /// At height `w = r sin t` above the turn the pivoting result is the quadrant `u, v ≤ 0`
    /// swelled by `s = r cos t`; the prism's section less that is two strips `s < u ≤ r` (and `v`
    /// alike) cut by the ball's disc of radius `b = √(R² − w²)`, each `∫ √(b² − u²) du` from `s`
    /// to `r`, and the square corner `[0, r]²` less the upright round's spandrel and the quarter
    /// disc of radius `s`. The disc holds that corner whole, as `b ≥ √(R² − r²) > √2·r`.
    pub(super) fn taken(&self) -> f64 {
        let (r, rho, big) = (self.r, self.rho, self.reach());
        let k = 1.0 - FRAC_PI_4;
        // ∫ √(b² − u²) du from 0 to u.
        let strip = |u: f64, b: f64| 0.5 * (u * (b * b - u * u).sqrt() + b * b * (u / b).pasin());
        crate::swept::integrate(
            |t| {
                let (sin, cos) = t.psin_cos();
                let (w, s) = (r * sin, r * cos);
                let b = (big * big - w * w).sqrt();
                let section =
                    2.0 * (strip(r, b) - strip(s, b)) + r * r - rho * rho * k - FRAC_PI_4 * s * s;
                section * r * cos
            },
            0.0,
            FRAC_PI_2,
        )
    }

    /// The prism's volume inside the ball, in cylindrical coordinates about the upright through the
    /// turn: along each bearing θ the prism reaches out to its wall or its upright round, `d(θ)`,
    /// and at distance ρ out the ball spans `±q`, `q = √(R² − ρ²)`, cut by the top at `w = r`. The
    /// radial integral is closed; the bearing's is split where `d` meets `R`, meets `√(R² − r²)`
    /// (where the top starts to cut the ball) or changes from wall to round.
    pub(super) fn held(&self) -> f64 {
        let (r, rho, big) = (self.r, self.rho, self.reach());
        let knee = (big * big - r * r).sqrt();
        let lift = |p: f64| -(big * big - p * p).max(0.0).ppowf(1.5) / 3.0;
        let radial = |m: f64| {
            if m <= knee {
                0.5 * r * m * m + lift(m) - lift(0.0)
            } else {
                0.5 * r * knee * knee + 2.0 * lift(m) - lift(knee) - lift(0.0)
            }
        };
        let near = r - rho;
        let (t1, t2) = (near.patan2(r), r.patan2(near));
        let wall = |t: f64| {
            let (sin, cos) = t.psin_cos();
            if (t1..=t2).contains(&t) {
                let along = near * (cos + sin);
                along + (along * along - 2.0 * near * near + rho * rho).sqrt()
            } else {
                let mut d = f64::INFINITY;
                if cos > 1e-300 {
                    d = d.min(r / cos);
                }
                if sin > 0.0 {
                    d = d.min(r / sin);
                }
                d
            }
        };
        let mut cuts = vec![-PI, -FRAC_PI_2, 0.0, t1, t2, FRAC_PI_2, PI];
        for x in [big, knee] {
            let (a, b) = ((r / x).pacos(), (r / x).pasin());
            cuts.extend([a, -a, b, PI - b]);
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        cuts.windows(2)
            .map(|w| crate::swept::integrate(|t| radial(big.min(wall(t))), w[0], w[1]))
            .sum()
    }
}

/// [`SquareTurn`] at any corner: a convex corner of a prism whose two walls meet at the angle
/// `alpha`, its upright edge rounded `rho`, under a top loop rounded by a larger `r`. In the
/// corner's own frame the turn of the trimmed path of centres is the origin, the corner's
/// bisector runs along `+x` to the sharp corner `V = (r/sin(α/2), 0)`, the walls are `n·p = r`
/// for the unit normals `n = (cos β, ±sin β)`, `β = π/2 − α/2`, the upright round's axis is at
/// `((r − rho)/sin(α/2), 0)`, and the top is at `w = r`. The path's two branches leave the turn at
/// the angle α, the wedge `W` of the core, `n·p ≤ 0`. The figures hold while the ball of radius
/// [`Turn::reach`] about the turn meets nothing else of the prism, and the core is `W` within
/// `r` of that ball.
#[derive(Clone, Copy, Debug)]
pub(super) struct Turn {
    pub r: f64,
    pub rho: f64,
    pub alpha: f64,
}

impl Turn {
    /// The radius `r(1 + 1/sin(α/2))` of the ball about the turn within which the result is open.
    pub(super) fn reach(&self) -> f64 {
        self.r * (1.0 + 1.0 / (self.alpha / 2.0).psin())
    }

    /// The area a round of `rho` takes from the sharp corner: `rho²(cot(α/2) − (π − α)/2)`.
    fn spandrel(&self) -> f64 {
        self.rho * self.rho * (1.0 / (self.alpha / 2.0).ptan() - (PI - self.alpha) / 2.0)
    }

    /// The volume inside the ball that the prism holds and the pivoting ball's result does not.
    /// At height `w = r sin t` above the turn the pivoting result is `W` swelled by
    /// `s = r cos t`, whose share of the ball's disc of radius `b = √(R² − w²)` is the sector
    /// `αb²/2`, beside each branch the strip `∫ √(b² − u²) du` from 0 to `s`, and about the turn the
    /// sector `(π − α)s²/2`. The prism's share is the same with `r` for `s`, the kite
    /// `r²·cot(α/2)` for the sector, less the round's spandrel: the disc holds the corner whole, as
    /// `b ≥ √(R² − r²) > r/sin(α/2)`.
    pub(super) fn taken(&self) -> f64 {
        let (r, big, alpha) = (self.r, self.reach(), self.alpha);
        let kite = r * r / (alpha / 2.0).ptan() - self.spandrel();
        // ∫ √(b² − u²) du from 0 to u.
        let strip = |u: f64, b: f64| 0.5 * (u * (b * b - u * u).sqrt() + b * b * (u / b).pasin());
        crate::swept::integrate(
            |t| {
                let (sin, cos) = t.psin_cos();
                let (w, s) = (r * sin, r * cos);
                let b = (big * big - w * w).sqrt();
                let section = 2.0 * (strip(r, b) - strip(s, b)) + kite - (PI - alpha) * s * s / 2.0;
                section * r * cos
            },
            0.0,
            FRAC_PI_2,
        )
    }

    /// The prism's volume inside the ball, in cylindrical coordinates about the upright through the
    /// turn, as [`SquareTurn::held`]: along each bearing θ the prism reaches out to its wall or its
    /// upright round, `d(θ)`, and the radial integral is closed. The prism is its own mirror in the
    /// bisector, so the bearings run over a half turn, split where `d` changes from round to wall,
    /// meets `R` or `√(R² − r²)`, or runs to infinity.
    pub(super) fn held(&self) -> f64 {
        let (r, rho, big, alpha) = (self.r, self.rho, self.reach(), self.alpha);
        let knee = (big * big - r * r).sqrt();
        let lift = |p: f64| -(big * big - p * p).max(0.0).ppowf(1.5) / 3.0;
        let radial = |m: f64| {
            if m <= knee {
                0.5 * r * m * m + lift(m) - lift(0.0)
            } else {
                0.5 * r * knee * knee + 2.0 * lift(m) - lift(knee) - lift(0.0)
            }
        };
        let beta = FRAC_PI_2 - alpha / 2.0;
        let (sb, cb) = beta.psin_cos();
        let c = (r - rho) / (alpha / 2.0).psin();
        // Where the round meets the wall `n·p = r`, n = (cos β, sin β).
        let tangent = (rho * sb).patan2(c + rho * cb);
        let wall = |t: f64| {
            if t <= tangent {
                let along = c * t.pcos();
                along + (along * along - c * c + rho * rho).sqrt()
            } else {
                let facing = (t - beta).pcos();
                if facing > 1e-300 {
                    r / facing
                } else {
                    f64::INFINITY
                }
            }
        };
        let mut cuts = vec![0.0, tangent, PI, (beta + FRAC_PI_2).min(PI)];
        for x in [big, knee] {
            let a = (r / x).pacos();
            cuts.extend([beta - a, beta + a]);
        }
        cuts.retain(|t| (0.0..=PI).contains(t));
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        2.0 * cuts
            .windows(2)
            .map(|w| crate::swept::integrate(|t| radial(big.min(wall(t))), w[0], w[1]))
            .sum::<f64>()
    }
}

/// A box `a × b × h` whose upright edge at `(a, 0)` an earlier round has rounded `rho`, as a
/// prism on the rounded outline.
fn rounded_box(a: f64, b: f64, h: f64, rho: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![rounded(
                &[[0.0, 0.0], [a, 0.0], [a, b], [0.0, b]],
                &[0.0, rho, 0.0, 0.0],
            )],
        },
        height: h,
    }
}

/// [`rounded_box`]'s top edges along `y = 0` and `x = a` and the earlier round's top arc, one
/// tangent chain, rounded by a ball of radius `r` larger than `rho`. The chain ends at the box's
/// sharp corners `(0, 0, h)` and `(a, b, h)`, each with one named edge, where the round runs on and
/// is cut by the end face. The arc turns more tightly than the ball, so the path of centres, the
/// two runs inset by `r` at `h − r`, turns sharply at `(a − r, r)` (α = 90°).
#[derive(Clone, Copy, Debug)]
pub(super) struct Crossing {
    pub a: f64,
    pub b: f64,
    pub h: f64,
    pub turn: SquareTurn,
}

impl Crossing {
    /// The centre of the ball about the turn.
    pub(super) fn centre(&self) -> Vec3 {
        let r = self.turn.r;
        [self.a - r, r, self.h - r]
    }

    /// What the pivoting ball leaves: the prism to `h − r`, and above it the quarter plane
    /// `x ≤ a − r, y ≥ r` cut to the box and swelled by `s = √(r² − (z − h + r)²)`, whose section
    /// `(a − r)(b − r) + s(a + b − 2r) + πs²/4` integrates over the top layer as
    /// `∫ s dz = πr²/4`, `∫ s² dz = 2r³/3`.
    pub(super) fn least(&self) -> f64 {
        let (a, b, h) = (self.a, self.b, self.h);
        let (r, rho) = (self.turn.r, self.turn.rho);
        let outline = a * b - rho * rho * (1.0 - FRAC_PI_4);
        (h - r) * outline
            + r * (a - r) * (b - r)
            + (a + b - 2.0 * r) * PI * r * r / 4.0
            + PI * r.ppowi(3) / 6.0
    }

    /// The most an acceptable result holds: the pivoting result with the solid in its place
    /// inside the ball about the turn.
    pub(super) fn most(&self) -> f64 {
        self.least() + self.turn.taken()
    }

    /// The pivoting result outside the ball, where it is the answer.
    pub(super) fn outside(&self) -> f64 {
        self.most() - self.turn.held()
    }

    /// The pivoting result as a boolean of primitives: the prism to `h − r`, the quarter plane's
    /// box above it, a rod along each run's path of centres and the ball at the turn.
    pub(super) fn pivot(&self) -> Shape {
        let (a, b, h) = (self.a, self.b, self.h);
        let r = self.turn.r;
        let z = h - r;
        let c = self.centre();
        [
            axis_box([0.0, r, z], [a - r, b, h]).into(),
            rod([0.0, r, z], c, r).into(),
            rod(c, [a - r, b, z], r).into(),
            sphere(c, r).into(),
        ]
        .into_iter()
        .fold(rounded_box(a, b, z, self.turn.rho).into(), |s, p: Shape| {
            Shape::bool(Op::Union, s, p)
        })
    }
}

/// `fillets/crossing-an-earlier-round` where the second round is larger than the first: the top
/// edge along `y = 0` of a box whose upright edge was rounded `rho`, rounded `r > rho`. Its chain
/// runs over the earlier round onto the next top edge, and turns there more tightly than the
/// ball: the runs are exact, and within the ball about the turn the result is open between the
/// solid and what the pivoting ball leaves (sound).
pub(super) fn crossing_an_earlier_round(rng: &mut Rng) -> FeatureDraw {
    let r = rng.range(1.0, 3.0);
    let cr = crossing(rng, r, 0.1, 0.8);
    let (base, sound) = crossing_sound(&cr);
    let exact = Exact {
        variant: Some("fillets/crossing-an-earlier-round"),
        sound: Some(sound),
        ..Default::default()
    };
    let edge = [(cr.a - cr.turn.rho) * rng.range(0.2, 0.6), 0.0, cr.h];
    (
        base.clone(),
        super::rolling::blend(Act::Fillet, vec![edge], cr.turn.r, vec![]),
        base.into(),
        exact,
    )
}

/// A [`Crossing`] whose round is `r` and whose earlier round is `lo` to `hi` times that, its box
/// reaching 1 to 8 past the ball about the turn each way.
pub(super) fn crossing(rng: &mut Rng, r: f64, lo: f64, hi: f64) -> Crossing {
    let turn = SquareTurn {
        r,
        rho: r * rng.range(lo, hi),
    };
    let big = turn.reach();
    Crossing {
        a: r + big + rng.range(2.0, 8.0),
        b: r + big + rng.range(2.0, 8.0),
        h: r + big + rng.range(1.0, 5.0),
        turn,
    }
}

/// [`Crossing`]'s base, the box with its upright edge rounded, and what its round is judged by:
/// the runs exact, and within the ball about the turn the result between the solid and what the
/// pivoting ball leaves.
pub(super) fn crossing_sound(cr: &Crossing) -> (Primitive, Sound) {
    let (a, b, h) = (cr.a, cr.b, cr.h);
    let (turn, r) = (cr.turn, cr.turn.r);
    let big = turn.reach();
    let base = rounded_box(a, b, h, turn.rho);
    let pivot = cr.pivot();
    let ball: Shape = sphere(cr.centre(), big).into();
    let outer = Shape::bool(
        Op::Union,
        pivot.clone(),
        Shape::bool(Op::Intersection, base.clone(), ball.clone()),
    );
    // Along each run, short of the ball, the round touches the top `r` in from the edge and the
    // side `r` down, and takes a corner sliver every result leaves.
    let (x, y) = (0.5 * (a - r - big), 0.5 * (b + r + big));
    let contacts = vec![
        ([x, r, h], [0.0, 0.0, 1.0]),
        ([x, 0.0, h - r], [0.0, -1.0, 0.0]),
        ([a - r, y, h], [0.0, 0.0, 1.0]),
        ([a, y, h - r], [1.0, 0.0, 0.0]),
    ];
    let away = vec![[x, 0.05 * r, h - 0.05 * r], [a - 0.05 * r, y, h - 0.05 * r]];
    // Down the corner's diagonal onto the turn: every face there is smooth in every acceptable
    // result, as the corner joins what it meets with no crease.
    let (s3, s2, s6) = (3f64.sqrt(), 2f64.sqrt(), 6f64.sqrt());
    let scan = Scan {
        from: [a + 1.0, -1.0, h + 1.0],
        along: [-1.0 / s3, 1.0 / s3, -1.0 / s3],
        across: [[1.0 / s2, 1.0 / s2, 0.0], [1.0 / s6, -1.0 / s6, -2.0 / s6]],
        half: r,
        size: turn.rho,
        curvature: false,
        same: Vec::new(),
    };
    let sound = Sound {
        zone: Some(ball),
        outside: cr.outside(),
        least: cr.least(),
        most: cr.most(),
        betti: [1, 0, 0],
        contacts,
        away,
        limits: Some(Limits::Between {
            inner: Box::new(pivot),
            outer: Box::new(outer),
        }),
        scans: vec![scan],
        ..Default::default()
    };
    (base, sound)
}

/// A shape moved by a rigid motion, each primitive in it moved.
fn moved(s: &Shape, m: &Rigid) -> Shape {
    match s {
        Shape::Prim(p) => p.moved(m).into(),
        Shape::Bool(op, a, b) => Shape::bool(*op, moved(a, m), moved(b, m)),
    }
}

/// A sound case's figures with its solid moved by `m`: the volumes stand, and its zone, points,
/// normals, limits and scans move. It holds limits that are shapes, and no probes or motions that
/// leave a scan's case as it was.
pub(super) fn sound_moved(s: Sound, m: &Rigid) -> Sound {
    assert!(s.probes.is_empty() && s.scans.iter().all(|sc| sc.same.is_empty()));
    let limits = s.limits.map(|l| match l {
        Limits::Between { inner, outer } => Limits::Between {
            inner: Box::new(moved(&inner, m)),
            outer: Box::new(moved(&outer, m)),
        },
        _ => panic!("only limits that are shapes are moved"),
    });
    Sound {
        zone: s.zone.map(|z| moved(&z, m)),
        contacts: s
            .contacts
            .into_iter()
            .map(|(p, n)| (m.point(p), m.rotate(n)))
            .collect(),
        away: s.away.into_iter().map(|p| m.point(p)).collect(),
        limits,
        scans: s
            .scans
            .into_iter()
            .map(|sc| Scan {
                from: m.point(sc.from),
                along: m.rotate(sc.along),
                across: sc.across.map(|v| m.rotate(v)),
                ..sc
            })
            .collect(),
        ..s
    }
}

/// `fillets/pocket-floor-loop` with tight corners: a block less a pocket on
/// `fillet-top-loop-with-tight-corners`' outline, 10 deep, whose floor loop is rounded in one call.
/// Filleting the concave edges of `B − C` gives the surface of the convex fillet of `C`, so the
/// pocket's space is the convex twin turned upside down: the half-turn about the line `y = 10,
/// z = 5`, which the outline's mirror symmetry in `y = 10` maps onto itself. The runs and the R6
/// corners are exact; within a ball about each tight turn the result lies between the block less
/// the pocket and the block less what the pivoting ball leaves of it (sound).
pub(super) fn pocket_floor_loop_tight(rng: &mut Rng) -> Drawn {
    let rad = if rng.next_u64().is_multiple_of(2) {
        1.5
    } else {
        rng.range(1.0, 2.0)
    };
    let tl = super::curved::TightLoop { r: rad };
    let over = Rigid {
        r: [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]],
        t: [0.0, 20.0, 10.0],
    };
    let prism = |height: f64| Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![tl.outline()],
        },
        height,
    };
    let block = axis_box([-5.0, -5.0, -5.0], [25.0, 25.0, 10.0]);
    let base = Shape::bool(Op::Difference, block.clone(), prism(11.0));
    let turns = tl.turns().map(|c| over.point(c));
    let big = tl.reach();
    let balls = Shape::bool(Op::Union, sphere(turns[0], big), sphere(turns[1], big));
    let pivot = moved(&tl.pivot(), &over);
    let widest = Shape::bool(
        Op::Union,
        pivot.clone(),
        Shape::bool(Op::Intersection, prism(10.0), balls.clone()),
    );
    let whole = block.volume();
    let ball = 4.0 * PI * big.ppowi(3) / 3.0;
    let x = rng.range(7.0, 12.0);
    // Where the fill meets the floor and the wall along y = 0, square to the run; the result's
    // outward normal points into the pocket.
    let contacts = vec![
        ([x, rad, 0.0], [0.0, 0.0, 1.0]),
        ([x, 0.0, rad], [0.0, 1.0, 0.0]),
    ];
    // Inside the ball that rolls along that run, which the fill never reaches.
    let away = vec![[x, 0.4 * rad, 0.4 * rad]];
    let (s3, s2, s6) = (3f64.sqrt(), 2f64.sqrt(), 6f64.sqrt());
    // From the pocket into its tight corner at (20, 0, 0).
    let scan = Scan {
        from: [19.0 - rad, rad + 1.0, rad + 1.0],
        along: [1.0 / s3, -1.0 / s3, -1.0 / s3],
        across: [[1.0 / s2, 1.0 / s2, 0.0], [1.0 / s6, -1.0 / s6, 2.0 / s6]],
        half: rad,
        size: 0.5,
        curvature: false,
        same: Vec::new(),
    };
    let feature = super::rolling::blend(Act::Fillet, vec![[x, 0.0, 0.0]], rad, vec![]);
    let exact = Exact {
        variant: Some("fillets/pocket-floor-loop"),
        chain: Some(vec![Step::Act(feature)]),
        sound: Some(Sound {
            zone: Some(balls),
            outside: whole - 2.0 * ball - tl.outside(),
            least: whole - tl.most(),
            most: whole - tl.least(),
            betti: [1, 0, 0],
            contacts,
            away,
            limits: Some(Limits::Between {
                inner: Box::new(Shape::bool(Op::Difference, block.clone(), widest)),
                outer: Box::new(Shape::bool(Op::Difference, block, pivot)),
            }),
            scans: vec![scan],
            ..Default::default()
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// A half cylinder of radius `big` and height `h`, its flat side on `y = 0`, with its top arc
/// rounded by a ball of radius `r` and cut square at each end by the flat side: the half cylinder
/// less the arc's ring, which takes Pappus's `π·(big − x̄)·(1 − π/4)r²`, `x̄ = r(10 − 3π)/(12 − 3π)`
/// the centroid of the square-less-quarter-disc section from the corner.
fn half_cylinder_rounded(big: f64, h: f64, r: f64) -> (Shape, f64) {
    let half = half_cylinder(big, h);
    let keep = [
        Primitive::Cylinder {
            frame: Frame::at([0.0; 3]),
            radius: big - r,
            height: h,
        },
        Primitive::Cylinder {
            frame: Frame::at([0.0; 3]),
            radius: big,
            height: h - r,
        },
        Primitive::Torus {
            frame: Frame::at([0.0, 0.0, h - r]),
            major: big - r,
            minor: r,
        },
    ]
    .into_iter()
    .map(Shape::from)
    .reduce(|a, b| Shape::bool(Op::Union, a, b))
    .expect("three parts");
    let centroid = r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let volume = FRAC_PI_2 * big * big * h - PI * (big - centroid) * (1.0 - FRAC_PI_4) * r * r;
    (Shape::bool(Op::Intersection, half, keep), volume)
}

fn half_cylinder(big: f64, h: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![vec![
                Seg::Arc {
                    center: [0.0, 0.0],
                    radius: big,
                    start: 0.0,
                    sweep: PI,
                },
                Seg::Line {
                    a: [-big, 0.0],
                    b: [big, 0.0],
                },
            ]],
        },
        height: h,
    }
}

/// `fillets/variable-radius-along-an-arc`: a half cylinder's top arc rounded by `fillet_variable`,
/// the radius changing evenly with length from one end to the other, named from either end. With
/// `r(θ)` the radius at angle θ round the arc, the ball's centre stays `r(θ)` from the top and from
/// the side, so by the contract's foot-of-the-centre rule it touches the top on the spiral
/// `ρ = big − r(θ)` and the side on the helix `z = h − r(θ)`, exactly. The surface between is open:
/// it lies between the arc rounded at the greatest radius and at the least (sound), and a ball
/// reaches no farther along the arc than its radius, so near each point the round takes at least
/// the sliver of the least radius within that reach. The draft's case and a drawn one are taken in
/// turn.
pub(super) fn variable_radius_along_an_arc(rng: &mut Rng) -> FeatureDraw {
    let draft = rng.turn(2) == 0;
    let (big, h, at_zero, at_pi) = if draft {
        (10.0, 12.0, 1.0, 2.0)
    } else {
        let a = rng.range(0.6, 1.5);
        (
            rng.range(8.0, 14.0),
            rng.range(8.0, 14.0),
            a,
            a * rng.range(1.4, 2.5),
        )
    };
    let (at_zero, at_pi) = if rng.next_u64().is_multiple_of(2) {
        (at_zero, at_pi)
    } else {
        (at_pi, at_zero)
    };
    let radius = |t: f64| at_zero + (at_pi - at_zero) * t / PI;
    let (lo, hi) = (at_zero.min(at_pi), at_zero.max(at_pi));
    // Named from the end at θ = 0 or from the end at θ = π: one solid either way.
    let from_zero = rng.next_u64().is_multiple_of(2);
    let (from, r_from, r_to) = if from_zero {
        ([big, 0.0, h], at_zero, at_pi)
    } else {
        ([-big, 0.0, h], at_pi, at_zero)
    };
    let named = rng.range(0.3, PI - 0.3);
    let mut contacts = Vec::new();
    let mut away = Vec::new();
    // A ball reaches `hi` along the arc at most, an angle of `hi / big`.
    let reach = hi / big;
    for i in 1..8 {
        let t = PI * i as f64 / 8.0;
        let (sin, cos) = t.psin_cos();
        let r = radius(t);
        contacts.push(([(big - r) * cos, (big - r) * sin, h], [0.0, 0.0, 1.0]));
        contacts.push(([big * cos, big * sin, h - r], [cos, sin, 0.0]));
        let least = radius((t - reach).max(0.0)).min(radius((t + reach).min(PI)));
        let d = 0.1 * least;
        away.push([(big - d) * cos, (big - d) * sin, h - d]);
    }
    let (inner, least) = half_cylinder_rounded(big, h, hi);
    let (outer, most) = half_cylinder_rounded(big, h, lo);
    // Square across the arc at its middle, from outside: the blend has no crease.
    let s = FRAC_PI_4.pcos();
    let scan = Scan {
        from: [0.0, big + 1.0, h + 1.0],
        along: [0.0, -s, -s],
        across: [[1.0, 0.0, 0.0], [0.0, s, -s]],
        half: 0.5 * lo,
        size: lo,
        curvature: false,
        same: Vec::new(),
    };
    let feature = Feature {
        act: Act::FilletVariable,
        points: vec![[big * named.pcos(), big * named.psin(), h], from],
        size: r_from,
        pull: None,
        radii: vec![r_to],
        matrix: None,
    };
    let exact = Exact {
        variant: Some("fillets/variable-radius-along-an-arc"),
        sound: Some(Sound {
            least,
            most,
            betti: [1, 0, 0],
            contacts,
            away,
            limits: Some(Limits::Between {
                inner: Box::new(inner),
                outer: Box::new(outer),
            }),
            scans: vec![scan],
            ..Default::default()
        }),
        ..Default::default()
    };
    let base = half_cylinder(big, h);
    (base.clone(), feature, base.into(), exact)
}

/// The plate, 6 thick on a convex counter-clockwise outline, of a `plate-all-edges` case.
fn plate(pts: &[[f64; 2]]) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: polygon(pts),
        height: PLATE,
    }
}

/// The thickness of a `plate-all-edges` case.
const PLATE: f64 = 6.0;

/// A point on each edge of the plate on `pts`, drawn along it: on its top and bottom edges and on
/// its upright edges.
fn plate_edges(rng: &mut Rng, pts: &[[f64; 2]]) -> Vec<Vec3> {
    let n = pts.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        for z in [PLATE, 0.0] {
            let t = rng.range(0.3, 0.7);
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), z]);
        }
        out.push([a[0], a[1], PLATE * rng.range(0.3, 0.7)]);
    }
    out
}

/// The union of the balls of radius `r` centred in the prism on `core` from `z0` to `z1`: the
/// prism swelled by `r`, from its pieces, any of which may have shrunk to nothing: the core
/// thickened by `r` up and down, a slab out from each side, an upright rod at each corner, a rod
/// along each edge and a ball at each corner, top and bottom. With A and L the core's area and
/// perimeter and `c = z1 − z0`, Steiner's formula gives
/// `V = Ac + (2A + Lc)r + π(L/2 + c)r² + 4πr³/3` and `S = 2A + Lc + 2π(L/2 + c)r + 4πr²`.
fn swelled(core: &[[f64; 2]], z0: f64, z1: f64, r: f64) -> (Shape, f64, f64) {
    let n = core.len();
    let mut parts: Vec<Shape> = Vec::new();
    let area = 0.5
        * (0..n)
            .map(|i| {
                let (a, b) = (core[i], core[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>();
    let mut length = 0.0;
    if area > 1e-12 {
        parts.push(
            Primitive::Extrude {
                frame: Frame::at([0.0, 0.0, z0 - r]),
                profile: polygon(core),
                height: z1 - z0 + 2.0 * r,
            }
            .into(),
        );
    }
    let c = z1 - z0;
    let levels: &[f64] = if c > 0.0 { &[z0, z1] } else { &[z0] };
    for i in 0..n {
        let (a, b) = (core[i], core[(i + 1) % n]);
        let len = (b[0] - a[0]).phypot(b[1] - a[1]);
        length += len;
        for &z in levels {
            parts.push(sphere([a[0], a[1], z], r).into());
        }
        if c > 0.0 {
            parts.push(
                Primitive::Cylinder {
                    frame: Frame::at([a[0], a[1], z0]),
                    radius: r,
                    height: c,
                }
                .into(),
            );
        }
        if len < 1e-12 {
            continue;
        }
        for &z in levels {
            parts.push(rod([a[0], a[1], z], [b[0], b[1], z], r).into());
        }
        if c > 0.0 {
            let out = [(b[1] - a[1]) / len * r, -(b[0] - a[0]) / len * r];
            parts.push(
                Primitive::Extrude {
                    frame: Frame::at([0.0, 0.0, z0]),
                    profile: polygon(&[
                        a,
                        [a[0] + out[0], a[1] + out[1]],
                        [b[0] + out[0], b[1] + out[1]],
                        b,
                    ]),
                    height: c,
                }
                .into(),
            );
        }
    }
    let shape = parts
        .into_iter()
        .reduce(|a, b| Shape::bool(Op::Union, a, b))
        .expect("a ball at least");
    let middle = PI * (length / 2.0 + c);
    let volume =
        area * c + (2.0 * area + length * c) * r + middle * r * r + 4.0 * PI * r.ppowi(3) / 3.0;
    let surface = 2.0 * area + length * c + 2.0 * middle * r + 4.0 * PI * r * r;
    (shape, volume, surface)
}

/// A plate's outline for `plate-all-edges`, of the given kind: a rectangle, a parallelogram near
/// 40 × 30 at 60°, the square of a cube, or a square bar's side.
fn plate_outline(rng: &mut Rng, kind: usize) -> Vec<[f64; 2]> {
    match kind {
        0 => {
            let (w, l) = (rng.range(20.0, 40.0), rng.range(15.0, 30.0));
            vec![[0.0, 0.0], [w, 0.0], [w, l], [0.0, l]]
        }
        1 => {
            let (a, b) = (rng.range(36.0, 44.0), rng.range(27.0, 33.0));
            let (sin, cos) = (PI / 3.0).psin_cos();
            vec![
                [0.0, 0.0],
                [a, 0.0],
                [a + b * cos, b * sin],
                [b * cos, b * sin],
            ]
        }
        2 => vec![[0.0, 0.0], [PLATE, 0.0], [PLATE, PLATE], [0.0, PLATE]],
        _ => {
            let l = rng.range(15.0, 30.0);
            vec![[0.0, 0.0], [l, 0.0], [l, PLATE], [0.0, PLATE]]
        }
    }
}

/// `fillets/plate-all-edges-at-half-thickness` (exact): every edge of a plate 6 thick filleted at
/// half its thickness, or a hair under or over it. Filleting every edge of a convex solid gives
/// the union of the balls of the radius inside it: the plate's outline inset by `r`, from `r` to
/// `6 − r`, swelled by `r`, which Steiner's formula measures. At exactly half the thickness the
/// core is flat, and a cube becomes a ball and a square bar a capsule. At half, or within 10⁻⁶
/// of it either way, the case is at a limit: a kernel may refuse. Under half, a build is judged
/// against the round at the radius as sent or the round at half, and passes if it meets either;
/// over half by a hair, no ball fits, and it is judged against the round at half. Each offset on
/// each outline is taken in turn.
pub(super) fn plate_all_edges_at_half_thickness(rng: &mut Rng) -> FeatureDraw {
    const OFF: [f64; 8] = [0.0, 1e-9, 5e-8, 2e-7, 1e-6, 1e-5, -1e-9, -5e-8];
    let [off, outline] = rng.turns([OFF.len(), 4]);
    let pts = plate_outline(rng, outline);
    let under = OFF[off];
    let r = PLATE / 2.0 - under;
    // Over half by a hair, the result is the round at half.
    let held = r.min(PLATE / 2.0);
    let core = super::inset(&pts, held);
    let (shape, volume, area) = swelled(&core, held, PLATE - held, held);
    // Under half within the band, the round at half is the other answer.
    let limit_shape = (under > 0.0 && super::inside_the_band(under)).then(|| {
        let half = PLATE / 2.0;
        let (b, v, a) = swelled(&super::inset(&pts, half), half, half, half);
        LimitShape {
            b,
            result_volume: Some(v),
            result_area: Some(a),
        }
    });
    let exact = Exact {
        variant: Some("fillets/plate-all-edges-at-half-thickness"),
        result_volume: Some(volume),
        result_area: Some(area),
        // At half, or within 10·ε of it either way, the core's flat closes: either answer.
        at_limit: (under.abs() <= 1e-6).then_some(AtLimit::Formed),
        limit_shape,
        ..Default::default()
    };
    let feature = super::rolling::blend(Act::Fillet, plate_edges(rng, &pts), r, vec![]);
    (plate(&pts), feature, shape, exact)
}

/// As [`plate_all_edges_at_half_thickness`], over half the thickness by 2·10⁻⁵ or 10⁻⁴, well past
/// the contract's band of either answer at a limit: the ball does not fit, and the fillet must be
/// refused. Each on each outline is taken in turn.
pub(super) fn plate_past_half_thickness(rng: &mut Rng) -> FeatureDraw {
    let [past, outline] = rng.turns([2, 4]);
    let pts = plate_outline(rng, outline);
    let over = if past == 0 { 2e-5 } else { 1e-4 };
    let base = plate(&pts);
    let feature = super::rolling::blend(
        Act::Fillet,
        plate_edges(rng, &pts),
        PLATE / 2.0 + over,
        vec![],
    );
    let exact = Exact {
        variant: Some("fillets/plate-all-edges-at-half-thickness"),
        ..Default::default()
    };
    (base.clone(), feature, base.into(), exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn at any angle, at 90° the square turn's figures, and elsewhere what rays from the
    /// turn find: `∫ L³/3 dΩ` over directions, each ray's length `L` to where it leaves the prism,
    /// or the pivoting result, and the ball, found by bisection on whether a point lies inside
    /// (the region is star-shaped about the turn). The same sum on 3200 × 3200 rays (scratchpad
    /// `exact/turn_check.py`) meets `held` to 1e-7 and `taken` to 7e-7 at α = 1.2 to 2.4; here a
    /// coarse grid meets them to a part in 10⁴ of the prism's share.
    #[test]
    fn a_turn_at_any_angle_meets_rays_from_the_turn() {
        for (r, rho) in [(1.5, 0.5), (2.0, 0.7), (1.0, 0.2)] {
            let sq = SquareTurn { r, rho };
            let t = Turn {
                r,
                rho,
                alpha: FRAC_PI_2,
            };
            for (a, b) in [(sq.held(), t.held()), (sq.taken(), t.taken())] {
                assert!((a - b).abs() < 1e-12 * a, "{a} against {b}");
            }
        }
        for (r, rho, alpha) in [
            (1.5, 0.5, FRAC_PI_2),
            (1.3, 0.4, 1.9),
            (0.8, 0.6, 2.4),
            (2.0, 0.3, 1.2),
        ] {
            let t = Turn { r, rho, alpha };
            let (held, taken) = rays(&t, 96);
            println!(
                "{r} {rho} {alpha}: held {:.12} {held:.12}, taken {:.12} {taken:.12}",
                t.held(),
                t.taken()
            );
            assert!(
                (held - t.held()).abs() < 1e-4 * held,
                "{held} against {}",
                t.held()
            );
            assert!(
                (taken - t.taken()).abs() < 1e-4 * held,
                "{taken} against {}",
                t.taken()
            );
        }
    }

    /// The prism's and the pivoting result's volumes inside the ball about `t`'s turn, less
    /// the second from the first, by rays from the turn on `n × n` panels of four-point Gauss.
    fn rays(t: &Turn, n: usize) -> (f64, f64) {
        let (r, rho, alpha) = (t.r, t.rho, t.alpha);
        let big = t.reach();
        let beta = FRAC_PI_2 - alpha / 2.0;
        let (sb, cb) = beta.psin_cos();
        let normals = [[cb, sb], [cb, -sb]];
        // Along each wall from the apex into the wedge.
        let dirs = [[-sb, cb], [-sb, -cb]];
        // The distance from `p` to the wedge `n·p ≤ off`.
        let wedge = |p: [f64; 2], off: f64| {
            if normals.iter().all(|n| n[0] * p[0] + n[1] * p[1] <= off) {
                return 0.0;
            }
            let ax = off / (alpha / 2.0).psin();
            let q = [p[0] - ax, p[1]];
            dirs.iter()
                .map(|d| {
                    let l = (q[0] * d[0] + q[1] * d[1]).max(0.0);
                    (q[0] - l * d[0]).phypot(q[1] - l * d[1])
                })
                .fold(f64::INFINITY, f64::min)
        };
        let prism = |p: Vec3| p[2] <= r && wedge([p[0], p[1]], r - rho) <= rho;
        let upper = |p: Vec3| p[2] >= 0.0 && wedge([p[0], p[1]], 0.0).phypot(p[2]) <= r;
        let length = |e: Vec3, inside: &dyn Fn(Vec3) -> bool| {
            let at = |l: f64| [e[0] * l, e[1] * l, e[2] * l];
            if inside(at(big)) {
                return big;
            }
            let (mut lo, mut hi) = (0.0, big);
            for _ in 0..50 {
                let mid = 0.5 * (lo + hi);
                if inside(at(mid)) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            lo
        };
        let mut held = 0.0;
        let mut pivot = 0.0;
        gauss_grid(n, [-1.0, 1.0], [0.0, PI], |u, f, wt| {
            let sn = (1.0 - u * u).sqrt();
            let e = [sn * f.pcos(), sn * f.psin(), u];
            let lp = length(e, &prism);
            let lu = if u > 0.0 { length(e, &upper) } else { lp };
            held += 2.0 * wt * lp.ppowi(3) / 3.0;
            pivot += 2.0 * wt * lu.ppowi(3) / 3.0;
        });
        (held, held - pivot)
    }

    /// Four-point Gauss on `n × n` panels of `[a] × [b]`, `g(x, y, weight)` taking each node.
    fn gauss_grid(n: usize, a: [f64; 2], b: [f64; 2], mut g: impl FnMut(f64, f64, f64)) {
        const X: [f64; 4] = [
            -0.861_136_311_594_053,
            -0.339_981_043_584_856,
            0.339_981_043_584_856,
            0.861_136_311_594_053,
        ];
        const W: [f64; 4] = [
            0.347_854_845_137_454,
            0.652_145_154_862_546,
            0.652_145_154_862_546,
            0.347_854_845_137_454,
        ];
        let nodes = |lo: f64, hi: f64| {
            let h = (hi - lo) / n as f64;
            (0..n)
                .flat_map(move |k| {
                    let mid = lo + (k as f64 + 0.5) * h;
                    X.iter()
                        .zip(W)
                        .map(move |(x, w)| (mid + 0.5 * h * x, 0.5 * h * w))
                })
                .collect::<Vec<_>>()
        };
        let (us, fs) = (nodes(a[0], a[1]), nodes(b[0], b[1]));
        for &(u, wu) in &us {
            for &(f, wf) in &fs {
                g(u, f, wu * wf);
            }
        }
    }

    /// The ball's share of the corner against a direct sum over its plan: for each `u`, the
    /// length in `v` the prism and the ball's disc share, at each height `w`, by the midpoint rule
    /// in `w` and `u` and the exact chord in `v`.
    #[test]
    fn a_square_turns_volumes_meet_a_sum_over_slices() {
        let t = SquareTurn { r: 1.5, rho: 0.5 };
        // The draft's figure for what each ball may add, 4.616929.
        assert!((t.taken() - 4.616929).abs() < 1e-6, "{}", t.taken());
        let (r, rho, big) = (t.r, t.rho, t.reach());
        let near = r - rho;
        let n = 1200;
        let (dw, du) = ((big + r) / n as f64, 2.0 * big / n as f64);
        let mut held = 0.0;
        for i in 0..n {
            let w = -big + dw * (i as f64 + 0.5);
            let b = (big * big - w * w).max(0.0).sqrt();
            for j in 0..n {
                let u = -big + du * (j as f64 + 0.5);
                if u > r || u.abs() >= b {
                    continue;
                }
                let c = (b * b - u * u).sqrt();
                let mut top = c.min(r);
                if u > near {
                    top = top.min(near + (rho * rho - (u - near).ppowi(2)).max(0.0).sqrt());
                }
                held += (top + c).max(0.0) * du * dw;
            }
        }
        assert!((held - t.held()).abs() < 0.1, "{held} {}", t.held());
    }

    /// A crossing's pivoting shape against its stated volume, by a jittered sample over the top
    /// layer, where it differs from the plain prism; and its share of the ball about the turn, the
    /// solid's share less what the pivoting ball takes there, by a jittered sample over the ball.
    #[test]
    fn a_crossings_pivot_holds_what_its_volumes_say() {
        let cr = Crossing {
            a: 9.0,
            b: 8.0,
            h: 7.0,
            turn: SquareTurn { r: 1.5, rho: 0.6 },
        };
        let (pivot, c, big) = (cr.pivot(), cr.centre(), cr.turn.reach());
        let z0 = cr.h - cr.turn.r;
        let mut jitter = Rng::new(3);
        let h = 0.05;
        let mut count = |lo: Vec3, n: [usize; 3], keep: &dyn Fn(Vec3) -> bool| {
            let mut all = 0usize;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for k in 0..n[2] {
                        let p = [
                            lo[0] + h * (i as f64 + jitter.range(0.0, 1.0)),
                            lo[1] + h * (j as f64 + jitter.range(0.0, 1.0)),
                            lo[2] + h * (k as f64 + jitter.range(0.0, 1.0)),
                        ];
                        all += (keep(p) && crate::oracle::contains(&pivot, p)) as usize;
                    }
                }
            }
            all as f64 * h * h * h
        };
        let outline = 72.0 - 0.36 * (1.0 - FRAC_PI_4);
        let v = z0 * outline + count([0.0, 0.0, z0], [180, 160, 30], &|_| true);
        assert!((v - cr.least()).abs() < 0.05, "{v} {}", cr.least());
        let m = (2.0 * big / h).ceil() as usize;
        let inside = |p: Vec3| (0..3).map(|q| (p[q] - c[q]).powi(2)).sum::<f64>() < big * big;
        let shared = count(c.map(|x| x - big), [m; 3], &inside);
        let want = cr.turn.held() - cr.turn.taken();
        assert!((shared - want).abs() < 0.1, "{shared} {want}");
    }

    /// The half-turn that sets the convex twin upside down maps its prism onto itself, so the
    /// pocket's limits are the twin's; and the pocket's volumes are the block's less the twin's.
    #[test]
    fn a_pocket_is_its_convex_twin_turned_over() {
        let mut rng = Rng::new(11);
        let (a, _, exact) = pocket_floor_loop_tight(&mut rng);
        let sound = exact.sound.unwrap();
        let over = Rigid {
            r: [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]],
            t: [0.0, 20.0, 10.0],
        };
        let tl = super::super::curved::TightLoop { r: 1.5 };
        let prism: Shape = Primitive::Extrude {
            frame: Frame::at([0.0; 3]),
            profile: Profile {
                loops: vec![tl.outline()],
            },
            height: 10.0,
        }
        .into();
        let turned = moved(&prism, &over);
        let mut jitter = Rng::new(2);
        for _ in 0..20000 {
            let p = [
                jitter.range(-1.0, 21.0),
                jitter.range(-1.0, 21.0),
                jitter.range(-1.0, 11.0),
            ];
            let (x, y) = (
                crate::oracle::contains(&prism, p),
                crate::oracle::contains(&turned, p),
            );
            assert_eq!(x, y, "{p:?}");
            // Below the floor and outside the pocket the block is whole: every result holds it.
            if p[2] < 0.0 {
                assert_eq!(sound.limits.as_ref().unwrap().at(p), Some(true), "{p:?}");
            }
        }
        assert!(sound.least < sound.most && sound.outside < sound.least);
        assert!(matches!(a, Shape::Bool(Op::Difference, ..)));
    }

    /// A half cylinder's arc rounded at one radius, against its own jittered sample: R 10, H 12,
    /// at the variable round's limits 1 and 2.
    #[test]
    fn a_rounded_half_cylinder_holds_what_pappus_says() {
        for r in [1.0, 2.0] {
            let (shape, volume) = half_cylinder_rounded(10.0, 12.0, r);
            let mut jitter = Rng::new(7);
            let h = 0.05;
            let (z0, mut n) = (12.0 - r, 0usize);
            for i in 0..400 {
                for j in 0..200 {
                    for k in 0..(r / h) as usize {
                        let p = [
                            -10.0 + h * (i as f64 + jitter.range(0.0, 1.0)),
                            h * (j as f64 + jitter.range(0.0, 1.0)),
                            z0 + h * (k as f64 + jitter.range(0.0, 1.0)),
                        ];
                        n += crate::oracle::contains(&shape, p) as usize;
                    }
                }
            }
            let v = FRAC_PI_2 * 100.0 * z0 + n as f64 * h * h * h;
            assert!((v - volume).abs() < 0.05, "{r} {v} {volume}");
        }
    }

    /// Steiner's figures for the plates against the swelled shape's own sample, and at half the
    /// thickness a cube's ball and a bar's capsule in closed form.
    #[test]
    fn a_swelled_plate_holds_what_steiner_says() {
        let (_, v, a) = swelled(&[[3.0, 3.0]; 4], 3.0, 3.0, 3.0);
        assert!(
            (v - 36.0 * PI).abs() < 1e-12 && (a - 36.0 * PI).abs() < 1e-12,
            "{v} {a}"
        );
        let bar = [[3.0, 3.0], [17.0, 3.0], [17.0, 3.0], [3.0, 3.0]];
        let (_, v, a) = swelled(&bar, 3.0, 3.0, 3.0);
        assert!((v - (9.0 * PI * 14.0 + 36.0 * PI)).abs() < 1e-9, "{v}");
        assert!((a - (6.0 * PI * 14.0 + 36.0 * PI)).abs() < 1e-9, "{a}");
        let (sin, cos) = (PI / 3.0).psin_cos();
        let pts = [
            [0.0, 0.0],
            [14.0, 0.0],
            [14.0 + 9.0 * cos, 9.0 * sin],
            [9.0 * cos, 9.0 * sin],
        ];
        for under in [0.0, 0.5] {
            let r = 3.0 - under;
            let core = super::super::inset(&pts, r);
            let (shape, v, _) = swelled(&core, r, 6.0 - r, r);
            let mut jitter = Rng::new(9);
            let h = 0.06;
            let mut n = 0usize;
            for i in 0..(20.0 / h) as usize {
                for j in 0..(8.0 / h) as usize {
                    for k in 0..(6.0 / h) as usize {
                        let p = [
                            h * (i as f64 + jitter.range(0.0, 1.0)),
                            h * (j as f64 + jitter.range(0.0, 1.0)),
                            h * (k as f64 + jitter.range(0.0, 1.0)),
                        ];
                        n += crate::oracle::contains(&shape, p) as usize;
                    }
                }
            }
            let got = n as f64 * h * h * h;
            assert!((got - v).abs() < 0.5, "{under} {got} {v}");
        }
    }

    /// The drawn plates' areas by Cauchy's surface area formula: a convex body's area is four
    /// times its mean shadow (L. A. Santaló, *Integral Geometry and Geometric Probability*, 1976,
    /// ch. 13). The swelled plate is the core's prism plus a ball, so its shadow along `u` is the
    /// prism's shadow, the hull of its corners seen along `u`, swelled by `r` in the plane: area
    /// `a + rp + πr²` for the hull's area `a` and perimeter `p`. The mean is a midpoint sum over
    /// the half sphere in `cos θ` and `φ`; the hull's corners change at creases, so it meets
    /// Steiner's figure to a few parts in 10⁶, not to rounding.
    #[test]
    fn a_swelled_plate_s_area_is_four_times_its_mean_shadow() {
        let hull = |mut q: Vec<[f64; 2]>| {
            q.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let turn = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
                (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
            };
            let mut h: Vec<[f64; 2]> = Vec::new();
            for pass in [q.clone(), q.into_iter().rev().collect()] {
                let start = h.len();
                for p in pass {
                    while h.len() >= start + 2 && turn(h[h.len() - 2], h[h.len() - 1], p) <= 0.0 {
                        h.pop();
                    }
                    h.push(p);
                }
                h.pop();
            }
            let n = h.len();
            let (mut a, mut l) = (0.0, 0.0);
            for i in 0..n {
                let (p, q) = (h[i], h[(i + 1) % n]);
                a += 0.5 * (p[0] * q[1] - q[0] * p[1]);
                l += (q[0] - p[0]).phypot(q[1] - p[1]);
            }
            (a.abs(), l)
        };
        let dot3 = |a: Vec3, b: Vec3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let mut rng = Rng::new(17);
        for i in 0..8 {
            let pts = plate_outline(&mut rng, i % 4);
            let r = if i % 2 == 0 { 2.5 } else { PLATE / 2.0 - 1e-5 };
            let core = super::super::inset(&pts, r);
            let (_, _, want) = swelled(&core, r, PLATE - r, r);
            let corners: Vec<Vec3> = [r, PLATE - r]
                .iter()
                .flat_map(|&z| core.iter().map(move |c| [c[0], c[1], z]))
                .collect();
            let (nc, nphi) = (400, 800);
            let mut sum = 0.0;
            for j in 0..nc {
                let cz = (j as f64 + 0.5) / nc as f64;
                let sz = (1.0 - cz * cz).sqrt();
                for k in 0..nphi {
                    let (sp, cp) = (TAU * (k as f64 + 0.5) / nphi as f64).psin_cos();
                    // Two unit vectors square to u = (sz cp, sz sp, cz) and to each other.
                    let e1 = [-sp, cp, 0.0];
                    let e2 = [-cz * cp, -cz * sp, sz];
                    let seen = corners
                        .iter()
                        .map(|p| [dot3(*p, e1), dot3(*p, e2)])
                        .collect();
                    let (a, l) = hull(seen);
                    sum += a + r * l + PI * r * r;
                }
            }
            // Over the half sphere, of area 2π, and both halves alike.
            let mean = sum / (nc * nphi) as f64;
            let got = 4.0 * mean;
            assert!(
                (got - want).abs() < 1e-5 * want,
                "{i}: {got} against {want}"
            );
        }
    }
}
