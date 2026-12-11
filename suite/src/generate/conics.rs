//! Solids turned from conic meridians or from meridians that touch the axis: spheroids, lemons
//! and apples, a paraboloid cut a hair below its pole, parabola and hyperbola profiles, and
//! profiles that touch the axis or dip past it.

use super::cuts::{beyond, ends, frame_box};
use super::*;

fn pick(r: &mut Rng, n: usize) -> usize {
    (r.next_u64() % n as u64) as usize
}

fn any_origin(r: &mut Rng) -> Vec3 {
    [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)]
}

fn line(a: [f64; 2], b: [f64; 2]) -> Seg {
    Seg::Line { a, b }
}

fn conic(a: [f64; 2], apex: [f64; 2], b: [f64; 2], w: f64) -> Seg {
    Seg::Conic { a, apex, b, w }
}

fn turned(frame: Frame, lp: Vec<Seg>, angle: f64) -> Primitive {
    Primitive::Revolve {
        frame,
        profile: Profile { loops: vec![lp] },
        angle,
    }
}

/// The weight of a quarter ellipse's middle control point: cos π/4.
const QUARTER: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The spheroid of equatorial radius `a` and polar half-axis `c` about the frame's z: two quarter
/// ellipses, each a rational quadratic with its middle weight cos π/4, and the axis.
pub(super) fn spheroid(frame: Frame, a: f64, c: f64) -> Primitive {
    turned(
        frame,
        vec![
            conic([0.0, -c], [a, -c], [a, 0.0], QUARTER),
            conic([a, 0.0], [a, c], [0.0, c], QUARTER),
            line([0.0, c], [0.0, -c]),
        ],
        TAU,
    )
}

/// The skin of a spheroid between heights `z0` and `z1`, the zone `2π(a/c)∫√(c² − κz²) dz` with
/// `κ = 1 − a²/c²`: an arcsine where the spheroid is prolate, an inverse hyperbolic sine where it
/// is oblate, and a cylinder's where it is round.
pub(super) fn spheroid_zone(a: f64, c: f64, z0: f64, z1: f64) -> f64 {
    let kappa = 1.0 - a * a / (c * c);
    let prime = |z: f64| {
        let root = (c * c - kappa * z * z).max(0.0).sqrt();
        let far = if kappa > 0.0 {
            (c * c / kappa.sqrt()) * (kappa.sqrt() * z / c).clamp(-1.0, 1.0).asin()
        } else if kappa < 0.0 {
            let mu = -kappa;
            (c * c / mu.sqrt()) * (mu.sqrt() * z / c).asinh()
        } else {
            c * z
        };
        0.5 * (z * root + far)
    };
    TAU * a / c * (prime(z1) - prime(z0))
}

/// A spheroid, oblate (6 × 3), prolate (3 × 6) or round, turned from two quarter ellipses: cut by
/// a plane square to its axis near its pole, across it or near its equator; inside a box; touching
/// a copy pole to pole, or round the equator; or against itself turned about its axis by 1 rad, so
/// that the seams cross. Above the plane at z0 it keeps `πa²((c − z0) − (c³ − z0³)/(3c²))`, its skin
/// the zone and the disc of the cut. The five cases and the three spheroids are taken in turn.
pub(super) fn spheroids(r: &mut Rng) -> Drawn {
    let [case, shape] = r.turns([5, 3]);
    let (a, c) = [(6.0, 3.0), (3.0, 6.0), (4.0, 4.0)][shape];
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let solid = spheroid(f, a, c);
    let volume = 4.0 * PI * a * a * c / 3.0;
    let skin = spheroid_zone(a, c, -c, c);
    let reach = a.max(c) + 2.0;
    let variant = Some("booleans/spheroids");
    match case {
        0 => {
            let z0 = c * [0.9, 0.5, -0.3, 1.0 - 1e-6][pick(r, 4)];
            let cap = PI * a * a * ((c - z0) - (c.ppowi(3) - z0.ppowi(3)) / (3.0 * c * c));
            let disc = PI * a * a * (1.0 - z0 * z0 / (c * c));
            // A cap a hair tall but past the band is far under the operands' bound: the point
            // midway up it, and its pole, are asked.
            let hair = c - z0;
            let marked = if hair < 1e-3 * c && super::kept_across(hair) {
                vec![
                    Marked::clear(
                        Op::Intersection,
                        false,
                        at_frame(&f, [0.0, 0.0, c - hair / 2.0]),
                    ),
                    Marked {
                        op: Op::Intersection,
                        swap: false,
                        at: at_frame(&f, [0.0, 0.0, c]),
                        across: Some(framed(&f, [0.0, 0.0, 1.0]).1),
                    },
                ]
            } else {
                Vec::new()
            };
            let exact = Exact {
                intersection_volume: Some(cap),
                intersection_area: Some(spheroid_zone(a, c, z0, c) + disc),
                betti_intersection: (!marked.is_empty()).then_some([1, 0, 0]),
                marked,
                variant,
                ..Default::default()
            };
            let cut = frame_box(&f, [-reach, -reach, z0], [reach, reach, reach]);
            (solid.into(), cut.into(), exact)
        }
        1 => {
            let exact = Exact {
                intersection_volume: Some(volume),
                intersection_area: Some(skin),
                variant,
                ..Default::default()
            };
            let around = frame_box(&f, [-reach; 3], [reach; 3]);
            (solid.into(), around.into(), exact)
        }
        k @ (2 | 3) => {
            let shift = if k == 2 {
                [0.0, 0.0, 2.0 * c]
            } else {
                [2.0 * a, 0.0, 0.0]
            };
            let other = spheroid(
                Frame {
                    origin: at_frame(&f, shift),
                    ..f
                },
                a,
                c,
            );
            let exact = Exact {
                // Touching at one point, their union is one piece or two: a contact at the
                // limit, where either answer is right, so its Betti numbers are not asked.
                intersection_volume: Some(0.0),
                intersection_area: Some(0.0),
                distance: Some(0.0),
                variant,
                ..Default::default()
            };
            (solid.into(), other.into(), exact)
        }
        _ => {
            let (s, co) = 1.0f64.psin_cos();
            let g = Frame {
                origin,
                x: framed(&f, [co, s, 0.0]).1,
                y: framed(&f, [-s, co, 0.0]).1,
                z: f.z,
            };
            let exact = Exact {
                intersection_volume: Some(volume),
                intersection_area: Some(skin),
                betti_union: Some([1, 0, 0]),
                variant,
                ..Default::default()
            };
            (solid.into(), spheroid(g, a, c).into(), exact)
        }
    }
}

/// A paraboloid x² + y² ≤ 8z up to z = 8, turned from a parabola, a conic of weight 1, that meets
/// the axis square to it: its pole is no quadric primitive's. Cut at z = h, 10⁻² to 10⁻⁶ above
/// the pole, it keeps the tip `πkh²/2` with k = 8, its skin `πkh + (πk²/6)((1 + 4h/k)^{3/2} − 1)`.
/// The three heights are taken in turn.
pub(super) fn paraboloid_tip(r: &mut Rng) -> Drawn {
    let k = 8.0;
    let h = [1e-2, 1e-4, 1e-6][r.turn(3)];
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let solid = turned(
        f,
        vec![
            conic([0.0, 0.0], [4.0, 0.0], [8.0, 8.0], 1.0),
            line([8.0, 8.0], [0.0, 8.0]),
            line([0.0, 8.0], [0.0, 0.0]),
        ],
        TAU,
    );
    let cut = frame_box(&f, [-9.0, -9.0, -1.0], [9.0, 9.0, h]);
    // (1 + x)^{3/2} − 1 as (s − 1)(s² + s + 1) with s − 1 = x/(s + 1), so that a small x keeps its
    // digits.
    let x = 4.0 * h / k;
    let s = (1.0 + x).sqrt();
    let rise = x / (s + 1.0) * (s * s + s + 1.0);
    // A tip more than ten tolerances high must be kept, as one piece: it is held to its own size,
    // and points inside it and its apex are asked. One that high or less is within the margin
    // of nothing.
    let kept = !super::inside_the_band(h);
    let marked = if kept {
        let wide = (4.0 * h).sqrt() / 2.0;
        let inside = [[0.0, 0.0], [wide, 0.0], [0.0, -wide]]
            .map(|[x, y]| Marked::clear(Op::Intersection, false, at_frame(&f, [x, y, h / 2.0])));
        let apex = Marked {
            op: Op::Intersection,
            swap: false,
            at: f.origin,
            across: Some(framed(&f, [0.0, 0.0, -1.0]).1),
        };
        inside.into_iter().chain([apex]).collect()
    } else {
        Vec::new()
    };
    let exact = Exact {
        intersection_volume: Some(PI * k * h * h / 2.0),
        intersection_area: Some(PI * k * h + PI * k * k / 6.0 * rise),
        betti_intersection: kept.then_some([1, 0, 0]),
        small_intersection: kept,
        marked,
        variant: Some("booleans/degenerate/conic-meridian-cut-near-its-pole"),
        ..Default::default()
    };
    (solid.into(), cut.into(), exact)
}

/// The lemon: an arc of radius `big` centred `a` across the axis, turned, with `h = √(R² − a²)`
/// and `θ₀ = asin(h/R)`. Its volume, skin and the area of its meridian section's half.
pub(super) fn lemon(big: f64, a: f64) -> (f64, f64, f64) {
    let h = (big * big - a * a).sqrt();
    let t0 = (h / big).pasin();
    (
        PI * (2.0 * h * (big * big + a * a)
            - 2.0 * h.ppowi(3) / 3.0
            - 2.0 * a * (a * h + big * big * t0)),
        4.0 * PI * big * (h - a * t0),
        big * big * t0 - a * h,
    )
}

/// The apple: the part of a disc of radius `m` centred `big` out from the axis on its own side,
/// turned, with `k = √(m² − M²)`. Its volume, skin and meridian half-section's area.
pub(super) fn apple(big: f64, m: f64) -> (f64, f64, f64) {
    let k = (m * m - big * big).sqrt();
    let off = (big / m).pacos();
    (
        TAU * (PI * big * m * m + 2.0 * k.ppowi(3) / 3.0 + big * big * k - big * m * m * off),
        4.0 * PI * m * (big * (PI - off) + k),
        PI * m * m - m * m * off + big * k,
    )
}

/// A lemon (an arc of radius 5 centred 3 across the axis) or an apple (a disc of radius 5 centred
/// 3 out, the part on its own side of the axis), turned whole, and halved by a plane through the
/// axis, or cut square to the axis at its pole or 10⁻⁴ and 10⁻² past it: the lemon's tip, or the
/// apple's crown above its dimple.
pub(super) fn lemon_and_apple(r: &mut Rng) -> Drawn {
    let (big, a): (f64, f64) = (5.0, 3.0);
    let is_lemon = r.next_u64().is_multiple_of(2);
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let h = (big * big - a * a).sqrt();
    let (volume, skin, half, lp) = if is_lemon {
        let t0 = (h / big).pasin();
        let (v, s, half) = lemon(big, a);
        let arc = Seg::Arc {
            center: [-a, 0.0],
            radius: big,
            start: -t0,
            sweep: 2.0 * t0,
        };
        (v, s, half, vec![arc, line([0.0, h], [0.0, -h])])
    } else {
        let reach = PI - (a / big).pacos();
        let (v, s, half) = apple(a, big);
        let arc = Seg::Arc {
            center: [a, 0.0],
            radius: big,
            start: -reach,
            sweep: 2.0 * reach,
        };
        (v, s, half, vec![arc, line([0.0, h], [0.0, -h])])
    };
    let solid = turned(f, lp, TAU);
    let variant = Some("booleans/lemon-and-apple");
    if r.next_u64().is_multiple_of(2) {
        let exact = Exact {
            intersection_volume: Some(volume / 2.0),
            intersection_area: Some(skin / 2.0 + 2.0 * half),
            variant,
            ..Default::default()
        };
        return (solid.into(), beyond(origin, f.x, 0.0, 12.0).into(), exact);
    }
    let e = [0.0, 1e-4, 1e-2][pick(r, 3)];
    let (z0, vol, area) = if is_lemon {
        // Above z0 = h − e: π∫(√(R² − z²) − a)² dz, the skin 2πR∫(1 − a/√(R² − z²)) dz, and the
        // disc of the cut.
        let z0 = h - e;
        let g = |z: f64| {
            (big * big + a * a) * z
                - z.ppowi(3) / 3.0
                - a * (z * (big * big - z * z).sqrt() + big * big * (z / big).pasin())
        };
        let rim = (big * big - z0 * z0).sqrt() - a;
        let side = TAU * big * (e - a * ((h / big).pasin() - (z0 / big).pasin()));
        (z0, PI * (g(h) - g(z0)), side + PI * rim * rim)
    } else {
        // Above z0 = k + e the crown is the disc's band between M ∓ s, s = √(m² − z²), turned:
        // 4πM∫s dz, its two skins 4πMm∫dz/s, and the ring of the cut, 4πM·s0.
        let z0 = h + e;
        let s0 = (big * big - z0 * z0).sqrt();
        let off = (z0 / big).pacos();
        (
            z0,
            TAU * a * (big * big * off - z0 * s0),
            4.0 * PI * a * big * off + 4.0 * PI * a * s0,
        )
    };
    let exact = Exact {
        intersection_volume: Some(vol),
        intersection_area: Some(area),
        distance: Some(0.0),
        variant,
        ..Default::default()
    };
    let cut = frame_box(&f, [-9.0, -9.0, z0], [9.0, 9.0, 9.0]);
    (solid.into(), cut.into(), exact)
}

/// The hyperbola x² − 2y² = 2 from (r, −k) to (r, k), k = 1/√3, r = √(8/3): the conic of weight
/// 2/√3 whose control polygon's apex, where the end tangents meet, is (2/r, 0).
fn hyperbola_ends() -> (f64, f64) {
    (1.0 / 3f64.sqrt(), (8.0f64 / 3.0).sqrt())
}

/// The parabola y = x² from (−1, 1) to (1, 1) and the hyperbola x² − 2y² = 2, each closed by its
/// chord: conics of weight 1 and above it, which the suite otherwise draws only in gear flanks.
/// Extruded 5 and halved across its height, or turned whole clear of the axis and halved through
/// it. The parabola's segment is 4/3, the hyperbola's `2kr − √2·(k√(1 + k²) + asinh k)`, and
/// their turns follow by Pappus; the hyperbola's arc length is the suite's own integral. The two
/// conics, each extruded and turned, are taken in turn.
pub(super) fn conic_profiles(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let [conic_kind, made] = r.turns([2, 2]);
    let (parabola, extrude) = (conic_kind == 0, made == 0);
    let shift = if parabola && !extrude { 3.0 } else { 0.0 };
    let (k, rr) = hyperbola_ends();
    // The loop, its area, its outline's length, and ∫x ds round it.
    let (lp, area, outline, x_length) = if parabola {
        let p = |x: f64, y: f64| [x + shift, y];
        let arc = 5f64.sqrt() + 2f64.asinh() / 2.0;
        (
            vec![
                conic(p(-1.0, 1.0), p(0.0, -1.0), p(1.0, 1.0), 1.0),
                line(p(1.0, 1.0), p(-1.0, 1.0)),
            ],
            4.0 / 3.0,
            arc + 2.0,
            shift * (arc + 2.0),
        )
    } else {
        let w = 2.0 / 3f64.sqrt();
        let arc = 2.0 * ends(|y| ((1.0 + 3.0 * y * y) / (1.0 + y * y)).sqrt(), 0.0, k);
        let s2 = 2f64.sqrt();
        (
            vec![
                conic([rr, k], [2.0 / rr, 0.0], [rr, -k], w),
                line([rr, -k], [rr, k]),
            ],
            2.0 * k * rr - s2 * (k * (1.0 + k * k).sqrt() + k.asinh()),
            arc + 2.0 * k,
            (2.0 + s2 * 1f64.asinh()) / 3f64.sqrt() + 2.0 * k * rr,
        )
    };
    let profile = Profile { loops: vec![lp] };
    let variant = Some("constructions/parabola-and-hyperbola-profiles");
    if extrude {
        let height = 5.0;
        let solid = Primitive::Extrude {
            frame: f,
            profile,
            height,
        };
        let cut = frame_box(&f, [-5.0, -5.0, -1.0], [5.0, 5.0, height / 2.0]);
        let exact = Exact {
            intersection_volume: Some(area * height / 2.0),
            intersection_area: Some(2.0 * area + outline * height / 2.0),
            variant,
            ..Default::default()
        };
        (solid.into(), cut.into(), exact)
    } else {
        let moment = if parabola {
            shift * area
        } else {
            // ∫∫ x dA = ∫ (r² − 2 − 2y²)/2 dy over |y| ≤ k.
            (rr * rr - 2.0) * k - 2.0 * k.ppowi(3) / 3.0
        };
        let solid = Primitive::Revolve {
            frame: f,
            profile,
            angle: TAU,
        };
        let exact = Exact {
            intersection_volume: Some(PI * moment),
            intersection_area: Some(PI * x_length + 2.0 * area),
            variant,
            ..Default::default()
        };
        (solid.into(), beyond(origin, f.x, 0.0, 8.0).into(), exact)
    }
}

/// A periodic cubic loop through eight control points round `c` at radius `rad`.
fn ring_spline(c: [f64; 2], rad: f64) -> Spline {
    let n = 8;
    let mut ctrl: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let (s, co) = (TAU * i as f64 / n as f64).psin_cos();
            [c[0] + rad * co, c[1] + rad * s]
        })
        .collect();
    ctrl.extend_from_within(..3);
    Spline::new(3, (0..n + 7).map(|k| k as f64).collect(), ctrl)
}

/// Profiles that touch the axis and must be turned: a disc tangent to it, turned ¼, ½ or ¾; the
/// parabola x = 5y²/q² closed by x = 5, whose control polygon's apex lies across the axis; an
/// ellipse 9 along the axis and 4 across it tangent at the end of its minor axis; and a periodic
/// spline whose control polygon alone crosses the axis. Each is held whole by a box round it.
/// Volumes by Pappus: a quarter turn of the parabola is `(π/2)·20q`, of the ellipse `(π/2)·b·πab`.
/// Each profile with each turn is taken in turn.
pub(super) fn tangent_to_axis(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let [kind, quarters] = r.turns([4, 3]);
    let angle = [FRAC_PI_2, PI, 3.0 * FRAC_PI_2][quarters];
    let (solid, volume, area) = match kind {
        0 => {
            let rho = r.range(1.0, 4.0);
            let solid = Primitive::Revolve {
                frame: f,
                profile: Profile {
                    loops: vec![circle([rho, 0.0], rho, true)],
                },
                angle,
            };
            let disc = PI * rho * rho;
            (
                solid,
                angle * rho * disc,
                angle * rho * TAU * rho + 2.0 * disc,
            )
        }
        1 => {
            let q = [2.0, 4.0][pick(r, 2)];
            let lp = vec![
                line([5.0, -q], [5.0, q]),
                conic([5.0, q], [-5.0, 0.0], [5.0, -q], 1.0),
            ];
            // ∫x ds along the parabola x = 5y²/q², by the suite's own quadrature, and along x = 5.
            let bend = ends(
                |y| {
                    let x = 5.0 * y * y / (q * q);
                    x * (1.0 + (10.0 * y / (q * q)).ppowi(2)).sqrt()
                },
                -q,
                q,
            );
            let section = 20.0 * q / 3.0;
            (
                turned(f, lp, angle),
                angle * 20.0 * q,
                angle * (bend + 10.0 * q) + 2.0 * section,
            )
        }
        2 => {
            let (a, b) = (9.0, 4.0);
            let lp = vec![
                conic([0.0, 0.0], [0.0, -a], [b, -a], QUARTER),
                conic([b, -a], [2.0 * b, -a], [2.0 * b, 0.0], QUARTER),
                conic([2.0 * b, 0.0], [2.0 * b, a], [b, a], QUARTER),
                conic([b, a], [0.0, a], [0.0, 0.0], QUARTER),
            ];
            let section = PI * a * b;
            (
                turned(f, lp, angle),
                angle * b * section,
                angle * b * ellipse_length(a, b) + 2.0 * section,
            )
        }
        _ => {
            let solid = Primitive::Revolve {
                frame: f,
                profile: Profile {
                    loops: vec![vec![Seg::Spline(ring_spline([2.4, 0.0], 2.5))]],
                },
                angle,
            };
            let (v, s) = (solid.volume(), solid.area());
            (solid, v, s)
        }
    };
    let around = frame_box(&f, [-12.0; 3], [12.0; 3]);
    let exact = Exact {
        intersection_volume: Some(volume),
        intersection_area: Some(area),
        variant: Some("constructions/revolve-tangent-to-axis"),
        // The disc, parabola and ellipse touch the axis at a point without crossing it, which a
        // profile may: the solid touches itself there and is built, as api.md's Types say.
        ..Default::default()
    };
    (solid.into(), around.into(), exact)
}

/// Profiles whose ends lie on the axis and that dip past it between them, which must be refused:
/// an arc, two quarter ellipses, a hyperbola, and a periodic spline round a point 1 from the axis,
/// taken in turn.
pub(super) fn dips_past_axis(r: &mut Rng) -> Drawn {
    let f = Frame::at([0.0; 3]);
    let s = r.range(1.5, 3.0);
    let box_side = |w: f64| {
        vec![
            line([0.0, -s], [w, -s]),
            line([w, -s], [w, s]),
            line([w, s], [0.0, s]),
        ]
    };
    let mut lp = box_side(r.range(2.0, 5.0));
    let dip = r.range(0.5, 1.5);
    let profile = match r.turn(4) {
        0 => {
            // The arc from (0, s) to (0, −s) through (−dip, 0).
            let c = (s * s - dip * dip) / (2.0 * dip);
            let rad = c + dip;
            let start = s.patan2(-c);
            lp.push(Seg::Arc {
                center: [c, 0.0],
                radius: rad,
                start,
                sweep: TAU - 2.0 * start,
            });
            Profile { loops: vec![lp] }
        }
        1 => {
            lp.push(conic([0.0, s], [-dip, s], [-dip, 0.0], QUARTER));
            lp.push(conic([-dip, 0.0], [-dip, -s], [0.0, -s], QUARTER));
            Profile { loops: vec![lp] }
        }
        2 => {
            lp.push(conic([0.0, s], [-2.0 * dip, 0.0], [0.0, -s], 1.5));
            Profile { loops: vec![lp] }
        }
        _ => Profile {
            loops: vec![vec![Seg::Spline(ring_spline([1.0, 0.0], s))]],
        },
    };
    let solid = Primitive::Revolve {
        frame: f,
        profile,
        angle: TAU,
    };
    let exact = Exact {
        variant: Some("constructions/revolve-tangent-to-axis"),
        ..Default::default()
    };
    (
        solid.into(),
        frame_box(&f, [0.0; 3], [1.0; 3]).into(),
        exact,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &Primitive) -> f64 {
        let Primitive::Revolve { profile, .. } = p else {
            unreachable!()
        };
        profile.area()
    }

    fn turn_of(lp: Vec<Seg>) -> Primitive {
        turned(Frame::at([0.0; 3]), lp, TAU)
    }

    #[test]
    fn lemons_and_apples_meet_pappus() {
        let (big, a) = (5.0, 3.0);
        let h = 4.0;
        let t0 = (h / big).pasin();
        let l = turn_of(vec![
            Seg::Arc {
                center: [-a, 0.0],
                radius: big,
                start: -t0,
                sweep: 2.0 * t0,
            },
            line([0.0, h], [0.0, -h]),
        ]);
        let (v, s, half) = lemon(big, a);
        assert!((v - l.volume()).abs() < 1e-9, "{v} {}", l.volume());
        assert!((s - l.area()).abs() < 1e-9, "{s} {}", l.area());
        assert!((half - area(&l)).abs() < 1e-12);
        let reach = PI - (a / big).pacos();
        let p = turn_of(vec![
            Seg::Arc {
                center: [a, 0.0],
                radius: big,
                start: -reach,
                sweep: 2.0 * reach,
            },
            line([0.0, h], [0.0, -h]),
        ]);
        let (v, s, half) = apple(a, big);
        assert!((v - p.volume()).abs() < 1e-9, "{v} {}", p.volume());
        assert!((s - p.area()).abs() < 1e-9, "{s} {}", p.area());
        assert!((half - area(&p)).abs() < 1e-12);
    }

    #[test]
    fn a_spheroids_zone_is_its_whole_skin_and_a_balls_zone_is_archimedes() {
        // A ball's zone is 2πr times its height.
        let z = spheroid_zone(4.0, 4.0, -1.0, 3.0);
        assert!((z - TAU * 4.0 * 4.0).abs() < 1e-12);
        for (a, c) in [(6.0, 3.0), (3.0, 6.0)] {
            let s = spheroid(Frame::at([0.0; 3]), a, c);
            let whole = spheroid_zone(a, c, -c, c);
            assert!((whole - s.area()).abs() < 1e-8, "{whole} {}", s.area());
            assert!((s.volume() - 4.0 * PI * a * a * c / 3.0).abs() < 1e-9);
        }
    }

    #[test]
    fn conic_profiles_meet_the_protocols_own_measures() {
        for seed in 0..16 {
            let mut r = Rng::new(seed);
            r.at_case(seed as usize);
            let (a, _, e) = conic_profiles(&mut r);
            let Shape::Prim(p) = a else { unreachable!() };
            let half = e.intersection_volume.unwrap();
            assert!(
                (2.0 * half - p.volume()).abs() < 1e-9,
                "{half} {}",
                p.volume()
            );
        }
    }

    #[test]
    fn the_spline_that_must_build_stays_clear_of_the_axis_and_the_other_does_not() {
        let near = |sp: &Spline| {
            (0..=4000)
                .map(|i| {
                    let lo = sp.knots[sp.degree];
                    let hi = sp.knots[sp.ctrl.len()];
                    sp.eval(lo + (hi - lo) * i as f64 / 4000.0).0[0]
                })
                .fold(f64::INFINITY, f64::min)
        };
        let built = ring_spline([2.4, 0.0], 2.5);
        assert!(near(&built) > 0.05, "{}", near(&built));
        assert!(built.ctrl.iter().any(|c| c[0] < 0.0));
        assert!(near(&ring_spline([1.0, 0.0], 1.5)) < 0.0);
    }
}
