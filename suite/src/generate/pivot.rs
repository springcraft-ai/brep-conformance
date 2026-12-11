//! A ball stopping at a corner round of its own radius, made in several calls: corner rounds made
//! by a fillet call and then a loop over them at their radius, on a straight prism, on a drafted
//! box (its top rim, its floor rim, or both) and on square walls standing on a tilted floor. At
//! `r = ρ` the ball's centre stands still on each corner round's axis, and the result is the union
//! of the balls of radius ρ in the solid; on an acute rim the ball's contact with the floor lies
//! past the floor corner's radius of curvature, where the contract says the ball still fits. As on
//! the profile-rounded family, the input is at the limit, where either answer passes.

use super::rolling::{Polytope, balls_about_a_disc, blend, dot3, extruded, one_loop, sub3, unit_3};
use super::*;
use crate::portable::Portable;
use std::f64::consts::FRAC_1_SQRT_2;

/// The half-spaces `n·x ≤ c` together, as one shape.
fn solid_of(planes: &[(Vec3, f64)]) -> Shape {
    let mut shape: Option<Shape> = None;
    for &(n, c) in planes {
        let y = unit_3(cross3(
            n,
            if n[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            },
        ));
        let h = halfspace([n[0] * c, n[1] * c, n[2] * c], [-n[0], -n[1], -n[2]], y);
        shape = Some(match shape {
            None => h.into(),
            Some(s) => Shape::bool(Op::Intersection, s, h),
        });
    }
    shape.unwrap_or_else(|| unreachable!("a polyhedron has faces"))
}

/// The convex polyhedron `n·x ≤ c` swelled by a ball of radius `rad`: itself, a prism `rad` high
/// on each face, a rod along each edge and a ball at each corner. By Steiner's formula, `V = V′ +
/// S′r + M′r² + 4πr³/3` and `S = S′ + 2M′r + 4πr²`, `M′` the sum over its edges of their length
/// times half the angle between their faces' normals (J. Steiner, 1840; see R. Schneider, *Convex
/// Bodies: The Brunn–Minkowski Theory*, 2nd ed., 2014, §4.2).
fn swelled(planes: &[(Vec3, f64)], rad: f64) -> (Shape, f64, f64) {
    let core = Polytope::of(planes);
    let mut want = solid_of(planes);
    for (f, ring) in &core.faces {
        let n = planes[*f].0;
        let o = core.corners[ring[0]];
        let x = unit_3(sub3(core.corners[ring[1]], o));
        let y = cross3(n, x);
        let pts: Vec<[f64; 2]> = ring
            .iter()
            .map(|&v| {
                let d = sub3(core.corners[v], o);
                [dot3(d, x), dot3(d, y)]
            })
            .collect();
        let prism = Primitive::Extrude {
            frame: Frame {
                origin: o,
                x,
                y,
                z: n,
            },
            profile: polygon(&pts),
            height: rad,
        };
        want = Shape::bool(Op::Union, want, prism);
    }
    let mut bend = 0.0;
    for (a, b, fa, fb) in core.edges() {
        let (p, q) = (core.corners[a], core.corners[b]);
        want = Shape::bool(Op::Union, want, rod(p, q, rad));
        let turn = dot3(planes[fa].0, planes[fb].0).clamp(-1.0, 1.0).pacos();
        bend += dot3(sub3(q, p), sub3(q, p)).sqrt() * turn / 2.0;
    }
    for &c in &core.corners {
        want = Shape::bool(Op::Union, want, sphere(c, rad));
    }
    let (v0, s0) = core.measure(planes);
    let volume = v0 + s0 * rad + bend * rad * rad + 4.0 * PI / 3.0 * rad.ppowi(3);
    let area = s0 + 2.0 * bend * rad + 4.0 * PI * rad * rad;
    (want, volume, area)
}

/// A box on the floor `[0, w] × [0, d]`, `h` tall, its four walls drafted by `al` (narrowing upward
/// where `al` is positive), as half-spaces: floor, top, then the walls at x = 0, x = w, y = 0,
/// y = d.
fn drafted_planes(w: f64, d: f64, h: f64, al: f64) -> Vec<(Vec3, f64)> {
    let (s, c) = (al.psin(), al.pcos());
    vec![
        ([0.0, 0.0, -1.0], 0.0),
        ([0.0, 0.0, 1.0], h),
        ([-c, 0.0, s], 0.0),
        ([c, 0.0, s], w * c),
        ([0.0, -c, s], 0.0),
        ([0.0, c, s], d * c),
    ]
}

/// The drafted box's uprights rounded ρ and then its top rim at ρ: the union of the balls of radius
/// ρ in the box run on below its floor, cut by the floor, which is the core `K` (the walls moved
/// in ρ, the top down ρ, run on below the floor) swelled by ρ and cut. By `K`'s pieces: its frustum
/// from the floor to `Z′ = h − ρ`; over its top, `ρ` times the top; over each wall, the slab ρ
/// thick, its part above the floor `∫₀^ρ (w′k + tan α·k²)/cos α ds`, `k = Z′ + s sin α`, `w′` the
/// top's side; `(ρ²/2)(π/2 − α)` per unit of top edge; along each upright, whose axis leans `t`
/// with `tan t = √2 tan α` and whose faces' normals part by `ψ`, `cos ψ = sin²α`, the wedge of
/// the cylinder above the floor, `[ψZ′ρ²/2 + (ρ³/3)·2 sin α (1 − cos ψ)/sin ψ]/cos t`; `ρ³Ω/3` at
/// each top corner, `Ω` the solid angle of its normals. The area likewise, and the floor is the
/// box's floor less, at each corner, what lies outside the ellipse the upright's cylinder cuts
/// from it, of semi-axes `ρ/cos t` and ρ. Negative `al` widens the box upward.
pub(super) fn drafted_top_rim(w: f64, d: f64, h: f64, al: f64, rho: f64) -> (f64, f64) {
    let (ta, ca, sa) = (al.ptan(), al.pcos(), al.psin());
    let zp = h - rho;
    let sh = rho / ca;
    let (a0, b0) = (w - 2.0 * sh, d - 2.0 * sh);
    let (wt, dt) = (a0 - 2.0 * zp * ta, b0 - 2.0 * zp * ta);
    let mut v = a0 * b0 * zp - (a0 + b0) * ta * zp * zp + 4.0 * ta * ta * zp.ppowi(3) / 3.0;
    v += rho * wt * dt;
    let mut a = wt * dt;
    for side in [wt, wt, dt, dt] {
        let f = |k: f64| (side * k * k / 2.0 + ta * k.ppowi(3) / 3.0) / (ca * sa);
        let k = zp + rho * sa;
        v += f(k) - f(zp);
        a += (side * k + ta * k * k) / ca;
    }
    let rim = 2.0 * (wt + dt);
    v += rho * rho / 2.0 * (FRAC_PI_2 - al) * rim;
    a += (FRAC_PI_2 - al) * rho * rim;
    let ct = 1.0 / (1.0 + 2.0 * ta * ta).sqrt();
    let psi = (sa * sa).pacos();
    let uz = sa * 2.0 * (1.0 - psi.pcos()) / psi.psin();
    v += 4.0 * (psi * zp * rho * rho / 2.0 + rho.ppowi(3) / 3.0 * uz) / ct;
    a += 4.0 * rho * (psi * zp + rho * uz) / ct;
    // The solid angle of the cone on the normals z, n1, n2 (A. Van Oosterom and J. Strackee, "The
    // solid angle of a plane triangle", IEEE Trans. Biomed. Eng. 30, 1983).
    let (z, n1, n2) = ([0.0, 0.0, 1.0], [-ca, 0.0, sa], [0.0, -ca, sa]);
    let num = dot3(z, cross3(n1, n2)).abs();
    let den = 1.0 + dot3(z, n1) + dot3(n1, n2) + dot3(n2, z);
    let omega = 2.0 * num.patan2(den);
    v += 4.0 * rho.ppowi(3) / 3.0 * omega;
    a += 4.0 * rho * rho * omega;
    // The floor's corner: the kite from the box's corner to the ellipse's two tangent points on the
    // walls' traces and its centre, less the elliptic sector between them.
    let (ea, eb) = (rho / ct, rho);
    let half = (eb / ea).patan();
    let (t1, t2) = (PI - half, PI + half);
    let at = |tau: f64| {
        let (u, s) = (
            ea * tau.pcos() * FRAC_1_SQRT_2,
            eb * tau.psin() * FRAC_1_SQRT_2,
        );
        [sh + u - s, sh + u + s]
    };
    let (p1, p2) = (at(t1), at(t2));
    let kite = 0.5 * (p1[0] * sh - p1[1] * sh).abs() + 0.5 * (sh * p2[1] - sh * p2[0]).abs();
    let corner = kite - ea * eb * (t2 - t1) / 2.0;
    a += w * d - 4.0 * corner;
    (v, a)
}

/// A drafted box's four upright edges at mid-height, its floor rim at the front and its top rim at
/// the front.
fn drafted_points(w: f64, d: f64, h: f64, al: f64) -> (Vec<Vec3>, Vec3, Vec3) {
    let s = h * al.ptan() / 2.0;
    (
        vec![
            [s, s, h / 2.0],
            [w - s, s, h / 2.0],
            [w - s, d - s, h / 2.0],
            [s, d - s, h / 2.0],
        ],
        [w / 2.0, 0.0, 0.0],
        [w / 2.0, 2.0 * s, h],
    )
}

fn moved(m: &Rigid, (base, want, steps): (Shape, Shape, Vec<Step>)) -> (Shape, Shape, Vec<Step>) {
    let steps = steps
        .into_iter()
        .map(|s| match s {
            Step::Act(f) => Step::Act(f.moved(m)),
            other => other,
        })
        .collect();
    (base.moved(m), want.moved(m), steps)
}

/// A box drafted 2° to 5° on all four walls, its uprights rounded ρ in one call and then, at
/// `r = ρ`, its top rim, its floor rim, or the floor rim and then the top rim. The top rim alone
/// is [`drafted_top_rim`]; the floor rim alone is the same on the box turned over, its walls
/// drafted the other way; both rims are the core (the walls, floor and top each moved in ρ)
/// swelled by ρ, by Steiner's formula. The three are taken in turn.
pub(super) fn drafted_box_rims_at_the_corner_radius(r: &mut Rng) -> Drawn {
    let (w, d, h) = (r.range(9.0, 14.0), r.range(7.0, 11.0), r.range(5.0, 8.0));
    let al = r.range(2.0, 5.0).to_radians();
    let rho = r.range(1.0, 2.0);
    let kind = r.turn(3) as u64;
    drafted_box(w, d, h, al, rho, kind)
}

/// The drafted box `w × d × h` at ρ: `kind` 0 the top rim, 1 the floor rim, 2 both.
fn drafted_box(w: f64, d: f64, h: f64, al: f64, rho: f64, kind: u64) -> Drawn {
    let ta = al.ptan();
    let top_rim = |w: f64, d: f64, al: f64| {
        let planes = drafted_planes(w, d, h, al);
        let mut core: Vec<(Vec3, f64)> = planes.iter().map(|&(n, c)| (n, c - rho)).collect();
        // Run on below the floor, far enough that no ball centred lower reaches it.
        core[0].1 = rho;
        let (shape, _, _) = swelled(&core, rho);
        let want = Shape::bool(
            Op::Intersection,
            shape,
            halfspace([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        );
        let (uprights, _, top) = drafted_points(w, d, h, al);
        let steps = vec![
            Step::Act(blend(Act::Fillet, uprights, rho, vec![])),
            Step::Act(blend(Act::Fillet, vec![top], rho, vec![])),
        ];
        (solid_of(&planes), want, steps)
    };
    let ((base, want, steps), (volume, area)) = match kind {
        0 => (top_rim(w, d, al), drafted_top_rim(w, d, h, al, rho)),
        1 => {
            // The box widening upward from the narrow end, turned over about a line along x: the
            // top rim becomes the floor rim of the box on [0, w] × [0, d].
            let (wt, dt) = (w - 2.0 * h * ta, d - 2.0 * h * ta);
            let over = Rigid {
                r: [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]],
                t: [h * ta, d - h * ta, h],
            };
            (
                moved(&over, top_rim(wt, dt, -al)),
                drafted_top_rim(wt, dt, h, -al, rho),
            )
        }
        _ => {
            let planes = drafted_planes(w, d, h, al);
            let core: Vec<(Vec3, f64)> = planes.iter().map(|&(n, c)| (n, c - rho)).collect();
            let (want, v, a) = swelled(&core, rho);
            let (uprights, floor, top) = drafted_points(w, d, h, al);
            let steps = vec![
                Step::Act(blend(Act::Fillet, uprights, rho, vec![])),
                Step::Act(blend(Act::Fillet, vec![floor], rho, vec![])),
                Step::Act(blend(Act::Fillet, vec![top], rho, vec![])),
            ];
            ((solid_of(&planes), want, steps), (v, a))
        }
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(steps),
        variant: Some("fillets/corner-radius-equals-round"),
        at_limit: Some(AtLimit::Formed),
        ..Default::default()
    };
    (base, want, exact)
}

/// Square walls on `[0, w] × [0, d]` standing on a floor `z = x tan β`, β from 3° to 10°, the top
/// at `h`: its uprights rounded ρ in one call, then its floor rim at `r = ρ`, acute at x = w. The
/// result is the union of the balls of radius ρ in the solid run on above its top, cut by the top:
/// the core (the walls and floor moved in ρ, up to the top) swelled by ρ, by Steiner's formula,
/// less the cap above the top, `A′ρ + (π/4)ρ²L′ + (2π/3)ρ³` with `A′` and `L′` the core's top,
/// whose area `A′ + (π/2)ρL′ + 2πρ²` gives way to the cut top `wd − (4 − π)ρ²`.
pub(super) fn tilted_floor_rim_at_the_corner_radius(r: &mut Rng) -> Drawn {
    let (w, d) = (r.range(9.0, 13.0), r.range(7.0, 10.0));
    let be = r.range(3.0, 10.0).to_radians();
    let rho = r.range(1.0, 1.8);
    let h = w * be.ptan() + 2.0 * rho + r.range(2.0, 5.0);
    tilted_walls(w, d, h, be, rho)
}

fn tilted_walls(w: f64, d: f64, h: f64, be: f64, rho: f64) -> Drawn {
    let (planes, volume, area, want) = tilted_floor(w, d, h, be, rho);
    let tb = be.ptan();
    let uprights = vec![
        [0.0, 0.0, h / 2.0],
        [w, 0.0, (w * tb + h) / 2.0],
        [w, d, (w * tb + h) / 2.0],
        [0.0, d, h / 2.0],
    ];
    let steps = vec![
        Step::Act(blend(Act::Fillet, uprights, rho, vec![])),
        Step::Act(blend(
            Act::Fillet,
            vec![[w / 2.0, 0.0, w / 2.0 * tb]],
            rho,
            vec![],
        )),
    ];
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(steps),
        variant: Some("fillets/corner-radius-equals-round"),
        at_limit: Some(AtLimit::Formed),
        ..Default::default()
    };
    (solid_of(&planes), want, exact)
}

/// The walls on a tilted floor: their half-spaces, the result's volume and area, and its shape.
fn tilted_floor(w: f64, d: f64, h: f64, be: f64, rho: f64) -> (Vec<(Vec3, f64)>, f64, f64, Shape) {
    let planes = vec![
        ([be.psin(), 0.0, -be.pcos()], 0.0),
        ([0.0, 0.0, 1.0], h),
        ([-1.0, 0.0, 0.0], 0.0),
        ([1.0, 0.0, 0.0], w),
        ([0.0, -1.0, 0.0], 0.0),
        ([0.0, 1.0, 0.0], d),
    ];
    let core: Vec<(Vec3, f64)> = planes
        .iter()
        .enumerate()
        .map(|(k, &(n, c))| (n, if k == 1 { c } else { c - rho }))
        .collect();
    let (shape, v, a) = swelled(&core, rho);
    let want = Shape::bool(
        Op::Intersection,
        shape,
        halfspace([0.0, 0.0, h], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
    );
    let (wc, dc) = (w - 2.0 * rho, d - 2.0 * rho);
    let (top, round) = (wc * dc, 2.0 * (wc + dc));
    let volume = v - (top * rho + FRAC_PI_4 * rho * rho * round + TAU / 3.0 * rho.ppowi(3));
    let area =
        a - (top + FRAC_PI_2 * rho * round + TAU * rho * rho) + w * d - (4.0 - PI) * rho * rho;
    (planes, volume, area, want)
}

/// A prism on a convex polygon with sharp corners, its upright edges rounded ρ in a first call,
/// then its top loop, now one tangent chain, at `r = ρ`, a part in a million under, or a part in
/// a million over. ρ is at most 1, so that a millionth of it lies within `10·ε`. The result is
/// the profile-rounded family's: the prism to `h − r` and the inset prism, of corner radius
/// `ρ − r`, swelled by `r` above it, `V = A(h − r) + A′r + πr²L′/4 + 2πr³/3`, `S = A + L(h − r) +
/// A′ + πrL′/2 + 2πr²`. Over ρ, the chain turns a hair more tightly than the ball can follow, and
/// the case is judged against the shape at ρ, which is within the band.
pub(super) fn corners_rounded_by_a_call_then_the_top_loop(r: &mut Rng) -> Drawn {
    let pts = convex_polygon(r);
    let n = pts.len();
    let rho = (round_limit(&pts) * r.range(0.4, 1.0)).min(1.0);
    let kind = r.turn(3) as u64;
    let size = rho
        * match kind {
            0 => 1.0,
            1 => 1.0 - 1e-6,
            _ => 1.0 + 1e-6,
        };
    let rad = size.min(rho);
    let eps = rho - rad;
    let h = r.range(2.0 * rho + 1.0, 2.0 * rho + 8.0);
    let outer = one_loop(rounded(&pts, &vec![rho; n]));
    let core = inset(&pts, rad);
    let inner_loop = rounded(&core, &vec![eps; n]);
    let inner = one_loop(inner_loop.clone());
    let z = h - rad;
    let mut shape = Shape::bool(
        Op::Union,
        extruded(outer.loops[0].clone(), z),
        extruded(inner_loop.clone(), h),
    );
    for c in inset(&pts, rho) {
        shape = Shape::bool(
            Op::Union,
            shape,
            balls_about_a_disc([c[0], c[1], z], eps, rad),
        );
    }
    for seg in &inner_loop {
        if let Seg::Line { a, b } = *seg
            && (b[0] - a[0]).phypot(b[1] - a[1]) > 1e-9
        {
            shape = Shape::bool(Op::Union, shape, rod([a[0], a[1], z], [b[0], b[1], z], rad));
        }
    }
    let i = (r.next_u64() % n as u64) as usize;
    let (p, q) = (pts[i], pts[(i + 1) % n]);
    let uprights = pts.iter().map(|c| [c[0], c[1], h / 2.0]).collect();
    let steps = vec![
        Step::Act(blend(Act::Fillet, uprights, rho, vec![])),
        Step::Act(blend(
            Act::Fillet,
            vec![[(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, h]],
            size,
            vec![],
        )),
    ];
    let (a, l) = (outer.area(), outer.perimeter());
    let (ai, li) = (inner.area(), inner.perimeter());
    let exact = Exact {
        result_volume: Some(
            a * z + ai * rad + PI * rad * rad / 4.0 * li + TAU / 3.0 * rad.ppowi(3),
        ),
        result_area: Some(a + l * z + ai + FRAC_PI_2 * rad * li + TAU * rad * rad),
        chain: Some(steps),
        variant: Some("fillets/corner-radius-equals-round"),
        at_limit: Some(AtLimit::Formed),
        ..Default::default()
    };
    let base = extruded(rounded(&pts, &vec![0.0; n]), h);
    (base.into(), shape, exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle;

    /// The spec's worked figures, which a Python check of their own reproduces by slicing the core
    /// swelled by the ball, each slice from its support function.
    #[test]
    fn the_worked_figures() {
        let close = |got: (f64, f64), want: (f64, f64)| {
            assert!(
                (got.0 - want.0).abs() < 1e-6 * want.0 && (got.1 - want.1).abs() < 1e-6 * want.1,
                "{got:?} {want:?}"
            );
        };
        let al = 3f64.to_radians();
        close(
            drafted_top_rim(12.0, 9.0, 6.0, al, 1.5),
            (582.7443142, 406.9703528),
        );
        let t = 12.0 * al.ptan();
        close(
            drafted_top_rim(12.0 - t, 9.0 - t, 6.0, -al, 1.5),
            (577.3236344, 398.7967102),
        );
        let core: Vec<_> = drafted_planes(12.0, 9.0, 6.0, al)
            .iter()
            .map(|&(n, c)| (n, c - 1.5))
            .collect();
        let (_, v, a) = swelled(&core, 1.5);
        close((v, a), (562.4435459, 377.0334453));
        for (deg, want) in [
            (3.0, (797.1123070, 488.8068050)),
            (10.0, (717.5980704, 460.0177464)),
        ] {
            let (_, v, a, _) = tilted_floor(12.0, 9.0, 8.0, f64::to_radians(deg), 1.5);
            close((v, a), want);
        }
    }

    /// The expected shapes hold their stated volumes: a jittered grid over each base's bounds
    /// agrees within its error, far under what the floor rim or the top rim changes.
    #[test]
    fn the_shapes_hold_their_volumes() {
        let mut rng = Rng::new(41);
        let al = 3f64.to_radians();
        let mut draws = Vec::new();
        for kind in 0..3 {
            draws.push((drafted_box(12.0, 9.0, 6.0, al, 1.5, kind), [12.0, 9.0, 6.0]));
        }
        for deg in [3f64, 10.0] {
            let w = tilted_walls(12.0, 9.0, 8.0, deg.to_radians(), 1.5);
            draws.push((w, [12.0, 9.0, 8.0]));
        }
        let prism = corners_rounded_by_a_call_then_the_top_loop(&mut rng);
        let (_, hi) = oracle::bounds(&prism.0).unwrap();
        draws.push((prism, hi));
        for (k, ((base, want, e), hi)) in draws.iter().enumerate() {
            let lo = if k == 5 {
                oracle::bounds(base).unwrap().0
            } else {
                [0.0; 3]
            };
            let cell = 0.06;
            let n = [0, 1, 2].map(|a| ((hi[a] - lo[a]) / cell).ceil() as usize);
            let step = [0, 1, 2].map(|a| (hi[a] - lo[a]) / n[a] as f64);
            let vol = step[0] * step[1] * step[2];
            let mut got = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for l in 0..n[2] {
                        let q = [i, j, l];
                        let q = [0, 1, 2]
                            .map(|a| lo[a] + (q[a] as f64 + rng.range(0.0, 1.0)) * step[a]);
                        if oracle::contains(want, q) {
                            got += vol;
                        }
                    }
                }
            }
            let v = e.result_volume.unwrap();
            assert!((got - v).abs() < 0.05, "{k}: {got} {v}");
        }
    }
}
