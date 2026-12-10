// Where a drawn mesh is not one closed surface: edges that one triangle uses (open), edges that
// more than two use (overused), and edges inside one face whose two triangles turn more than
// FOLD apart (folded). Across a face's edge a sharp turn is the shape's own, so only a face's
// inside is looked at for folds.
import type { Shape } from './glb'

// How far two triangles of one face may turn apart before the face is folded: 100°.
export const FOLD = (100 * Math.PI) / 180

export interface Flaws {
  open: number
  overused: number
  folded: number
  // Two xyz ends per flawed edge.
  segments: Float32Array
}

// The drawing gives each face its own vertices, so they are welded first: vertices within `weld`
// of one another, a few steps of the file's quantization over the mesh's box, are one.
function welded(positions: Float32Array, weld: number): Uint32Array {
  const n = positions.length / 3
  const out = new Uint32Array(n)
  const cells = new Map<string, number[]>()
  const cell = (x: number) => Math.floor(x / weld)
  for (let i = 0; i < n; i++) {
    const [x, y, z] = [positions[i * 3]!, positions[i * 3 + 1]!, positions[i * 3 + 2]!]
    const [cx, cy, cz] = [cell(x), cell(y), cell(z)]
    let found = -1
    for (let dx = -1; dx <= 1 && found < 0; dx++)
      for (let dy = -1; dy <= 1 && found < 0; dy++)
        for (let dz = -1; dz <= 1 && found < 0; dz++)
          for (const j of cells.get(`${cx + dx},${cy + dy},${cz + dz}`) ?? []) {
            const d = Math.hypot(
              positions[j * 3]! - x,
              positions[j * 3 + 1]! - y,
              positions[j * 3 + 2]! - z,
            )
            if (d <= weld) {
              found = j
              break
            }
          }
    if (found >= 0) {
      out[i] = out[found]!
      continue
    }
    out[i] = i
    const key = `${cx},${cy},${cz}`
    const list = cells.get(key)
    if (list) list.push(i)
    else cells.set(key, [i])
  }
  return out
}

function normalOf(p: Float32Array, a: number, b: number, c: number): [number, number, number] {
  const u = [0, 1, 2].map(k => p[b * 3 + k]! - p[a * 3 + k]!)
  const v = [0, 1, 2].map(k => p[c * 3 + k]! - p[a * 3 + k]!)
  const n: [number, number, number] = [
    u[1]! * v[2]! - u[2]! * v[1]!,
    u[2]! * v[0]! - u[0]! * v[2]!,
    u[0]! * v[1]! - u[1]! * v[0]!,
  ]
  const len = Math.hypot(...n)
  return len > 0 ? [n[0] / len, n[1] / len, n[2] / len] : [0, 0, 0]
}

export function flawsOf(shape: Shape): Flaws {
  const { positions: p, triangles: t, faces } = shape
  const none = { open: 0, overused: 0, folded: 0, segments: new Float32Array(0) }
  if (t.length < 3) return none
  const lo = [Infinity, Infinity, Infinity]
  const hi = [-Infinity, -Infinity, -Infinity]
  for (let i = 0; i < p.length; i += 3)
    for (let k = 0; k < 3; k++) {
      lo[k] = Math.min(lo[k]!, p[i + k]!)
      hi[k] = Math.max(hi[k]!, p[i + k]!)
    }
  const diag = Math.hypot(...[0, 1, 2].map(k => hi[k]! - lo[k]!))
  const id = welded(p, Math.max((4 * diag) / 65535, 1e-12))
  // Each edge by its welded ends, with the triangles that use it.
  const edges = new Map<string, number[]>()
  for (let f = 0; f * 3 < t.length; f++) {
    const v = [id[t[f * 3]!]!, id[t[f * 3 + 1]!]!, id[t[f * 3 + 2]!]!]
    if (v[0] === v[1] || v[1] === v[2] || v[2] === v[0]) continue
    for (let k = 0; k < 3; k++) {
      const [a, b] = [v[k]!, v[(k + 1) % 3]!]
      const key = a < b ? `${a},${b}` : `${b},${a}`
      const list = edges.get(key)
      if (list) list.push(f)
      else edges.set(key, [f])
    }
  }
  const segments: number[] = []
  const counts = { open: 0, overused: 0, folded: 0 }
  const cosFold = Math.cos(FOLD)
  for (const [key, used] of edges) {
    let flawed: keyof typeof counts | null = null
    if (used.length === 1) flawed = 'open'
    else if (used.length > 2) flawed = 'overused'
    else if (faces) {
      const [f, g] = used as [number, number]
      if (faces[t[f * 3]!] === faces[t[g * 3]!]) {
        const nf = normalOf(p, t[f * 3]!, t[f * 3 + 1]!, t[f * 3 + 2]!)
        const ng = normalOf(p, t[g * 3]!, t[g * 3 + 1]!, t[g * 3 + 2]!)
        const dot = nf[0] * ng[0] + nf[1] * ng[1] + nf[2] * ng[2]
        if (Math.hypot(...nf) > 0 && Math.hypot(...ng) > 0 && dot < cosFold) flawed = 'folded'
      }
    }
    if (!flawed) continue
    counts[flawed]++
    const [a, b] = key.split(',').map(Number) as [number, number]
    segments.push(p[a * 3]!, p[a * 3 + 1]!, p[a * 3 + 2]!, p[b * 3]!, p[b * 3 + 1]!, p[b * 3 + 2]!)
  }
  return { ...counts, segments: Float32Array.from(segments) }
}

// The flaws of several shapes, as one.
export function allFlaws(shapes: Shape[]): Flaws {
  const each = shapes.map(flawsOf)
  const segments = new Float32Array(each.reduce((n, f) => n + f.segments.length, 0))
  let at = 0
  for (const f of each) {
    segments.set(f.segments, at)
    at += f.segments.length
  }
  const sum = (k: 'open' | 'overused' | 'folded') => each.reduce((n, f) => n + f[k], 0)
  return { open: sum('open'), overused: sum('overused'), folded: sum('folded'), segments }
}

// The flaws in words, such as "3 open edges, 2 folded".
export function flawWords(f: Flaws): string {
  const parts = [
    f.open && `${f.open} open`,
    f.overused && `${f.overused} overused`,
    f.folded && `${f.folded} folded`,
  ].filter(Boolean)
  return parts.length
    ? `${parts.join(', ')} edge${f.open + f.overused + f.folded > 1 ? 's' : ''}`
    : ''
}
