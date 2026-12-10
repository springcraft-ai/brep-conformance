import { describe, expect, it } from 'vitest'
import type { Grade } from '@/data/results'
import {
  bannerOf,
  drawnBy,
  requestLabel,
  kernelOrder,
  point,
  stepLabel,
  caseFamilies,
  testName,
  titleOf,
  trailOf,
  value,
  zoomKeyOf,
} from './format'

describe('zoomKeyOf', () => {
  it('names ⌘ on Apple systems and ctrl elsewhere', () => {
    expect(zoomKeyOf('macOS', 'MacIntel')).toBe('⌘')
    expect(zoomKeyOf(undefined, 'iPad')).toBe('⌘')
    expect(zoomKeyOf('Windows', 'Win32')).toBe('ctrl')
    expect(zoomKeyOf(undefined, 'Linux x86_64')).toBe('ctrl')
  })

  it('falls back to the older platform string when the newer one is empty', () => {
    expect(zoomKeyOf('', 'MacIntel')).toBe('⌘')
  })
})

describe('trailOf', () => {
  it('climbs from a test to its report through the page of each level', () => {
    expect(trailOf('1.0.0', 'booleans/degenerate/equal-cylinders-crossing')).toEqual([
      { label: 'Report 1.0.0', href: '/reports/1.0.0/' },
      { label: 'booleans', href: '/reports/1.0.0/compare/booleans/' },
      { label: 'degenerate', href: '/reports/1.0.0/compare/booleans/degenerate/' },
    ])
    expect(trailOf('1.0.0', 'fillets/box-all-edges').map(c => c.label)).toEqual([
      'Report 1.0.0',
      'fillets',
    ])
  })
})

describe('titleOf', () => {
  it('capitalizes each word but the minor ones inside the title', () => {
    expect(titleOf('booleans/coincident/thread-crest-on-a-shank-from-where-it-runs-out')).toBe(
      'Thread Crest on a Shank from Where It Runs Out',
    )
    expect(titleOf('booleans')).toBe('Booleans')
    expect(titleOf('x/a-solid-with-itself')).toBe('A Solid with Itself')
  })
})

describe('value', () => {
  it('writes counts whole, small values in exponent form, the rest to six figures', () => {
    expect(value(8)).toBe('8')
    expect(value(3700.244)).toBe('3700.24')
    expect(value(0.000776)).toBe('7.76e-4')
    expect(value(1e-7)).toBe('1.00e-7')
    expect(value(0)).toBe('0')
    expect(point([1.08, -12.7, 0.111])).toBe('1.08, -12.7, 0.111')
  })
})

describe('testName', () => {
  it('keeps only the last level and reads hyphens as spaces', () => {
    expect(testName('booleans/overlap/spheres')).toBe('spheres')
    expect(testName('modify/offset-drilled-block-hole-fills')).toBe(
      'offset drilled block hole fills',
    )
  })
})

describe('caseFamilies', () => {
  it('names no family every id shares, and drops the hash', () => {
    expect(caseFamilies(['separated-b201c5cb8261410a', 'separated-64253debd143b5c0'])).toEqual([
      '',
      '',
    ])
  })

  it('keeps the family where the ids are of more than one', () => {
    expect(caseFamilies(['box-box-1a2b3c4d5e6f7a8b', 'box-sphere-0011223344556677'])).toEqual([
      'box-box',
      'box-sphere',
    ])
  })
})

describe('kernelOrder', () => {
  it('ranks the kernels by their cases at each tier in turn, then by fewer failures', () => {
    const cases: (Grade | null)[][] = [
      ['1e-7', '1e-7', '1e-6'],
      ['1e-6', '1e-7', '1e-7'],
      ['fail', '1e-7', '1e-7'],
    ]
    expect(kernelOrder(cases, [0, 1, 2])).toEqual([1, 2, 0])
  })

  it('breaks a tie on the test by the leaderboard', () => {
    expect(kernelOrder([['1e-7', '1e-7', 'fail']], [2, 0, 1])).toEqual([1, 0, 2])
  })
})

describe('drawnBy', () => {
  const drew = { glb: 'x.glb' }
  const inOrder = [0, 1, 2]

  it('shows the drawing of the kernel that passed at the best tier', () => {
    expect(drawnBy([drew, drew, drew], ['fail', '1e-5', '1e-7'], inOrder)).toBe(2)
    expect(drawnBy([drew, drew], ['refused', '1e-3'], [0, 1])).toBe(1)
  })

  it('breaks a tie by the kernels’ order', () => {
    expect(drawnBy([drew, drew, drew], ['1e-7', 'fail', '1e-7'], [2, 1, 0])).toBe(2)
    expect(drawnBy([drew, drew, drew], ['1e-7', 'fail', '1e-7'], inOrder)).toBe(0)
  })

  it('shows the kernel asked for wherever it wrote a drawing, a failing or a partial one too', () => {
    expect(drawnBy([drew, drew], ['1e-7', '1e-5'], [0, 1], 1)).toBe(1)
    expect(drawnBy([drew, drew], ['1e-7', 'fail'], [0, 1], 1)).toBe(1)
    expect(drawnBy([drew, drew], ['1e-5', 'refused'], [0, 1], 1)).toBe(1)
  })

  it('shows another kernel where the one asked for wrote no drawing', () => {
    expect(drawnBy([drew, null], ['1e-7', '1e-7'], [0, 1], 1)).toBe(0)
  })

  it('asked for nothing, shows a kernel with a result before a partial drawing', () => {
    expect(drawnBy([drew, drew], ['refused', 'fail'], [0, 1])).toBe(1)
    expect(drawnBy([drew, null], ['timeout', '1e-7'], [0, 1])).toBe(0)
  })

  it('shows a failing kernel’s drawing only where no kernel that passed drew the case', () => {
    expect(drawnBy([drew, null], ['fail', '1e-7'], [0, 1])).toBe(0)
    expect(drawnBy([drew, drew], ['crash', 'fail'], [1, 0])).toBe(1)
  })

  it('shows a kernel that built the case before one that refused, though refusing passed', () => {
    expect(drawnBy([drew, drew], ['1e-7', '1e-6'], [0, 1], -1, [true, false])).toBe(1)
    expect(drawnBy([drew, drew], ['1e-7', '1e-6'], [0, 1], 0, [true, false])).toBe(0)
    expect(drawnBy([drew, drew], ['1e-7', '1e-6'], [0, 1], -1, [true, true])).toBe(0)
  })

  it('shows none where no kernel wrote a drawing', () => {
    expect(drawnBy([null, { glb: null }], ['1e-7', '1e-7'], [0, 1], 0)).toBeNull()
  })
})

describe('stepLabel', () => {
  it('names a lone file plainly, and one of several by its solid’s role', () => {
    const at = 'https://cdn.example/b/1.0.0/k/1/t/x/box-box-1f.0123456789abcdef'
    expect(stepLabel(`${at}.step`)).toBe('step')
    expect(stepLabel(`${at}.main.step`)).toBe('step · main')
    expect(stepLabel(`${at}.alt-2.step`)).toBe('step · alt-2')
  })
})

describe('requestLabel', () => {
  it('says the act and its size, a minus sign before one below zero', () => {
    const f = (act: string, size: number, radii: number[] = []) =>
      requestLabel({ act, points: [], size, radii })
    expect(f('chamfer', -1.3)).toBe('chamfer, distance −1.3')
    expect(f('fillet', 0)).toBe('fillet, radius 0')
    expect(f('chamfer_distances', 0, [1, 2.5])).toBe('chamfer, distances 1, 2.5')
    expect(f('chamfer_two', 1, [2])).toBe('chamfer, distances 1, 2')
    expect(f('fillet_radii', 0, [3])).toBe('fillet, radii 3')
    expect(f('shell', 0.4)).toBe('shell, thickness 0.4')
    expect(f('delete_faces', 0)).toBe('delete faces')
  })
})

describe('a pass by refusal among the kernels', () => {
  it('ranks with 1e-7, ahead of a kernel that built what it had to refuse', () => {
    expect(kernelOrder([['fail', 'refused-as-required', '1e-7']], [0, 1, 2])).toEqual([1, 2, 0])
    const drew = { glb: 'x.glb' }
    expect(drawnBy([drew, drew], ['fail', 'refused-as-required'], [0, 1])).toBe(1)
  })
})

describe('bannerOf', () => {
  const refusedAt = { op: 'chamfer', outcome: 'refused' }
  it('says whether a case that must be refused was', () => {
    expect(bannerOf('rejection', null, '1e-7', refusedAt)).toEqual({
      text: 'Must refuse · refused, as required',
      held: true,
    })
    expect(bannerOf('rejection', null, 'fail', null)?.text).toBe('Must refuse · built it')
  })

  it('says a pass by refusal refused as the case asks', () => {
    expect(bannerOf('rejection', null, 'refused-as-required', refusedAt)).toEqual({
      text: 'Must refuse · refused, as required',
      held: true,
    })
    expect(bannerOf('exact', 'formed', 'refused-as-allowed', null)).toEqual({
      text: 'Refused at the limit · either answer passes',
      held: true,
    })
    expect(bannerOf('exact', null, 'refused-as-allowed', refusedAt)).toEqual({
      text: 'May refuse · refused, as allowed',
      held: true,
    })
  })

  it('says either answer passes at a limit, and which was given', () => {
    expect(bannerOf('exact', 'formed', '1e-7', refusedAt)?.text).toBe(
      'Refused at the limit · either answer passes',
    )
    expect(bannerOf('exact', 'formed', '1e-7', null)?.text).toBe(
      'Built at the limit · either answer passes',
    )
  })

  it('names the step a kernel refused where it had to build; a plain pass gets none', () => {
    expect(bannerOf('exact', null, 'refused', { op: '2 fillet', outcome: 'refused' })).toEqual({
      text: 'Must build · refused at 2 fillet',
      held: false,
    })
    expect(bannerOf('exact', null, '1e-7', null)).toBeNull()
    expect(bannerOf('rejection', null, null, null)).toBeNull()
  })
})
