//! Booleans whose meeting is degenerate or decided by a hair: planes through a ball's pole or a
//! cone's apex, a torus cut through its node, rods crossing at a node or with radii a hair apart, a
//! ball against a rod off its axis, sectors of one ball sharing their apex, a ball filling a ring's
//! tube, voids that touch the skin, holes and boxes a hair from a face, and a shaft a hair off its
//! bore's axis. Each expected value is a closed form or the suite's own integral.

use super::*;

fn plus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The point at `l` in the frame's coordinates.
fn at(f: &Frame, l: Vec3) -> Vec3 {
    at_frame(f, l)
}

/// The direction at `l` in the frame's coordinates.
fn toward(f: &Frame, l: Vec3) -> Vec3 {
    framed(f, l).1
}

/// The box from `lo` to `hi` in the frame's coordinates.
pub(super) fn frame_box(f: &Frame, lo: Vec3, hi: Vec3) -> Primitive {
    Primitive::Box {
        frame: Frame {
            origin: at(f, lo),
            ..*f
        },
        size: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]],
    }
}

/// The part of the half-space `n·(p − c) ≥ dist` within `reach` of `c` along every axis of a frame
/// whose z is the unit `n`: a box, so that the operand is a solid of finite size.
pub(super) fn beyond(c: Vec3, n: Vec3, dist: f64, reach: f64) -> Primitive {
    let f = Frame::along(c, n);
    frame_box(&f, [-reach, -reach, dist], [reach, reach, reach])
}

/// A frame turned at random about `origin`.
fn any_frame(r: &mut Rng, origin: Vec3) -> Frame {
    turned_frame(r, origin)
}

/// ∫ f over [a, b] by the tanh–sinh rule (H. Takahasi and M. Mori, "Double exponential formulas
/// for numerical integration", Publ. RIMS Kyoto Univ. 9, 1974, pp. 721–741). Its nodes crowd
/// toward the ends doubly exponentially, so an integrand smooth inside the range converges to
/// rounding even where it has a square root's singularity at an end, or one just past it. The step
/// halves until two answers agree to a part in 10¹³, or to 10⁻¹⁴ absolute; panics if they never
/// do, since an expected value that has not converged is no expected value.
pub(super) fn ends(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    if b <= a {
        return 0.0;
    }
    let half = 0.5 * (b - a);
    // The node at t, as its distances from each end, and its weight.
    let node = |t: f64| {
        let u = FRAC_PI_2 * 0.5 * (t.pexp() - (-t).pexp());
        let e = (2.0 * u.abs()).pexp();
        let near = (b - a) / (1.0 + e);
        let cosh_t = 0.5 * (t.pexp() + (-t).pexp());
        let cosh_u = 0.5 * (u.pexp() + (-u).pexp());
        let w = half * FRAC_PI_2 * cosh_t / (cosh_u * cosh_u);
        let x = if t >= 0.0 { b - near } else { a + near };
        (x, near, w)
    };
    let sum = |h: f64, odd: bool| {
        let mut s = 0.0;
        let n = (4.5 / h).ceil() as i64;
        for k in -n..=n {
            if odd && k % 2 == 0 {
                continue;
            }
            let (x, near, w) = node(k as f64 * h);
            if near <= 0.0 || x <= a || x >= b || w == 0.0 {
                continue;
            }
            s += w * f(x);
        }
        s
    };
    let mut h = 0.5;
    let mut total = sum(h, false);
    let mut last = total * h;
    for _ in 0..12 {
        h *= 0.5;
        total += sum(h, true);
        let next = total * h;
        if (next - last).abs() <= 1e-13 * next.abs() || (next - last).abs() <= 1e-14 {
            return next;
        }
        last = next;
    }
    panic!("the integral over [{a}, {b}] did not converge: {last}");
}

/// The area two discs of radii `p` and `q` with centres `d` apart share, whichever holds the other.
pub(super) fn disc_overlap(p: f64, q: f64, d: f64) -> f64 {
    if d >= p + q {
        0.0
    } else if d <= (p - q).abs() {
        PI * p.min(q).ppowi(2)
    } else {
        circle_lens(p, q, d).0
    }
}

/// The ball of radius 10 cut by a plane: square to a line across its polar axis, 10⁻² to 10⁻⁶ from
/// the axis or through it, so that the cut circle passes a hair beside both poles; or through one
/// pole, its normal leaning π/4, 1.1 or 2.0 from the axis. Each plane is turned 0, 1, π/2, π, 3π/2
/// or 4 about the axis, so the cut meets the ball's seam or not. What the ball keeps beyond the
/// plane is a cap of height h: `πh²(3r − h)/3`, its skin `2πrh` and the disc of the cut. The seven
/// planes, and the six turns, are each taken in turn.
pub(super) fn sphere_pole_cut(r: &mut Rng) -> Drawn {
    let rad = 10.0;
    let c = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, c);
    let (plane, turned) = (r.turn(7), r.turn(6));
    let turn = [0.0, 1.0, FRAC_PI_2, PI, 3.0 * FRAC_PI_2, 4.0][turned];
    let (s, co) = turn.psin_cos();
    let across = toward(&f, [co, s, 0.0]);
    let pole = if r.next_u64().is_multiple_of(2) {
        f.z
    } else {
        scale3(f.z, -1.0)
    };
    let (normal, dist) = if plane < 4 {
        (across, [1e-2, 1e-4, 1e-6, 0.0][plane])
    } else {
        let lean = [FRAC_PI_4, 1.1, 2.0][plane - 4];
        let (sl, cl) = lean.psin_cos();
        (plus(scale3(pole, cl), scale3(across, sl)), rad * cl)
    };
    let h = rad - dist;
    let exact = Exact {
        intersection_volume: Some(PI * h * h * (3.0 * rad - h) / 3.0),
        intersection_area: Some(2.0 * PI * rad * h + PI * (rad * rad - dist * dist)),
        variant: Some("booleans/degenerate/sphere-cut-beside-or-through-a-pole"),
        ..Default::default()
    };
    let ball = Primitive::Sphere {
        frame: f,
        radius: rad,
    };
    (
        ball.into(),
        beyond(c, normal, dist, rad + 2.0).into(),
        exact,
    )
}

/// A cone of base radius 6 and height 8, or its frustum to height 4, cut by a plane through its
/// apex: through the axis (d = 0), through a chord of the base 3 from the axis, turned 0, ±φ (an
/// end of the chord on the seam), 1, π and 4, tangent along a generator (d = 6), or meeting the
/// cone only at its apex (d = 9). The piece beyond the plane is the cone over a segment of its
/// base, of half-angle `φ = acos(d/a)`: volume `(H/3)·a²(φ − sin φ cos φ)`; its skin the base
/// segment, the side over 2φ of the base, `a·L·φ` with L the slant, and the triangle of the cut,
/// `a·sin φ·√(H² + d²)`. The frustum keeps that less the same piece scaled by ½ about the apex; the
/// plane meeting the cone only at its apex misses the frustum, whose top rim comes nearest, `H(d −
/// a)/(2√(H² + d²))` from it. The nine planes, the chord's six turns among them, are taken in turn.
pub(super) fn cone_apex_cut(r: &mut Rng) -> Drawn {
    let (a, hgt) = (6.0, 8.0);
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let plane = r.turn(9);
    let d: f64 = match plane {
        0 => 0.0,
        1..=6 => 3.0,
        7 => 6.0,
        _ => 9.0,
    };
    let phi = (d / a).min(1.0).pacos();
    let turn = if d == 3.0 {
        [0.0, phi, -phi, 1.0, PI, 4.0][plane - 1]
    } else {
        r.range(0.0, TAU)
    };
    let frustum = r.next_u64().is_multiple_of(4);
    let (s, co) = turn.psin_cos();
    let norm = hgt.phypot(d);
    let normal = toward(&f, [hgt * co / norm, hgt * s / norm, d / norm]);
    let dist = hgt * d / norm;
    let (sp, cp) = phi.psin_cos();
    let segment = a * a * (phi - sp * cp);
    let slant = a.phypot(hgt);
    let side = a * slant * phi;
    let triangle = a * sp * norm;
    let volume = hgt / 3.0 * segment;
    let (solid, volume, area) = if frustum {
        (
            cone(f, a, a / 2.0, hgt / 2.0),
            volume * 7.0 / 8.0,
            segment * 1.25 + (side + triangle) * 0.75,
        )
    } else {
        (cone(f, a, 0.0, hgt), volume, segment + side + triangle)
    };
    let gap = if frustum && d > a {
        hgt * (d - a) / (2.0 * norm)
    } else {
        0.0
    };
    let exact = Exact {
        intersection_volume: Some(volume),
        intersection_area: Some(area),
        distance: Some(gap),
        variant: Some("booleans/degenerate/cone-cut-through-its-apex"),
        ..Default::default()
    };
    (
        solid.into(),
        beyond(origin, normal, dist, 12.0).into(),
        exact,
    )
}

/// The cube from (−5, −5, −10) to (5, 5, 0) against the half-space z ≥ s·y, s = 10⁻⁶: a wedge
/// 10 long under the top, 5·s thick at y = −5, of volume `10·5·5s/2`. Its skin is the top, the
/// slope beneath it, two triangles and the strip at y = −5.
pub(super) fn half_space_millionth(r: &mut Rng) -> Drawn {
    let s = 1e-6;
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let cube = frame_box(&f, [-5.0, -5.0, -10.0], [5.0, 5.0, 0.0]);
    let norm = 1.0f64.phypot(s);
    let normal = toward(&f, [0.0, -s / norm, 1.0 / norm]);
    let exact = Exact {
        intersection_volume: Some(10.0 * 5.0 * 5.0 * s / 2.0),
        intersection_area: Some(25.0 * s + 50.0 + 50.0 * norm + 50.0 * s),
        variant: Some("booleans/tolerance/half-space-a-millionth-off-a-face"),
        ..Default::default()
    };
    (cube.into(), beyond(origin, normal, 0.0, 20.0).into(), exact)
}

/// A block 20 × 20 × 10 and a rod of radius 5 through it whose side passes `g` inside the face
/// x = 0: from 10⁻⁵ inside to 10⁻⁵ past it, through the tolerance. What the rod keeps of the block
/// is its disc less the segment past the face, `10·(25π − segment)`. The block less the rod is a
/// ring while the rod stays inside, and one piece with no tunnel once it breaks through; within
/// ten tolerances of the face either is right, so its Betti numbers are asked only farther out. The
/// nine offsets are taken in turn.
pub(super) fn hole_near_breaking(r: &mut Rng) -> Drawn {
    let rad = 5.0;
    let g: f64 = [1e-6, 5e-8, -5e-8, -9e-8, -1.5e-7, -3e-7, -1e-6, 1e-5, -1e-5][r.turn(9)];
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let block = frame_box(&f, [0.0; 3], [20.0, 20.0, 10.0]);
    let rodf = Frame {
        origin: at(&f, [rad + g, 10.0, -1.0]),
        ..f
    };
    let rod = Primitive::Cylinder {
        frame: rodf,
        radius: rad,
        height: 12.0,
    };
    // The segment of depth s past the face: half-angle θ, written so that it stays exact for a
    // depth far under the radius.
    let s = (-g).max(0.0);
    let theta = 2.0 * (s / (2.0 * rad)).sqrt().pasin();
    let chord = 2.0 * (s * (2.0 * rad - s)).sqrt();
    let segment = rad * rad * theta - (rad - s) * chord / 2.0;
    let disc = PI * rad * rad - segment;
    let rim = TAU * rad - 2.0 * rad * theta;
    let betti = (g.abs() >= 1e-5).then_some(if g > 0.0 { [1, 1, 0] } else { [1, 0, 0] });
    let exact = Exact {
        intersection_volume: Some(10.0 * disc),
        intersection_area: Some(2.0 * disc + 10.0 * (rim + chord)),
        betti_difference: betti,
        variant: Some("booleans/tolerance/hole-a-hair-from-breaking-through"),
        ..Default::default()
    };
    (block.into(), rod.into(), exact)
}

/// A cylinder of radius 4 and height 6 and a box x 0 to 3, y 3 to 4 + s, as tall, whose side x = 0
/// passes through the circle's top point (0, 4), the box reaching past it by s from 90 tolerances
/// to half of one. What they share is the part of the box's plan under the arc,
/// `8·asin(√7/4) − 1.5√7` whatever s is, times 6: the union is right only if the box's face past
/// the circle, narrower than any feature, is kept. The three reaches are taken in turn.
pub(super) fn box_past_cylinder_top(r: &mut Rng) -> Drawn {
    let s = [9e-6, 2e-7, 5e-8][r.turn(3)];
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let cyl = Primitive::Cylinder {
        frame: f,
        radius: 4.0,
        height: 6.0,
    };
    let block = frame_box(&f, [0.0, 3.0, 0.0], [3.0, 4.0 + s, 6.0]);
    let r7 = 7f64.sqrt();
    let arc = (r7 / 4.0).pasin();
    let shared = 8.0 * arc - 1.5 * r7;
    // Dropping the strip moves the union's volume and area by far less than their bounds, so
    // from two tolerances wide it is asked for point by point, across its middle.
    let marked = if s >= 2.0 * crate::run::TOLERANCE {
        [1.5, 3.0, 4.5]
            .map(|z| Marked {
                op: Op::Union,
                swap: false,
                at: at(&f, [0.0, 4.0 + s / 2.0, z]),
                across: Some(toward(&f, [-1.0, 0.0, 0.0])),
            })
            .to_vec()
    } else {
        Vec::new()
    };
    let exact = Exact {
        intersection_volume: Some(6.0 * shared),
        intersection_area: Some(2.0 * shared + 6.0 * (r7 + 1.0 + 4.0 * arc)),
        betti_union: Some([1, 0, 0]),
        marked,
        variant: Some("booleans/tolerance/box-a-hair-past-a-cylinder-top"),
        ..Default::default()
    };
    (cyl.into(), block.into(), exact)
}

/// A ring of major radius 6 and tube radius 2, and a ball on its centre circle: of the tube's
/// radius, touching the skin along a whole meridian circle, or smaller by a factor 10⁻⁹ to 10⁻⁵;
/// or a ball of radius 1 touching the tube's top from outside. The ball inside is what they share,
/// and the ring less it is one piece round a void, `[1, 1, 1]`, whether the void touches the skin
/// along the circle or not.
pub(super) fn ball_in_ring_tube(r: &mut Rng) -> Drawn {
    let (major, minor) = (6.0, 2.0);
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let ring = Primitive::Torus {
        frame: f,
        major,
        minor,
    };
    let t = if r.next_u64().is_multiple_of(3) {
        0.0
    } else {
        r.range(0.0, TAU)
    };
    let (s, c) = t.psin_cos();
    let on_spine = [major * c, major * s, 0.0];
    let exact = |vol: f64, area: f64, difference: Option<[u64; 3]>| Exact {
        intersection_volume: Some(vol),
        intersection_area: Some(area),
        distance: Some(0.0),
        betti_union: Some([1, 1, 0]),
        betti_difference: difference,
        variant: Some("booleans/touching/ball-in-a-ring-tube-along-a-meridian"),
        ..Default::default()
    };
    match r.turn(5) {
        0 => {
            let ball = sphere(at(&f, [on_spine[0], on_spine[1], minor + 1.0]), 1.0);
            (ring.into(), ball.into(), exact(0.0, 0.0, None))
        }
        k => {
            let rad = if k == 1 {
                minor
            } else {
                minor * (1.0 - [1e-9, 1e-7, 1e-5][k - 2])
            };
            let ball = sphere(at(&f, on_spine), rad);
            let e = exact(
                4.0 * PI * rad.ppowi(3) / 3.0,
                4.0 * PI * rad * rad,
                Some([1, 1, 1]),
            );
            (ring.into(), ball.into(), e)
        }
    }
}

/// A solid less a tool inside it that touches its skin: a cube of 10 less the ball touching its
/// six faces, a void touching each along a point, `[1, 0, 1]`; a 10 × 10 × 8 prism less the
/// cylinder touching its four sides, which leaves four corners joined along the lines of contact
/// in a ring, `[1, 1, 0]`; and a cube of 10 less a rod of radius 2 and length 6 lying against its
/// face x = 0 inside, a void touching it along a line, `[1, 0, 1]`. The three are taken in turn.
pub(super) fn void_touching_skin(r: &mut Rng) -> Drawn {
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let (a, b, vol, area, betti) = match r.turn(3) {
        0 => (
            frame_box(&f, [0.0; 3], [10.0; 3]),
            Primitive::Sphere {
                frame: Frame {
                    origin: at(&f, [5.0; 3]),
                    ..f
                },
                radius: 5.0,
            },
            500.0 * PI / 3.0,
            100.0 * PI,
            [1, 0, 1],
        ),
        1 => (
            frame_box(&f, [0.0; 3], [10.0, 10.0, 8.0]),
            Primitive::Cylinder {
                frame: Frame {
                    origin: at(&f, [5.0, 5.0, 0.0]),
                    ..f
                },
                radius: 5.0,
                height: 8.0,
            },
            200.0 * PI,
            130.0 * PI,
            [1, 1, 0],
        ),
        _ => (
            frame_box(&f, [0.0; 3], [10.0; 3]),
            rod(at(&f, [2.0, 2.0, 5.0]), at(&f, [2.0, 8.0, 5.0]), 2.0),
            24.0 * PI,
            32.0 * PI,
            [1, 0, 1],
        ),
    };
    let exact = Exact {
        intersection_volume: Some(vol),
        intersection_area: Some(area),
        betti_difference: Some(betti),
        variant: Some("booleans/touching/void-touching-the-skin"),
        ..Default::default()
    };
    (a.into(), b.into(), exact)
}

/// What a long rod of radius `big` along x and a long rod of radius `small` along y, its axis `d`
/// above the first's, share: at each height z their sections are strips, so it is
/// `∫ 4·√(small² − (z − d)²)·√(big² − z²) dz` over the heights both reach. The roots vanish at the
/// ends, which the tanh–sinh rule takes as they are.
pub(super) fn crossing_rods(big: f64, small: f64, d: f64) -> f64 {
    let lo = (d - small).max(-big);
    let hi = (d + small).min(big);
    let f = |z: f64| {
        let p = (small * small - (z - d) * (z - d)).max(0.0);
        let q = (big * big - z * z).max(0.0);
        4.0 * p.sqrt() * q.sqrt()
    };
    ends(f, lo, hi)
}

/// Two rods along x and y, the second's axis `d` above the first's, as long as their crossing
/// needs and more.
fn rods(f: &Frame, big: f64, small: f64, d: f64) -> (Primitive, Primitive) {
    let (la, lb) = (small + 3.0, big + 3.0);
    (
        rod(at(f, [-la, 0.0, 0.0]), at(f, [la, 0.0, 0.0]), big),
        rod(at(f, [0.0, -lb, d]), at(f, [0.0, lb, d]), small),
    )
}

/// A rod of radius 5 along x crossed by a rod of radius 2 along y, its axis d above: through the
/// middle, at 1.5, at 3, where the narrow rod touches the wide one's skin from inside at one node
/// where the two loops of their meeting meet, and at 4, and 3 ± 10⁻⁹, 10⁻⁷ and 10⁻⁵; and an outer
/// twin of radii 4 and 1.5 touching from outside at d = 5.5, and 5.5 ± 5·10⁻⁸ and 10⁻⁵. Within ten
/// tolerances of touching the twins may share a lens or nothing; 10⁻⁵ past it they share one lens
/// 10⁻⁵ thick, far under the operands' bound, or nothing at all, so the lens's pieces and a point
/// in its middle are asked. The fifteen placings are taken in turn.
pub(super) fn rod_node(r: &mut Rng) -> Drawn {
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let k = r.turn(15);
    let (big, small, d) = if k < 5 {
        let d = 5.5 + [0.0, 5e-8, -5e-8, 1e-5, -1e-5][k];
        (4.0, 1.5, d)
    } else {
        let d = [
            0.0,
            1.5,
            3.0,
            4.0,
            3.0 + 1e-9,
            3.0 - 1e-9,
            3.0 + 1e-7,
            3.0 - 1e-7,
            3.0 + 1e-5,
            3.0 - 1e-5,
        ][k - 5];
        (5.0, 2.0, d)
    };
    let (a, b) = rods(&f, big, small, d);
    let gap = d - big - small;
    let decided = big == 4.0 && !inside_the_band(gap) && gap != 0.0;
    let (betti_intersection, marked) = match (decided, gap < 0.0) {
        (true, true) => (
            Some([1, 0, 0]),
            vec![Marked::clear(
                Op::Intersection,
                false,
                at(&f, [0.0, 0.0, big + gap / 2.0]),
            )],
        ),
        (true, false) => (Some([0, 0, 0]), Vec::new()),
        _ => (None, Vec::new()),
    };
    let exact = Exact {
        intersection_volume: Some(crossing_rods(big, small, d)),
        distance: Some(gap.max(0.0)),
        betti_union: (gap.abs() < 1e-12).then_some([1, 0, 0]),
        betti_intersection,
        marked,
        variant: Some("booleans/degenerate/rod-crossing-a-wider-rod-touching-it-inside"),
        ..Default::default()
    };
    (a.into(), b.into(), exact)
}

/// Rods crossing square whose radii differ by a hair: 2 and 2 + δ through each other's axes, δ from
/// half a tolerance to 10⁻⁴; or both of radius 2 with their axes δ apart. They share
/// `∫ 4·√(r² − z²)·√(R² − z²) dz`, about `16r³/3 + 8r²δ`. Each δ with each kind is taken in turn.
pub(super) fn rods_a_hair_apart(r: &mut Rng) -> Drawn {
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let [hair, kind] = r.turns([5, 2]);
    let delta = [5e-8, 1e-7, 2e-7, 1e-6, 1e-4][hair];
    let (big, small, d) = if kind == 0 {
        (2.0 + delta, 2.0, 0.0)
    } else {
        (2.0, 2.0, delta)
    };
    let (a, b) = rods(&f, big, small, d);
    let exact = Exact {
        intersection_volume: Some(crossing_rods(big, small, d)),
        variant: Some("booleans/tolerance/crossing-rods-whose-radii-differ-by-a-hair"),
        ..Default::default()
    };
    (a.into(), b.into(), exact)
}

/// What a ball of radius `big` and a long rod of radius `small` whose axis passes `d` from the
/// ball's centre share: at each height along the rod, the lens of the ball's disc and the rod's,
/// `∫ lens(√(big² − z²), small, d) dz`, split where the ball's disc starts or stops holding or
/// meeting the rod's, so that each piece is smooth inside.
pub(super) fn ball_and_rod(big: f64, small: f64, d: f64) -> f64 {
    let mut cuts = vec![-big, big];
    for rho in [(d - small).abs(), d + small] {
        if rho < big {
            let z = (big * big - rho * rho).sqrt();
            cuts.extend([-z, z]);
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let f = |z: f64| disc_overlap((big * big - z * z).max(0.0).sqrt(), small, d);
    cuts.windows(2).map(|w| ends(f, w[0], w[1])).sum()
}

/// A ball against a long rod whose axis passes d from its centre: radius 10 and 2 at d = 1.5, so
/// the rod runs out over the ball's pole; a ball of radius 2 at 3 − 10⁻⁶ from the axis of a rod of
/// radius 3, its poles where the two meet; balls and rods of radius 5 with their centre and axis
/// 10⁻³ apart; a ball of radius 1 touching a rod of radius 2 from inside (d = 1), and one of radius
/// 3 touching it from outside (d = 5). The five are taken in turn.
pub(super) fn ball_beside_rod(r: &mut Rng) -> Drawn {
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let (big, small, d) = [
        (10.0, 2.0, 1.5),
        (2.0, 3.0, 3.0 - 1e-6),
        (5.0, 5.0, 1e-3),
        (1.0, 2.0, 1.0),
        (3.0, 2.0, 5.0),
    ][r.turn(5)];
    let ball = Primitive::Sphere {
        frame: f,
        radius: big,
    };
    let reach = big + 3.0;
    let shaft = rod(at(&f, [d, 0.0, -reach]), at(&f, [d, 0.0, reach]), small);
    // The equal ball and rod 10⁻³ off: the ball keeps a sliver past the rod's side, at the far
    // side from the offset, which the operands' bound would pass missing.
    let marked = if big == small && kept_across(d) {
        vec![Marked::clear(
            Op::Difference,
            false,
            at(&f, [d / 2.0 - big, 0.0, 0.0]),
        )]
    } else {
        Vec::new()
    };
    let exact = Exact {
        intersection_volume: Some(ball_and_rod(big, small, d)),
        distance: Some(0.0),
        marked,
        variant: Some("booleans/overlap/ball-and-rod-off-axis"),
        ..Default::default()
    };
    (ball.into(), shaft.into(), exact)
}

/// What a ring of major radius `major` and tube radius `minor` keeps beyond the plane x = c,
/// c ≥ 0: each circle about the axis of radius ρ > c keeps the arc `2ρ·acos(c/ρ)` of itself, so
/// it is `∫ 2ρ·acos(c/ρ)·2√(minor² − (ρ − major)²) dρ` over the radii past c.
pub(super) fn ring_beyond(major: f64, minor: f64, c: f64) -> f64 {
    let lo = c.max(major - minor);
    let f = |rho: f64| {
        let w = (minor * minor - (rho - major).ppowi(2)).max(0.0).sqrt();
        4.0 * rho * (c / rho).min(1.0).pacos() * w
    };
    ends(f, lo, major + minor)
}

/// A ring of major radius 6 and tube radius 2 cut by the plane x = c parallel to its axis: at 8,
/// touching its outside; at 7; at 4, through the node of the lemniscate it cuts from the ring's
/// skin, where the plane touches the hole; and at 4 ± δ. Beyond the plane is `ring_beyond`; what
/// is left is a ring while the plane misses the hole, and one piece once it crosses it. The nine
/// planes are taken in turn.
pub(super) fn torus_parallel_cut(r: &mut Rng) -> Drawn {
    let (major, minor) = (6.0, 2.0);
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let c: f64 = [
        8.0,
        7.0,
        4.0,
        4.0 + 1e-9,
        4.0 - 1e-9,
        4.0 + 1e-6,
        4.0 - 1e-6,
        4.0 + 1e-3,
        4.0 - 1e-3,
    ][r.turn(9)];
    let ring = Primitive::Torus {
        frame: f,
        major,
        minor,
    };
    let betti = if (c - 4.0).abs() < 1e-5 {
        None
    } else if c > 4.0 {
        Some([1, 1, 0])
    } else {
        Some([1, 0, 0])
    };
    let exact = Exact {
        intersection_volume: Some(ring_beyond(major, minor, c)),
        distance: Some(0.0),
        betti_difference: betti,
        variant: Some("booleans/degenerate/torus-cut-parallel-to-its-axis"),
        ..Default::default()
    };
    (ring.into(), beyond(origin, f.x, c, 10.0).into(), exact)
}

/// The sector of a ball of radius `rad` within the half-angle `h` of its frame's z: the profile of
/// the axis, a generator and an arc, turned whole.
pub(super) fn sector(frame: Frame, rad: f64, h: f64) -> Primitive {
    let rim = if h == FRAC_PI_2 {
        [rad, 0.0]
    } else {
        let (s, c) = h.psin_cos();
        [rad * s, rad * c]
    };
    Primitive::Revolve {
        frame,
        profile: Profile {
            loops: vec![vec![
                Seg::Line {
                    a: [0.0, 0.0],
                    b: rim,
                },
                Seg::Arc {
                    center: [0.0, 0.0],
                    radius: rad,
                    start: FRAC_PI_2 - h,
                    sweep: h,
                },
                Seg::Line {
                    a: [0.0, rad],
                    b: [0.0, 0.0],
                },
            ]],
        },
        angle: TAU,
    }
}

/// The solid angle two cones of half-angles `h1` and `h2` with a common apex and axes `s` apart
/// share, and the half-angles `ψ1`, `ψ2` about each axis of the arc of its circle inside the
/// other: by Gauss–Bonnet, `Ω = 2π − 2ψ₁cos h₁ − 2ψ₂cos h₂ − 2γ`, where γ, the turn at each corner,
/// is the angle at a corner of the spherical triangle on the two axes (M. P. do Carmo,
/// *Differential Geometry of Curves and Surfaces*, 1976, §4-5).
pub(super) fn shared_solid_angle(h1: f64, h2: f64, s: f64) -> (f64, f64, f64) {
    let (s1, c1) = h1.psin_cos();
    let (s2, c2) = h2.psin_cos();
    let (ss, cs) = s.psin_cos();
    let psi1 = ((c2 - c1 * cs) / (s1 * ss)).clamp(-1.0, 1.0).pacos();
    let psi2 = ((c1 - c2 * cs) / (s2 * ss)).clamp(-1.0, 1.0).pacos();
    let gamma = ((cs - c1 * c2) / (s1 * s2)).clamp(-1.0, 1.0).pacos();
    (
        TAU - 2.0 * psi1 * c1 - 2.0 * psi2 * c2 - 2.0 * gamma,
        psi1,
        psi2,
    )
}

/// Two sectors of one ball of radius 5, each the turn of an axis, a generator and an arc, their
/// apexes at its centre and their axes s apart: five pairs of half-angles, a hemisphere among
/// them, and three separations between where one cone holds the other's axis and where they only
/// just meet. They share the sector over the solid angle Ω both cones hold: `V = r³Ω/3`, its skin
/// `r²(Ω + ψ₁sin h₁ + ψ₂sin h₂)`. Each pair with each separation is taken in turn.
pub(super) fn sectors_sharing_apex(r: &mut Rng) -> Drawn {
    let rad = 5.0;
    let [pair, apart] = r.turns([5, 3]);
    let (h1, h2) = [
        (0.5, 0.5),
        (0.4, 0.7),
        (1.0, 0.6),
        (FRAC_PI_2, 0.8),
        (1.2, 1.0),
    ][pair];
    let k = [0.25, 0.5, 0.75][apart];
    let (lo, hi) = ((h1 - h2).abs(), h1 + h2);
    let s = lo + k * (hi - lo);
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let (ss, cs) = s.psin_cos();
    let g = Frame {
        origin,
        x: toward(&f, [cs, 0.0, -ss]),
        y: f.y,
        z: toward(&f, [ss, 0.0, cs]),
    };
    let (omega, psi1, psi2) = shared_solid_angle(h1, h2, s);
    let exact = Exact {
        intersection_volume: Some(rad.ppowi(3) * omega / 3.0),
        intersection_area: Some(rad * rad * (omega + psi1 * h1.psin() + psi2 * h2.psin())),
        variant: Some("booleans/overlap/cones-sharing-an-apex"),
        ..Default::default()
    };
    (sector(f, rad, h1).into(), sector(g, rad, h2).into(), exact)
}

/// A ring 10 long, its bore of radius 2 in a tube of radius 5, and a shaft of radius 2 longer than
/// it, the shaft's axis 4·10⁻⁴, 3.8·10⁻⁴ or 10⁻⁵ from the bore's: the commonest placement in an
/// assembly, with equal cylinders a hair apart along their whole length. What they share is the
/// crescent of the shaft outside the bore, `L·(πr² − lens(r, r, d))`; its outline is the whole
/// circle's length, as much of the bore's circle bounds it as the shaft's circle gives up. The
/// three offsets are taken in turn.
pub(super) fn shaft_off_bore(r: &mut Rng) -> Drawn {
    let (rad, len) = (2.0, 10.0);
    let d = [4e-4, 3.8e-4, 1e-5][r.turn(3)];
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = any_frame(r, origin);
    let tube = Primitive::Extrude {
        frame: f,
        profile: Profile {
            loops: vec![
                circle([0.0, 0.0], 5.0, true),
                circle([0.0, 0.0], rad, false),
            ],
        },
        height: len,
    };
    let turn = r.range(0.0, TAU);
    let (s, c) = turn.psin_cos();
    let shaft = Primitive::Cylinder {
        frame: Frame {
            origin: at(&f, [d * c, d * s, -1.0]),
            ..f
        },
        radius: rad,
        height: len + 2.0,
    };
    let crescent = PI * rad * rad - circle_lens(rad, rad, d).0;
    let exact = Exact {
        intersection_volume: Some(len * crescent),
        intersection_area: Some(2.0 * crescent + len * TAU * rad),
        variant: Some("booleans/tolerance/shaft-a-hair-off-its-bore-axis"),
        ..Default::default()
    };
    (tube.into(), shaft.into(), exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tanh_sinh_rule_takes_square_roots_at_the_ends() {
        // A half disc, π/2, and a quarter of the ball's section, by their closed forms.
        let half = ends(|x| (1.0 - x * x).sqrt(), -1.0, 1.0);
        assert!((half - FRAC_PI_2).abs() < 1e-13, "{half}");
        let v = ends(|x| x * (1.0 - x).sqrt(), 0.0, 1.0);
        assert!((v - 4.0 / 15.0).abs() < 1e-14, "{v}");
    }

    #[test]
    fn rods_of_one_radius_crossing_square_share_a_steinmetz_solid() {
        // 16r³/3 for equal radii through each other's axes.
        let v = crossing_rods(2.0, 2.0, 0.0);
        assert!((v - 16.0 * 8.0 / 3.0).abs() < 1e-11, "{v}");
        // A narrow rod wholly inside a wide one's skin keeps all of its crossing; touching from
        // outside, none.
        assert_eq!(crossing_rods(4.0, 1.5, 5.5), 0.0);
    }

    #[test]
    fn rods_whose_radii_differ_by_a_hair_share_about_eight_r_squared_delta_more() {
        let d = 1e-4;
        let v = crossing_rods(2.0 + d, 2.0, 0.0) - 16.0 * 8.0 / 3.0;
        assert!((v - 8.0 * 4.0 * d).abs() < 1e-6, "{v}");
    }

    #[test]
    fn a_ball_round_a_rods_axis_keeps_the_rod_between_its_caps() {
        // A ball of radius 5 about the axis of a rod of radius 3: the rod between z = ±4 and two
        // caps of height 1 above and below, π·9·8 + 2·π·1·(15 − 1)/3.
        let v = ball_and_rod(5.0, 3.0, 0.0);
        let want = PI * 9.0 * 8.0 + 2.0 * PI * 14.0 / 3.0;
        assert!((v - want).abs() < 1e-11, "{v} {want}");
        // A ball inside the rod is all kept; one touching it from outside, none.
        assert!((ball_and_rod(1.0, 2.0, 1.0) - 4.0 * PI / 3.0).abs() < 1e-12);
        assert_eq!(ball_and_rod(3.0, 2.0, 5.0), 0.0);
    }

    #[test]
    fn a_ring_beyond_a_plane_through_its_axis_is_half_the_ring() {
        let v = ring_beyond(6.0, 2.0, 0.0);
        assert!((v - PI * PI * 6.0 * 4.0).abs() < 1e-10, "{v}");
        assert_eq!(ring_beyond(6.0, 2.0, 8.0), 0.0);
    }

    #[test]
    fn hemispheres_whose_axes_are_s_apart_share_a_lune_of_two_pi_less_two_s() {
        let (omega, psi1, psi2) = shared_solid_angle(FRAC_PI_2, FRAC_PI_2, 0.7);
        assert!((omega - (TAU - 1.4)).abs() < 1e-12, "{omega}");
        assert!((psi1 - FRAC_PI_2).abs() < 1e-12 && (psi2 - FRAC_PI_2).abs() < 1e-12);
    }
}
