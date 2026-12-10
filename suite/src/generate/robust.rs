//! Where kernels are known to break: holes packed until the webs between them vanish, curved faces
//! that only just cross, and fillets running into other blends at corners they cannot round as one
//! ball rolls.

use super::*;
use crate::portable::Portable;

/// The area two discs of radius `rho` share with their centres `d` apart.
fn lens(rho: f64, d: f64) -> f64 {
    if d >= 2.0 * rho {
        return 0.0;
    }
    2.0 * rho * rho * (d / (2.0 * rho)).pacos() - d / 2.0 * (4.0 * rho * rho - d * d).sqrt()
}

/// A length from a twentieth to a ten-thousandth of `scale`, even in its exponent.
fn thin(r: &mut Rng, scale: f64) -> f64 {
    scale * 10f64.ppowf(r.range(-4.0, -1.3))
}

/// A plate drilled with a grid of holes packed until the web between neighbours is thin, gone
/// (each hole tangent to the next along a line) or less than nothing (each overlapping the next in
/// a lens), the outer holes a thin web from the plate's edges. One boolean of many: the plate keeps
/// its area less the holes' union, whose shared lenses the closed form adds back.
pub(super) fn dense_holes(r: &mut Rng) -> Drawn {
    let (nx, ny) = [(3, 3), (6, 4), (10, 10)][(r.next_u64() % 3) as usize];
    let rho = r.range(0.5, 2.0);
    let web = match r.next_u64() % 3 {
        0 => thin(r, rho),
        1 => 0.0,
        _ => -thin(r, rho),
    };
    let pitch = 2.0 * rho + web;
    let first = rho + thin(r, rho);
    let (w, d) = (
        2.0 * first + (nx - 1) as f64 * pitch,
        2.0 * first + (ny - 1) as f64 * pitch,
    );
    let t = r.range(1.0, 3.0);
    let mut tools = Vec::new();
    for i in 0..nx {
        for j in 0..ny {
            tools.push(Primitive::Cylinder {
                frame: Frame::at([first + i as f64 * pitch, first + j as f64 * pitch, -1.0]),
                radius: rho,
                height: t + 2.0,
            });
        }
    }
    let n = (nx * ny) as f64;
    // Neighbours along a row or a column overlap; diagonal ones, √2 pitches apart, never do.
    let pairs = ((nx - 1) * ny + nx * (ny - 1)) as f64;
    let holes = n * PI * rho * rho - pairs * lens(rho, pitch);
    let lost_arc = if pitch < 2.0 * rho {
        4.0 * rho * (pitch / (2.0 * rho)).pacos()
    } else {
        0.0
    };
    let top = w * d - holes;
    let many = Many {
        target: Some(axis_box([0.0; 3], [w, d, t])),
        tools,
        volume: top * t,
        area: 2.0 * top + 2.0 * (w + d) * t + (n * TAU * rho - pairs * lost_arc) * t,
    };
    let a = many.tools[0].clone();
    let exact = Exact {
        many: Some(many),
        ..Default::default()
    };
    (a.clone().into(), a.into(), exact)
}

/// Two cylinders crossing square, their axes `ra + rb − δ` apart for δ from a tenth to a millionth
/// of the smaller radius: they share a sliver whose boundary is one small closed curve, the
/// surfaces all but tangent along it. Its volume is `∫ 2√(ra² − z²)·2√(rb² − (z − c)²) dz` over the
/// heights both reach, integrated after `z = lo + δ(1 − cos θ)/2`, which leaves the integrand
/// smooth at both ends.
pub(super) fn crossing_near_tangent(r: &mut Rng) -> (Primitive, Primitive, Exact) {
    let (ra, rb) = (r.range(1.0, 6.0), r.range(1.0, 6.0));
    let delta = ra.min(rb) * 10f64.ppowf(r.range(-6.0, -1.0));
    let c = ra + rb - delta;
    let len = 4.0 * ra.max(rb) + 4.0;
    let a = Primitive::Cylinder {
        frame: Frame::along([-len / 2.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        radius: ra,
        height: len,
    };
    let b = Primitive::Cylinder {
        frame: Frame::along([0.0, -len / 2.0, c], [0.0, 1.0, 0.0]),
        radius: rb,
        height: len,
    };
    let lo = c - rb;
    let f = |theta: f64| {
        let z = lo + delta * (1.0 - theta.pcos()) / 2.0;
        let wa = (ra * ra - z * z).max(0.0).sqrt();
        let wb = (rb * rb - (z - c) * (z - c)).max(0.0).sqrt();
        4.0 * wa * wb * delta / 2.0 * theta.psin()
    };
    let volume = gauss(0.0, PI, 64, |t, wt| wt * f(t));
    // A lens past the band must be kept, as one piece: the point midway through it.
    let kept = kept_across(delta);
    let exact = Exact {
        intersection_volume: Some(volume),
        betti_intersection: kept.then_some([1, 0, 0]),
        marked: if kept {
            vec![Marked::clear(
                Op::Intersection,
                false,
                [0.0, 0.0, ra - delta / 2.0],
            )]
        } else {
            Vec::new()
        },
        ..Default::default()
    };
    (a, b, exact)
}

/// `∫ g over [a, b]` in `n` panels of five-point Gauss, `g(x, weight)` returning its weighted term.
pub(super) fn gauss(a: f64, b: f64, n: usize, g: impl Fn(f64, f64) -> f64) -> f64 {
    const X: [f64; 5] = [
        0.0,
        -0.538_469_310_105_683_1,
        0.538_469_310_105_683_1,
        -0.906_179_845_938_664,
        0.906_179_845_938_664,
    ];
    const W: [f64; 5] = [
        0.568_888_888_888_888_9,
        0.478_628_670_499_366_5,
        0.478_628_670_499_366_5,
        0.236_926_885_056_189_1,
        0.236_926_885_056_189_1,
    ];
    let h = (b - a) / n as f64;
    (0..n)
        .map(|k| {
            let mid = a + (k as f64 + 0.5) * h;
            X.iter()
                .zip(W)
                .map(|(x, w)| g(mid + 0.5 * h * x, 0.5 * h * w))
                .sum::<f64>()
        })
        .sum()
}

/// As `fillet-chains`, a prism on a convex polygon with every corner rounded by ρ, filleted round
/// its top loop, but by a radius `r` above ρ: the fillet runs into rounds tighter than its own
/// ball. The path of the ball's centres, the polygon inset by `r` (sharp, since the inset swallows
/// the rounds) at `h − r`, turns sharply at each corner, by the corner's own angle α. The fillet is
/// the envelope of the balls along that path, which pivot at each turn: the result is their union
/// with the prism to `h − r` and the inset polygon's prism to `h`, whose volume Steiner's formula
/// gives over the top slab, `A(h − r) + A'r + πr²L'/4 + 2πr³/3`. Within a ball of radius
/// `r(1 + 1/sin(α/2))` about each turn the corner is open, between the prism and that result
/// ([`super::tight::Turn`] works both shares of the ball); outside those balls the result is that
/// union, exact. The draw keeps the balls apart, clear of the bottom and of every other corner,
/// so that within each the prism and the inset are the corner's wedge.
pub(super) fn tight_chain(r: &mut Rng) -> FeatureDraw {
    tight_parts(r).0
}

/// The least of `m·x` over the wedge from `apex` between the unit directions `dirs`, within the
/// disc of `radius` about `centre`, which holds the apex.
fn least_over(
    apex: [f64; 2],
    dirs: [[f64; 2]; 2],
    centre: [f64; 2],
    radius: f64,
    m: [f64; 2],
) -> f64 {
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let mut least = dot(m, apex);
    let off = [apex[0] - centre[0], apex[1] - centre[1]];
    for d in dirs {
        let along = dot(off, d);
        let l = -along
            + (along * along - dot(off, off) + radius * radius)
                .max(0.0)
                .sqrt();
        least = least.min(dot(m, [apex[0] + l * d[0], apex[1] + l * d[1]]));
    }
    // The disc's own least, where it lies in the wedge.
    let p = [centre[0] - radius * m[0], centre[1] - radius * m[1]];
    let q = [p[0] - apex[0], p[1] - apex[1]];
    let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
    let turn = cross(dirs[0], dirs[1]);
    if cross(dirs[0], q) * turn >= 0.0 && cross(q, dirs[1]) * turn >= 0.0 {
        least = least.min(dot(m, p));
    }
    least
}

/// A tight chain's case and the union of balls its result must hold.
fn tight_parts(r: &mut Rng) -> (FeatureDraw, Shape) {
    let (pts, rho, rad, turns, core) = loop {
        let pts = convex_polygon(r);
        let n = pts.len();
        let limit = round_limit(&pts);
        let rho = limit * r.range(0.1, 0.3);
        let mut rad = rho * r.range(1.2, 3.0);
        // The inset must stay a polygon of the same sides: each side keeps its direction.
        let keeps = |d: f64| {
            let q = inset(&pts, d);
            (0..n).all(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let (c, e) = (q[i], q[(i + 1) % n]);
                let along = (b[0] - a[0]) * (e[0] - c[0]) + (b[1] - a[1]) * (e[1] - c[1]);
                let len = (b[0] - a[0]).phypot(b[1] - a[1]);
                along > 0.2 * len * len
            })
        };
        while !keeps(rad) {
            rad *= 0.8;
        }
        let mut rad = rad.max(1.1 * rho);
        let angles: Vec<f64> = corners(&pts).iter().map(|c| PI - c.0).collect();
        let turn = |d: f64, i: usize| super::tight::Turn {
            r: d,
            rho,
            alpha: angles[i],
        };
        let unit = |a: [f64; 2], b: [f64; 2]| {
            let l = (b[0] - a[0]).phypot(b[1] - a[1]);
            [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
        };
        // Within each turn's ball the prism is the corner's wedge less its round, and the core
        // is its wedge within `r` farther: every other side's half-plane holds those, every other
        // corner's round lies beyond the ball, and no two balls meet.
        let fits = |d: f64| {
            let core = inset(&pts, d);
            (0..n).all(|i| {
                let big = turn(d, i).reach();
                let (before, after) = ((i + n - 1) % n, (i + 1) % n);
                let dirs = [unit(pts[i], pts[before]), unit(pts[i], pts[after])];
                let o = core[i];
                let halves = (0..n).filter(|&k| k != i && k != before).all(|k| {
                    let (p, q) = (pts[k], pts[(k + 1) % n]);
                    let m = unit([0.0, 0.0], [p[1] - q[1], q[0] - p[0]]);
                    let edge = m[0] * p[0] + m[1] * p[1];
                    least_over(pts[i], dirs, o, big, m) >= edge
                        && least_over(o, dirs, o, big + d, m) >= edge + d
                });
                let others = (0..n).filter(|&k| k != i).all(|k| {
                    let far = turn(d, k).reach();
                    let gap = (o[0] - core[k][0]).phypot(o[1] - core[k][1]);
                    let round = rho / (angles[k] / 2.0).ptan();
                    let corner = (o[0] - pts[k][0]).phypot(o[1] - pts[k][1]);
                    gap >= big + far && corner >= big + round
                });
                halves && others
            })
        };
        while !fits(rad) && 0.9 * rad >= 1.1 * rho {
            rad *= 0.9;
        }
        if keeps(rad) && fits(rad) {
            let turns: Vec<_> = (0..n).map(|i| turn(rad, i)).collect();
            let core = inset(&pts, rad);
            break (pts, rho, rad, turns, core);
        }
    };
    let n = pts.len();
    let deepest = turns
        .iter()
        .map(super::tight::Turn::reach)
        .fold(0.0, f64::max);
    let h = r.range(2.0, 10.0).max(3.0 * rad).max(rad + deepest + 0.5);
    let outer = Profile {
        loops: vec![rounded(&pts, &vec![rho; n])],
    };
    let inner = polygon(&core);
    let i = (r.next_u64() % n as u64) as usize;
    let (p, q) = (pts[i], pts[(i + 1) % n]);
    let feature = Feature {
        act: Act::Fillet,
        points: vec![[(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, h]],
        size: rad,
        pull: None,
        radii: Vec::new(),
        matrix: None,
    };
    let base = Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: outer.clone(),
        height: h,
    };
    let z = h - rad;
    let mut shape = Shape::bool(
        Op::Union,
        Primitive::Extrude {
            frame: Frame::at([0.0; 3]),
            profile: outer.clone(),
            height: z,
        },
        Primitive::Extrude {
            frame: Frame::at([0.0; 3]),
            profile: inner.clone(),
            height: h,
        },
    );
    for k in 0..n {
        let (a, b) = (core[k], core[(k + 1) % n]);
        shape = Shape::bool(Op::Union, shape, rod([a[0], a[1], z], [b[0], b[1], z], rad));
        shape = Shape::bool(Op::Union, shape, sphere([a[0], a[1], z], rad));
    }
    let (a, ai, li) = (outer.area(), inner.area(), inner.perimeter());
    let balls = a * z + ai * rad + PI * rad * rad / 4.0 * li + 2.0 * PI / 3.0 * rad.ppowi(3);
    let centres: Vec<Vec3> = core.iter().map(|c| [c[0], c[1], z]).collect();
    let mut zone: Option<Shape> = None;
    for (c, t) in centres.iter().zip(&turns) {
        let ball: Shape = sphere(*c, t.reach()).into();
        zone = Some(match zone {
            None => ball,
            Some(s) => Shape::bool(Op::Union, s, ball),
        });
    }
    let zone = zone.unwrap_or_else(|| unreachable!("a polygon has corners"));
    let taken: f64 = turns.iter().map(super::tight::Turn::taken).sum();
    let held: f64 = turns.iter().map(super::tight::Turn::held).sum();
    let outside_zone = |p: Vec3| {
        centres
            .iter()
            .zip(&turns)
            .all(|(c, t)| dist3(p, *c) > t.reach())
    };
    let mut contacts = Vec::new();
    for seg in &outer.loops[0] {
        let Seg::Line { a: p, b: q } = *seg else {
            continue;
        };
        // At the run's middle the ball touches the top `r` in from the edge and the side `r` down.
        let len = (q[0] - p[0]).phypot(q[1] - p[1]);
        let n = [(q[1] - p[1]) / len, (p[0] - q[0]) / len];
        let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        for c in [
            ([m[0] - rad * n[0], m[1] - rad * n[1], h], [0.0, 0.0, 1.0]),
            ([m[0], m[1], h - rad], [n[0], n[1], 0.0]),
        ] {
            if outside_zone(c.0) {
                contacts.push(c);
            }
        }
    }
    // Down onto each corner of the loop, where the fillet runs into a round tighter than its ball.
    // A corner whose two sides run straight past the scan, clear of the next corners' rounds and
    // of every other side's fillet, is its own mirror in the upright plane that halves it.
    let bends = corners(&pts);
    let reach = 4.0 * rad;
    let off = |p: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
        (q[0] - t * d[0]).phypot(q[1] - t * d[1])
    };
    let scans = (0..n)
        .map(|i| {
            let c = pts[i];
            let (before, after) = ((i + n - 1) % n, (i + 1) % n);
            let unit = |q: [f64; 2]| {
                let l = (q[0] - c[0]).phypot(q[1] - c[1]);
                ([(q[0] - c[0]) / l, (q[1] - c[1]) / l], l)
            };
            let ((u, lu), (v, lv)) = (unit(pts[before]), unit(pts[after]));
            let straight =
                |len: f64, next: usize| len >= reach + rho * (bends[next].0.abs() / 2.0).ptan();
            let clear = (0..n)
                .filter(|&k| k != i && (k + 1) % n != i)
                .all(|k| off(c, pts[k], pts[(k + 1) % n]) >= reach);
            let halves = (u[0] + v[0]).phypot(u[1] + v[1]);
            let same = if straight(lu, before) && straight(lv, after) && clear && halves > 1e-9 {
                vec![upright_mirror(
                    c,
                    [(u[0] + v[0]) / halves, (u[1] + v[1]) / halves],
                )]
            } else {
                Vec::new()
            };
            Scan {
                from: [c[0], c[1], h + 1.0],
                along: [0.0, 0.0, -1.0],
                across: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                half: 2.0 * rad,
                size: rho,
                curvature: false,
                same,
            }
        })
        .collect();
    let exact = Exact {
        sound: Some(Sound {
            // Outside the balls the result is the union; inside each, between it and the prism.
            outside: balls + taken - held,
            least: balls,
            most: balls + taken,
            betti: [1, 0, 0],
            contacts,
            limits: Some(Limits::Between {
                inner: Box::new(shape.clone()),
                outer: Box::new(Shape::bool(
                    Op::Union,
                    shape.clone(),
                    Shape::bool(Op::Intersection, base.clone(), zone.clone()),
                )),
            }),
            zone: Some(zone),
            scans,
            ..Default::default()
        }),
        ..Default::default()
    };
    ((base.clone(), feature, base.into(), exact), shape)
}

fn dist3(a: Vec3, b: Vec3) -> f64 {
    ((a[0] - b[0]).ppowi(2) + (a[1] - b[1]).ppowi(2) + (a[2] - b[2]).ppowi(2)).sqrt()
}

/// An L-prism with its concave upright edge and the two convex top edges meeting it filleted by
/// one radius `r`. At the top of the concave edge the named edges are of both convexities and the
/// concave upright is the odd one out, so by the corner rule its round is made first, to the top,
/// and the two top edges, now one tangent chain round that round's arc, roll over it: round the arc
/// the ball touches the top and the round's cylinder from outside, its centre on the circle of
/// radius 2r about the round's axis at `h − r`, and sweeps the inner side of that torus. Each top
/// edge's far end, and the upright's foot, has one named edge, where the fillet runs on and is cut
/// by the face it meets. The result is [`super::rolling::l_rim_over_round`] with ρ = r, exact
/// throughout.
pub(super) fn mixed_corner(r: &mut Rng) -> FeatureDraw {
    mixed_parts(r).0
}

/// A mixed corner's case and its L's `a`, `b`, `t`, `h` and the radius.
fn mixed_parts(r: &mut Rng) -> (FeatureDraw, [f64; 5]) {
    let (a, b) = (r.range(8.0, 14.0), r.range(8.0, 14.0));
    let t = r.range(3.0, 5.0);
    let rad = t * r.range(0.08, 0.25);
    let h = r.range(4.0, 10.0);
    let points = vec![
        [t + (a - t) * r.range(0.4, 0.7), t, h],
        [t, t + (b - t) * r.range(0.4, 0.7), h],
        [t, t, h * r.range(0.2, 0.5)],
    ];
    let feature = Feature {
        act: Act::Fillet,
        points,
        size: rad,
        pull: None,
        radii: Vec::new(),
        matrix: None,
    };
    let (base, want, volume, area) = super::rolling::l_rim_over_round(a, b, t, h, rad, rad);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        ..Default::default()
    };
    ((base, feature, want, exact), [a, b, t, h, rad])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_cylinders_share_what_a_fine_sample_finds() {
        // At a tenth of the radius the sliver is big enough to sample: 200k points in its box.
        let ra = 2.0;
        let rb = 3.0;
        let delta = 0.2;
        let c = ra + rb - delta;
        let lo = c - rb;
        let f = |theta: f64| {
            let z = lo + delta * (1.0 - theta.pcos()) / 2.0;
            let wa = (ra * ra - z * z).max(0.0).sqrt();
            let wb = (rb * rb - (z - c) * (z - c)).max(0.0).sqrt();
            4.0 * wa * wb * delta / 2.0 * theta.psin()
        };
        let v = gauss(0.0, PI, 64, |t, wt| wt * f(t));
        let (hx, hy) = (
            (rb * rb - (rb - delta).ppowi(2)).sqrt(),
            (2.0 * ra * delta).sqrt(),
        );
        let n = 200_000;
        let mut hit = 0;
        let mut rng = Rng::new(3);
        for _ in 0..n {
            let p = [rng.range(-hx, hx), rng.range(-hy, hy), rng.range(lo, ra)];
            if p[1] * p[1] + p[2] * p[2] <= ra * ra && p[0] * p[0] + (p[2] - c).ppowi(2) <= rb * rb
            {
                hit += 1;
            }
        }
        let sampled = hit as f64 / n as f64 * (2.0 * hx) * (2.0 * hy) * delta;
        assert!((v - sampled).abs() < 0.02 * v, "{v} against {sampled}");
    }

    #[test]
    fn a_tight_chain_s_least_is_its_union_of_balls() {
        let mut r = Rng::new(5);
        for _ in 0..8 {
            let ((_, _, _, exact), shape) = tight_parts(&mut r);
            let (lo, hi) = crate::oracle::bounds(&shape).unwrap();
            let n = 60_000;
            let held = crate::oracle::samples((lo, hi), n)
                .iter()
                .filter(|p| crate::oracle::contains(&shape, **p))
                .count();
            let boxed = (0..3).map(|k| hi[k] - lo[k]).product::<f64>();
            let sampled = held as f64 / n as f64 * boxed;
            let want = exact.sound.unwrap().least;
            assert!(
                (sampled - want).abs() < 0.01 * want,
                "{sampled} against {want}"
            );
        }
    }

    /// The mixed corner's figures, worked again by slices across the height: at `s` above
    /// `h − r` the rim's ball has eaten `w = r − √(r² − s²)` in from the chain, so the section is
    /// the rounded L less a strip `w` wide along the runs and the quarter annulus from ρ to ρ + w.
    /// Its boundary is upright wall, `P − Ls − (π/2)ρ − 2w` long (each end face loses `w`), and
    /// the fillet's trace, `Ls + (π/2)(ρ + w)` long, whose surface leans so that a unit of height
    /// there spans `r/√(r² − s²)` of it. Both integrals run in `s = r sin φ`, where they are
    /// smooth. Agreement is to rounding.
    #[test]
    fn a_mixed_corner_s_figures_are_its_slices_summed() {
        let mut rng = Rng::new(11);
        for _ in 0..40 {
            let ((_, _, _, exact), [a, b, t, h, r]) = mixed_parts(&mut rng);
            let rho = r;
            let runs = (a - t - rho) + (b - t - rho);
            let outline = a * t + t * (b - t) + (1.0 - FRAC_PI_4) * rho * rho;
            let rim = 2.0 * (a + b) - 2.0 * rho + FRAC_PI_2 * rho;
            let eaten = |phi: f64| r - r * phi.pcos();
            let section =
                |w: f64| outline - w * runs - FRAC_PI_4 * ((rho + w).ppowi(2) - rho * rho);
            // ds = r cos φ dφ; the fillet's slant r/√(r² − s²) = 1/cos φ cancels it to r dφ.
            let volume = (h - r) * outline
                + crate::swept::integrate(|p| section(eaten(p)) * r * p.pcos(), 0.0, FRAC_PI_2);
            let walls = (h - r) * rim
                + crate::swept::integrate(
                    |p| (rim - runs - FRAC_PI_2 * rho - 2.0 * eaten(p)) * r * p.pcos(),
                    0.0,
                    FRAC_PI_2,
                );
            let fillet = crate::swept::integrate(
                |p| (runs + FRAC_PI_2 * (rho + eaten(p))) * r,
                0.0,
                FRAC_PI_2,
            );
            let area = outline + section(r) + walls + fillet;
            let (v, s) = (exact.result_volume.unwrap(), exact.result_area.unwrap());
            assert!((v - volume).abs() < 1e-11 * v, "{v} against {volume}");
            assert!((s - area).abs() < 1e-11 * s, "{s} against {area}");
        }
    }

    /// The mixed corner's result as drawn, point for point, against the region worked out
    /// directly: the rounded L, less, in the top layer, what lies between the chain and the ball
    /// rolling along it, by distance from the path of the ball's centre. The share of the sample
    /// held gives the volume to within the sample's spread.
    #[test]
    fn a_mixed_corner_s_shape_is_the_rolled_region() {
        let mut rng = Rng::new(13);
        for _ in 0..4 {
            let ((_, _, want, exact), [a, b, t, h, r]) = mixed_parts(&mut rng);
            let rho = r;
            let c = [t + rho, t + rho];
            let holds = |p: Vec3| {
                let (x, y, z) = (p[0], p[1], p[2]);
                if !(0.0..=h).contains(&z) || x < 0.0 || y < 0.0 || x > a || y > b {
                    return false;
                }
                let in_l = y <= t || x <= t;
                let fill = x <= c[0] && y <= c[1] && (x - c[0]).phypot(y - c[1]) >= rho;
                if !(in_l || fill) {
                    return false;
                }
                let dz = z - (h - r);
                if dz <= 0.0 {
                    return true;
                }
                // Distance in from the chain, and the ball's centre at `r` in from it.
                let inward = if x >= c[0] && y <= t {
                    t - y
                } else if y >= c[1] && x <= t {
                    t - x
                } else if x < c[0] && y < c[1] {
                    (x - c[0]).phypot(y - c[1]) - rho
                } else {
                    return true;
                };
                !(inward < r && (r - inward).phypot(dz) > r)
            };
            let lo = [0.0, 0.0, 0.0];
            let hi = [a, b, h];
            let n = 40_000;
            let pts = crate::oracle::samples((lo, hi), n);
            let mut held = 0;
            for p in &pts {
                let (got, ours) = (crate::oracle::contains(&want, *p), holds(*p));
                assert_eq!(got, ours, "at {p:?}");
                held += usize::from(ours);
            }
            let sampled = held as f64 / n as f64 * a * b * h;
            let v = exact.result_volume.unwrap();
            assert!((sampled - v).abs() < 0.02 * v, "{sampled} against {v}");
            // The whole L dilutes the corner, so sample its box as densely again: the torus
            // piece, where the runs meet it, and the round below.
            let (lo, hi) = ([t - 2.0 * r; 3], [t + 3.0 * r; 3]);
            let (lo, hi) = ([lo[0], lo[1], h - 2.0 * r], [hi[0], hi[1], h + 0.5 * r]);
            let (mut rolled, mut kept) = (0, 0);
            for p in crate::oracle::samples((lo, hi), n) {
                let (got, ours) = (crate::oracle::contains(&want, p), holds(p));
                assert_eq!(got, ours, "at {p:?}");
                kept += usize::from(ours);
                let on_arc = p[0] < c[0] && p[1] < c[1] && p[2] > h - r;
                let d = (p[0] - c[0]).phypot(p[1] - c[1]);
                let in_ring = d > rho && d < rho + r;
                rolled += usize::from(on_arc && in_ring && !ours && p[2] <= h);
            }
            assert!(kept > n / 4 && rolled > 0, "{kept} {rolled}");
        }
    }

    /// Each drawn chain's open balls, sampled: the prism's share of them is what
    /// [`super::super::tight::Turn::held`] gives at each corner's own angle, and the union of
    /// balls' share what it leaves after [`super::super::tight::Turn::taken`]. The sample is of
    /// the drawn solids themselves, so it also shows the draw keeps each ball to its corner's
    /// wedge: no other corner, side or ball reaches in.
    #[test]
    fn a_tight_chain_s_open_balls_hold_what_their_turns_say() {
        let mut r = Rng::new(7);
        for _ in 0..6 {
            let ((base, _, _, exact), shape) = tight_parts(&mut r);
            let sound = exact.sound.unwrap();
            let zone = sound.zone.clone().unwrap();
            let base: Shape = base.into();
            let (mut prism, mut union, mut room) = (0.0, 0.0, 0.0);
            for part in parts(&zone) {
                let (lo, hi) = crate::oracle::bounds(&part).unwrap();
                let n = 30_000;
                let (mut a, mut b) = (0, 0);
                let mut inball = 0;
                for p in crate::oracle::samples((lo, hi), n) {
                    if crate::oracle::contains(&part, p) {
                        inball += 1;
                        a += usize::from(crate::oracle::contains(&base, p));
                        b += usize::from(crate::oracle::contains(&shape, p));
                    }
                }
                // Shares of the ball's own sample, so the sample's bias in the ball cancels.
                let Shape::Prim(Primitive::Sphere { radius, .. }) = &part else {
                    panic!("a ball");
                };
                let ball = 4.0 / 3.0 * PI * radius.ppowi(3);
                prism += a as f64 / inball as f64 * ball;
                union += b as f64 / inball as f64 * ball;
                room += ball;
            }
            let held = sound.most - sound.outside;
            let pivot = sound.least - sound.outside;
            assert!(
                (prism - held).abs() < 0.002 * room,
                "{prism} against {held}"
            );
            assert!(
                (union - pivot).abs() < 0.002 * room,
                "{union} against {pivot}"
            );
            assert!(pivot < held);
        }
    }

    fn parts(s: &Shape) -> Vec<Shape> {
        match s {
            Shape::Bool(Op::Union, a, b) => {
                let mut v = parts(a);
                v.extend(parts(b));
                v
            }
            _ => vec![s.clone()],
        }
    }

    /// The draw keeps every chain's open balls apart and finishes quickly.
    #[test]
    fn tight_chains_draw_balls_apart() {
        let mut r = Rng::new(3);
        let mut kinds = std::collections::BTreeSet::new();
        for _ in 0..200 {
            let ((_, _, _, exact), _) = tight_parts(&mut r);
            let zone = exact.sound.unwrap().zone.unwrap();
            let balls: Vec<(Vec3, f64)> = parts(&zone)
                .iter()
                .map(|p| match p {
                    Shape::Prim(Primitive::Sphere { frame, radius }) => (frame.origin, *radius),
                    _ => panic!("a ball"),
                })
                .collect();
            kinds.insert(balls.len());
            for (i, a) in balls.iter().enumerate() {
                for b in &balls[i + 1..] {
                    assert!(dist3(a.0, b.0) >= a.1 + b.1);
                }
                assert!(a.0[2] - a.1 > 0.0);
            }
        }
        assert!(kinds.len() >= 3, "{kinds:?}");
    }

    #[test]
    fn dense_holes_keep_the_plate_less_their_union() {
        let mut r = Rng::new(9);
        for _ in 0..9 {
            let (_, _, exact) = dense_holes(&mut r);
            let m = exact.many.unwrap();
            let target: Shape = m.target.clone().unwrap().into();
            let mut s = target.clone();
            for tool in &m.tools {
                s = Shape::bool(Op::Difference, s, tool.clone());
            }
            let (lo, hi) = crate::oracle::bounds(&target).unwrap();
            let n = 60_000;
            let held = crate::oracle::samples((lo, hi), n)
                .iter()
                .filter(|p| crate::oracle::contains(&s, **p))
                .count();
            let boxed = (0..3).map(|k| hi[k] - lo[k]).product::<f64>();
            let sampled = held as f64 / n as f64 * boxed;
            assert!(
                (sampled - m.volume).abs() < 0.01 * m.volume,
                "{sampled} against {}",
                m.volume
            );
        }
    }
}
