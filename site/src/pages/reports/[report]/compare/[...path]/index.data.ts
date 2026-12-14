import { site } from '@/data/source'
import { readDoc } from '@/docs/source'
import {
  boardSegment,
  leaderboard,
  passes,
  type SuiteView,
  type AtLimit,
  type CaseRow,
  type Check,
  type Failure,
  type Feature,
  type Grade,
  type Kind,
  type Plane,
  type Report,
  type TestEntry,
} from '@/data/results'
import type { PageEntry } from '@/site/page'
import {
  boardRows,
  defaultCompare,
  grid,
  underPrefix,
  type GridGroup,
} from '../../../../_home/model'
import { clausesOf } from './definition'
import { titleOf } from './format'

// The places a page carries per check; the suite records at most 32.
const MAX_POINTS = 32

export interface CheckView extends Check {
  promise: string
}

// One case a kernel failed, with its checks.
export interface CaseView {
  id: string
  checks: CheckView[]
}

// What one kernel wrote for a case: its drawing, and a STEP file for each solid the case shows.
export interface CaseFiles {
  glb: string | null
  steps: string[]
}

// One case of the test, with each kernel's grade on it and the files that kernel wrote, both in
// `kernels` order: null where its report has no such case, or it wrote no file.
export interface CaseOption {
  id: string
  grades: (Grade | null)[]
  files: (CaseFiles | null)[]
  // Why each kernel drew nothing, as its first export error; '' where it drew or the suite said
  // nothing.
  undrawn: string[]
  // Why each kernel got its grade on this case, '' where it says nothing, and how it failed.
  whys: string[]
  failures: (Failure | null)[]
  // The checks each kernel failed on this case, none where its report carries none.
  checks: CheckView[][]
  // The step each kernel stopped at without an answer, refused or otherwise, as `op` and how it
  // ended; null where every step it ran finished.
  stops: (Stop | null)[]
  // The case's own terms, the same in every report: how it is judged, whether it lies at a limit,
  // what a blend or an edit asks for, and the plane its drawing is best cut at.
  kind: Kind | null
  atLimit: AtLimit | null
  feature: Feature | null
  section: Plane | null
}

export interface Stop {
  op: string
  outcome: string
}

export interface KernelView {
  kernel: string
  // Its page in the report: boardSegment.
  segment: string
  version: string
  suite: string
  grade: Grade
  why: string
  failure: Failure | null
  passing: number
  total: number
  // Its place on the leaderboard, from 0.
  rank: number
  // The kernel's worst case, when it is not a pass.
  worst: CaseView | null
}

export interface TestProps {
  page: 'test'
  // The report the page is in: a suite version.
  suite: string
  test: string
  slug: string
  operation: string
  kind: Kind
  cases: number
  kernels: KernelView[]
  caseList: CaseOption[]
}

// A level of the suite's tree above its tests, such as booleans/degenerate: the leaderboard's
// table of the tests under it.
export interface LevelProps {
  page: 'level'
  suite: string
  level: string
  kernels: string[]
  // Each kernel's page in the report, in `kernels` order: boardSegment.
  segments: string[]
  // The kernels the table compares at first, as the leaderboard does.
  shown: string[]
  groups: GridGroup[]
}

export type Props = TestProps | LevelProps

let docs: { clauses: Record<string, string> } | undefined
const specs = () => (docs ??= { clauses: clausesOf(readDoc('contract.md')) })

function checksOf(c: CaseRow): CheckView[] {
  return c.checks.map(k => ({
    ...k,
    promise: specs().clauses[k.clause] ?? '',
    points: k.points.slice(0, MAX_POINTS),
    normals: k.normals.slice(0, MAX_POINTS),
  }))
}

function caseView(c: CaseRow): CaseView {
  return { id: c.id, checks: checksOf(c) }
}

// The first step a kernel did not finish, where it stopped.
function stopOf(c: CaseRow | undefined): Stop | null {
  const s = c?.ops.find(o => o.outcome !== 'done')
  return s ? { op: s.op, outcome: s.outcome } : null
}

export function propsOf(t: TestEntry, latest: Report[]): TestProps {
  const kernels: KernelView[] = []
  const rowsOf: Map<string, CaseRow>[] = []
  const board = leaderboard(latest).map(r => r.kernel)
  for (const r of latest) {
    const k = t.kernels[r.identity.kernel]
    if (!k) continue
    const rows = r.cases.filter(c => c.operation === t.operation && c.slug === t.slug)
    rowsOf.push(new Map(rows.map(c => [c.id, c])))
    const worst = rows.find(c => c.grade === k.grade)
    kernels.push({
      kernel: r.identity.kernel,
      segment: boardSegment(r),
      version: r.identity.version,
      suite: r.methodology.suite,
      grade: k.grade,
      why: k.why,
      failure: k.failure,
      passing: k.summary.passing,
      total: k.summary.total,
      rank: board.indexOf(r.identity.kernel),
      worst: worst && !passes(worst.grade) ? caseView(worst) : null,
    })
  }
  const caseList = t.cases.flatMap((id): CaseOption[] => {
    const rows = rowsOf.map(rows => rows.get(id))
    if (!rows.some(Boolean)) return []
    return [
      {
        id,
        grades: rows.map(c => c?.grade ?? null),
        files: rows.map(c => (c?.glb || c?.steps.length ? { glb: c.glb, steps: c.steps } : null)),
        undrawn: rows.map(c => (c && !c.glb ? (c.drawErrors[0] ?? '') : '')),
        whys: rows.map(c => c?.why ?? ''),
        failures: rows.map(c => c?.failure ?? null),
        checks: rows.map(c => (c ? checksOf(c) : [])),
        stops: rows.map(stopOf),
        kind: rows.find(Boolean)?.kind ?? null,
        atLimit: rows.find(c => c?.atLimit)?.atLimit ?? null,
        feature: rows.find(c => c?.feature)?.feature ?? null,
        section: rows.find(c => c?.section)?.section ?? null,
      },
    ]
  })
  return {
    page: 'test',
    suite: latest[0]?.methodology.suite ?? '',
    test: t.test,
    slug: t.slug,
    operation: t.operation,
    kind: t.kind,
    cases: t.cases.length,
    kernels,
    caseList,
  }
}

// Every level above a test in the suite's tree, each once, in the order the tests come.
export function levelsOf(tests: string[]): string[] {
  const levels = tests.flatMap(t =>
    t
      .split('/')
      .slice(0, -1)
      .map((_, i, parts) => parts.slice(0, i + 1).join('/')),
  )
  return [...new Set(levels)].filter(l => !tests.includes(l))
}

export function levelPropsOf(v: SuiteView, level: string): LevelProps {
  const kernels = v.leaderboard.map(r => r.kernel)
  return {
    page: 'level',
    suite: v.suite,
    level,
    kernels,
    segments: v.leaderboard.map(r => r.segment),
    shown: defaultCompare(boardRows(v.leaderboard)),
    groups: grid(
      v.tests.filter(t => underPrefix(t.test, level)),
      kernels,
    ),
  }
}

export function entries(): PageEntry<Props>[] {
  const s = site()
  return s.suites.flatMap(v => [
    ...v.tests.map(t => ({
      params: { report: v.suite, path: t.test },
      props: propsOf(t, v.latest),
      title: titleOf(t.test),
      description: `${t.test}: each case, each kernel's result on it, and the checks it failed.`,
    })),
    ...levelsOf(v.tests.map(t => t.test)).map(level => ({
      params: { report: v.suite, path: level },
      props: levelPropsOf(v, level),
      title: titleOf(level),
      description: `Each kernel's result on every test under ${level}.`,
    })),
  ])
}
