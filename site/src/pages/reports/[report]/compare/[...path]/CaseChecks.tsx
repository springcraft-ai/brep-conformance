import { Annot } from '@/components'
import type { CheckView } from './index.data'
import { Why } from './Why'

function Row({ c }: { c: CheckView }) {
  return (
    <div className="bc-casechecks__row" data-ran={String(c.ran)}>
      <span className="bc-clause">
        <span className="bc-machine">{c.clause}</span>
        <span className="bc-clause__promise">{c.promise}</span>
        {!c.ran && <Annot>not run</Annot>}
      </span>
      <Why text={c.detail} lines={2} />
    </div>
  )
}

// The checks a kernel failed on the case shown, each with what it found, then those it could not be
// asked, each with why.
export function CaseChecks({ kernel, checks }: { kernel: string; checks: CheckView[] }) {
  const failed = checks.filter(c => c.ran)
  const notRun = checks.filter(c => !c.ran)
  return (
    <div className="bc-casechecks">
      {failed.length > 0 && <p className="bc-body">Checks {kernel} failed on this case:</p>}
      {failed.map((c, i) => (
        <Row key={`${c.clause}-${i}`} c={c} />
      ))}
      {notRun.length > 0 && <p className="bc-body">Checks not run, as {kernel} cannot be asked:</p>}
      {notRun.map((c, i) => (
        <Row key={`${c.clause}-not-run-${i}`} c={c} />
      ))}
    </div>
  )
}
