import { useEffect, useMemo, useRef, useState } from 'react'
import { useUrlSearch } from '@/components/search'
import { Segmented } from '@/ds'
import { Annot, fmt, GradeLabel, gradeLabel, GradeMark, PageHead, Table } from '@/components'
import { url } from '@/site/href'
import {
  bannerOf,
  caseFamilies,
  drawnBy,
  kernelOrder,
  madeNoResult,
  point,
  requestLabel,
  testName,
  trailOf,
  value,
} from './format'
import type { Grade } from '@/data/results'
import type { CaseOption, CheckView, KernelView, Props, TestProps } from './index.data'
import { LevelPage } from './LevelPage'
import type { Mark } from './scan'
import { CaseKernels } from './CaseKernels'
import { ScanView } from './ScanView'
import { sectionFor } from './section'
import { Why } from './Why'
import './page.css'

export const hydrate = true

// A place a check found the kernel wrong: a sample point on the wrong side, or a normal off.
interface PointRow {
  i: number
  p: [number, number, number]
  clause: string
  kernel: string
  shape: string
}

const placed = (inside: boolean) => (inside ? 'inside' : 'outside')
const normalText = (n: readonly number[] | null) => (n ? `normal ${point(n)}` : 'none: a crease')

// The places a kernel's failed checks found it wrong, each once, as rows and as marks.
function placesOf(checks: CheckView[]): { rows: PointRow[]; marks: Mark[] } {
  const rows: PointRow[] = []
  const marks: Mark[] = []
  for (const c of checks) {
    for (const q of c.points) {
      rows.push({
        i: rows.length,
        p: q.p,
        clause: c.clause,
        kernel: placed(q.got),
        shape: placed(q.want),
      })
      marks.push({ p: q.p, held: q.got })
    }
    for (const q of c.normals) {
      rows.push({
        i: rows.length,
        p: q.p,
        clause: c.clause,
        kernel: normalText(q.got),
        shape: normalText(q.want),
      })
      marks.push({ p: q.p, held: false, normal: { want: q.want, got: q.got } })
    }
  }
  return { rows, marks }
}

// The case to open on, where the address names none: a case a kernel failed with places to mark,
// else a case a kernel failed, else the first.
function defaultCase(kernels: KernelView[], caseList: CaseOption[]): string {
  const marked = kernels.find(k => k.worst?.checks.some(c => c.points.length || c.normals.length))
  return marked?.worst?.id ?? kernels.find(k => k.worst)?.worst?.id ?? caseList[0]?.id ?? ''
}

// The case a link names: its number in the list, from 1, or its id.
function caseAt(caseList: CaseOption[], v: string | null): CaseOption | null {
  if (v === null) return null
  return /^[1-9]\d*$/.test(v)
    ? (caseList[Number(v) - 1] ?? null)
    : (caseList.find(c => c.id === v) ?? null)
}

// A kernel as the leaderboard names it: its name, linking to its report, over its version.
function KernelName({ k }: { k: KernelView }) {
  return (
    <span className="tp-kernel">
      <a className="tp-kernel__name" href={url.kernel(k.suite, k.segment)}>
        {k.kernel}
      </a>
      <span className="tp-kernel__version">{fmt.version(k.version)}</span>
    </span>
  )
}

// What a check weighed and counted, in a line.
function weighed(c: CheckView): string {
  const measures = c.measures.map(m => {
    const ends =
      m.got !== null && m.want !== null ? `${value(m.got)} against ${value(m.want)}, ` : ''
    return `${m.measure} ${ends}off by ${value(m.error)} of ${value(m.bound)} ${m.unit}`
  })
  const counts = c.counts.map(
    k => `${k.got} ${k.count}, ${k.limit} ${k.exact ? 'expected' : 'allowed'}`,
  )
  return [...measures, ...counts].join('; ')
}

function ChecksOf({ k }: { k: KernelView }) {
  const worst = k.worst!
  return (
    <div className="bc-checks">
      <div className="bc-checks__head">
        <KernelName k={k} />
        <GradeLabel grade={k.grade} />
        {k.failure && <Annot>{k.failure}</Annot>}
        <span className="bc-checks__case bc-machine">{worst.id}</span>
      </div>
      <div className="bc-scroll">
        <Table<CheckView & { key: string }>
          rowKey="key"
          sortBy={null}
          rows={worst.checks.map((c, i) => ({ ...c, key: `${c.clause}-${i}` }))}
          columns={[
            {
              key: 'clause',
              label: 'clause',
              render: c => (
                <span className="bc-clause">
                  <span className="bc-machine">{c.clause}</span>
                  <span className="bc-clause__promise">{c.promise}</span>
                </span>
              ),
            },
            { key: 'tier', label: 'holds at' },
            { key: 'detail', label: 'what it found', render: c => weighed(c) || c.detail },
          ]}
        />
      </div>
    </div>
  )
}

// The checks a kernel failed on the case shown, each with what it found.
function CaseChecks({ kernel, checks }: { kernel: string; checks: CheckView[] }) {
  return (
    <div className="bc-casechecks">
      <p className="bc-body">Checks {kernel} failed on this case:</p>
      {checks.map((c, i) => (
        <div key={`${c.clause}-${i}`} className="bc-casechecks__row">
          <span className="bc-clause">
            <span className="bc-machine">{c.clause}</span>
            <span className="bc-clause__promise">{c.promise}</span>
          </span>
          <Why text={c.detail} lines={2} />
        </div>
      ))}
    </div>
  )
}

// A kernel whose case put points on the wrong side, which its reason says, in a report that lists
// no checks: a report written before the suite recorded where.
const misplaces = (grade: Grade | null, why: string) => grade === 'fail' && /\bpoints?\b/i.test(why)

// Every case of the test against every kernel, one mark each. A row shows that case's shape.
function CaseList({
  caseList,
  kernels,
  shownId,
  onPick,
}: {
  caseList: CaseOption[]
  kernels: KernelView[]
  shownId: string
  onPick: (c: CaseOption) => void
}) {
  const [only, setOnly] = useState<'all' | 'short'>('all')
  const scroll = useRef<HTMLDivElement>(null)

  // Brings the case shown into the list's own view, without moving the page.
  useEffect(() => {
    const box = scroll.current
    const row = box?.querySelector<HTMLElement>('tr[aria-selected="true"]')
    if (!box || !row) return
    const head = box.querySelector('thead')?.clientHeight ?? 0
    const top = row.offsetTop - head
    if (top < box.scrollTop || top + row.clientHeight > box.scrollTop + box.clientHeight - head)
      box.scrollTop = Math.max(0, top - (box.clientHeight - head) / 2)
  }, [shownId])
  const label = useMemo(() => {
    const short = caseFamilies(caseList.map(c => c.id))
    const width = String(caseList.length).length
    return new Map(
      caseList.map((c, i) => [c.id, { n: String(i + 1).padStart(width, '0'), short: short[i]! }]),
    )
  }, [caseList])
  const short = caseList.filter(c => c.grades.some(g => g !== null && g !== '1e-7'))
  const rows = only === 'short' && short.length ? short : caseList
  // Where every case must be refused, one line says so; else each such case is marked.
  const refuseAll = caseList.length > 0 && caseList.every(c => c.kind === 'rejection')
  const tag = (c: CaseOption) =>
    refuseAll ? null : c.kind === 'rejection' ? 'must refuse' : c.atLimit ? 'at limit' : null
  return (
    <div className="bc-caselist">
      {refuseAll && <p className="bc-annot bc-caselist__note">every case must be refused</p>}
      <Segmented
        label="cases"
        options={[
          { id: 'all', label: `all ${caseList.length}` },
          {
            id: 'short',
            label: `any short ${short.length}`,
            disabled: short.length === 0 || short.length === caseList.length,
          },
        ]}
        value={rows === short ? 'short' : 'all'}
        onChange={id => setOnly(id as 'all' | 'short')}
      />
      <div className="bc-caselist__scroll" ref={scroll}>
        <table>
          <thead>
            <tr>
              <th scope="col">case</th>
              {kernels.map(k => (
                <th key={k.kernel} scope="col" className="bc-caselist__kernel">
                  <span>{k.kernel}</span>
                </th>
              ))}
              <th aria-hidden="true" className="bc-caselist__lean" />
            </tr>
          </thead>
          <tbody>
            {rows.map(c => (
              <tr key={c.id} aria-selected={c.id === shownId}>
                <th scope="row">
                  <button
                    type="button"
                    className="sc-focus bc-machine"
                    title={c.id}
                    onClick={() => onPick(c)}
                  >
                    <span className="bc-caselist__n">{label.get(c.id)!.n}</span>
                    {label.get(c.id)!.short && ` ${label.get(c.id)!.short}`}
                    {tag(c) && <span className="bc-caselist__tag">{tag(c)}</span>}
                  </button>
                </th>
                {c.grades.map((g, i) => (
                  <td key={kernels[i]!.kernel}>
                    {g ? (
                      <GradeMark grade={g} title={`${kernels[i]!.kernel}: ${gradeLabel(g)}`} />
                    ) : (
                      <span title={`${kernels[i]!.kernel}: not run`}>–</span>
                    )}
                  </td>
                ))}
                <td aria-hidden="true" />
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  )
}

export default function ComparePage(props: Props) {
  return props.page === 'level' ? <LevelPage {...props} /> : <TestPage {...props} />
}

function TestPage(props: TestProps) {
  const { suite, test, kernels, caseList } = props
  // The view is named by the address alone: ?kernel=<id>&case=<number>, or the case's id. Every
  // control here changes the address, and the page draws what it names.
  const [search, setSearch] = useUrlSearch()
  const asked = kernels.findIndex(k => k.kernel === search.get('kernel'))
  const picked = caseAt(caseList, search.get('case'))
  const [focus, setFocus] = useState<number | null>(null)
  useEffect(() => setFocus(null), [search.toString()])
  const order = useMemo(
    () =>
      kernelOrder(
        caseList.map(c => c.grades),
        kernels.map(k => k.rank),
      ),
    [caseList, kernels],
  )

  const shownId = picked?.id ?? defaultCase(kernels, caseList)
  const shownCase = caseList.find(c => c.id === shownId) ?? null
  const numberOf = (id: string | undefined) => String(caseList.findIndex(c => c.id === id) + 1)
  // Each kernel that refused a step of the case: it made no result there, even where refusing
  // passes, so another kernel's result is drawn before its drawing. A case that must be refused
  // draws only its input, the same whoever refused it.
  const rejection = shownCase?.kind === 'rejection'
  const refused = rejection ? [] : (shownCase?.stops.map(s => s?.outcome === 'refused') ?? [])
  // The address's kernel where it has a result to draw; else the best kernel that has one, and a
  // warning where the address named a kernel. One address always shows one drawing.
  const drawn = shownCase ? drawnBy(shownCase.files, shownCase.grades, order, asked, refused) : null
  const files = drawn === null ? null : shownCase!.files[drawn]!
  // A drawing of a kernel that made no result holds only what it made before it stopped.
  const partial = drawn === null ? null : shownCase!.grades[drawn]!
  const partialGrade =
    partial && refused[drawn!] ? 'refused' : partial && madeNoResult(partial) ? partial : null
  // The kernel the page is about: the one the address names, else the one drawn.
  const selected = asked >= 0 ? asked : drawn
  const name = (i: number) => kernels[i]!.kernel
  const stopOf = (i: number) => shownCase?.stops[i] ?? null
  const gradeOf = (i: number) => shownCase?.grades[i] ?? null
  const checks = useMemo(
    () => (selected !== null && shownCase?.checks[selected]) || [],
    [selected, shownCase],
  )
  const { rows, marks } = useMemo(() => placesOf(checks), [checks])
  // The best kernel on this test that ran the case, which the drawing would show but for a refusal.
  const ranked = order.find(i => gradeOf(i) !== null) ?? -1
  const by = (() => {
    if (drawn === null) return null
    const stop = stopOf(drawn)
    if (asked >= 0 && asked !== drawn) {
      const wrong = rejection && gradeOf(drawn) === 'fail' ? ', which it should have refused' : ''
      return rejection
        ? `${name(asked)} drew no input · the input as ${name(drawn)} builds it${wrong}`
        : `${name(asked)} has no drawing · showing ${name(drawn)}’s`
    }
    if (asked < 0 && ranked >= 0 && ranked !== drawn && refused[ranked]) {
      const what = stopOf(ranked)?.op ?? 'the case'
      return `${name(ranked)} refused ${what} · showing ${name(drawn)}’s`
    }
    if (!partialGrade || rejection) return null
    const at = stop ? ` at ${stop.op}` : ''
    return `${name(drawn)} ${partialGrade}${at} · showing only what it made before it stopped`
  })()
  const said =
    shownCase && selected !== null
      ? bannerOf(shownCase.kind, shownCase.atLimit, gradeOf(selected), stopOf(selected))
      : null
  const request = shownCase?.feature ? requestLabel(shownCase.feature) : null
  const banner = said && (
    <div className="bc-scan__banner" data-held={String(said.held)}>
      <span>
        {selected !== null && `${name(selected)}: `}
        {said.text}
      </span>
      {request && <small>asked: {request}</small>}
    </div>
  )
  const flawed = checks.some(c => ['B1', 'B23', 'Q2'].includes(c.clause))
  const draw = (k: string) =>
    setSearch([
      ['kernel', k],
      ['case', numberOf(shownId)],
    ])
  const pickCase = (c: CaseOption) =>
    setSearch([
      ['kernel', search.get('kernel')],
      ['case', numberOf(c.id)],
    ])
  const failed = kernels.filter(k => k.worst)
  const checked = failed.filter(k => k.worst!.checks.length)
  const unlisted =
    selected !== null &&
    checks.length === 0 &&
    misplaces(gradeOf(selected), shownCase?.whys[selected] ?? '')

  return (
    <div className="fn-page tp">
      <PageHead trail={trailOf(suite, test)} title={testName(test)} />
      <section className="bc-section" aria-label="cases">
        <div className="bc-cases">
          <div className="bc-cases__shape">
            <ScanView
              glb={files?.glb ?? null}
              caption={shownId}
              marks={marks}
              focus={focus}
              onPick={setFocus}
              missing={partialGrade}
              section={sectionFor(test, shownCase?.section ?? null)}
              banner={banner}
              flawed={flawed}
              // A warning, only where the drawing is not the whole result of the kernel selected:
              // another kernel's drawing stands in, or the drawing is partial.
              by={by}
            />
            {selected !== null && rows.length > 0 && (
              <div className="bc-points">
                <p className="bc-body">
                  Where {name(selected)} was wrong in case{' '}
                  <span className="bc-machine">{shownId}</span>: sample points on the wrong side,
                  and normals off. Select one to mark it.
                </p>
                <div className="bc-points__scroll">
                  <Table<PointRow>
                    rowKey="i"
                    sortBy={null}
                    rows={rows}
                    selected={focus}
                    onRow={r => setFocus(r.i === focus ? null : r.i)}
                    columns={[
                      { key: 'i', label: '#', align: 'right', render: r => r.i + 1 },
                      { key: 'p', label: 'point · mm', render: r => point(r.p) },
                      { key: 'clause', label: 'clause' },
                      { key: 'kernel', label: 'kernel' },
                      { key: 'shape', label: 'shape' },
                    ]}
                  />
                </div>
              </div>
            )}
            {unlisted && (
              <p className="bc-annot bc-points__none">
                no points drawn: the report does not list where {name(selected!)} misplaced them
              </p>
            )}
            {selected !== null && checks.length > 0 && (
              <CaseChecks kernel={name(selected)} checks={checks} />
            )}
            {shownCase && (
              <div className="bc-thiscase">
                <CaseKernels
                  shownId={shownId}
                  kernels={kernels}
                  grades={shownCase.grades}
                  files={shownCase.files}
                  whys={shownCase.whys}
                  failures={shownCase.failures}
                  selected={selected}
                  onDraw={draw}
                />
              </div>
            )}
          </div>
          <div className="bc-cases__list">
            <div className="bc-cases__table">
              <CaseList caseList={caseList} kernels={kernels} shownId={shownId} onPick={pickCase} />
            </div>
          </div>
        </div>
      </section>

      {checked.length > 0 && (
        <details className="bc-section bc-fold">
          <summary className="bc-section__label">
            <h2 className="bc-annot bc-section__title">checks</h2>
            <Annot>contract clauses, worst case per kernel</Annot>
          </summary>
          {checked.map(k => (
            <ChecksOf key={k.kernel} k={k} />
          ))}
        </details>
      )}
    </div>
  )
}
