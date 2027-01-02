// Two shares on one simulated clock. Every button sends a real call to the contract engine, which accepts or
// refuses it. The screen replays the whole list of calls each time, so the balances always come from the engine.
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { useSearchParams } from 'react-router-dom'
import { Check, FastForward, Hand, HandCoins, Play, RotateCcw, ShieldCheck, SkipForward, Undo2, Vault as VaultIcon, X } from 'lucide-react'
import { Button } from '../components/Button'
import { Swap, Tween } from '../components/Motion'
import { formatNoid, type Practice, type PusakaError, type Replay, type Review, type Step } from '../pusaka'
import { fixedScenario, pilotFee } from '../engine/replay'
import { STAGES } from './FamilyScreen'
import { PEOPLE, PageHead, Verdict, WithPractice, blocks } from './parts'
import { asFailure, plain, useSession } from './session'

type Kind = Exclude<Step['call']['action']['kind'], 'owner_payment'>
type Actor = 'owner' | 'family'
type Outcome = Replay['outcomes'][number]

const START = 239_950
const FEE = '10000'

const ACTIONS: Record<Kind, { label: string; actor: Actor; icon: typeof Hand; done: string }> = {
  check_in: { label: 'Check in', actor: 'owner', icon: Hand, done: 'The owner checked in. The quiet period restarted.' },
  withdraw: { label: 'Take the money back', actor: 'owner', icon: Undo2, done: 'The owner took the deposit back.' },
  request: { label: 'Ask for the payout', actor: 'family', icon: Play, done: 'The family asked for the payout. The review started.' },
  cancel: { label: 'Cancel and return it', actor: 'family', icon: ShieldCheck, done: 'The claim was canceled. The deposit went back to the owner.' },
  collect: { label: 'Collect the payout', actor: 'family', icon: HandCoins, done: 'The contract paid the fixed address.' },
  return_reserve: { label: 'Return the reserve', actor: 'family', icon: Undo2, done: 'The reserve went back to the owner.' },
}

const LEGAL: Record<Review['stage'], Kind[]> = {
  insufficient_for_fee: [],
  owner_control: ['check_in', 'withdraw'],
  waiting_for_inactivity: ['cancel'],
  can_request: ['request', 'cancel'],
  window_expired: ['cancel'],
  under_review: ['cancel'],
  can_collect: ['collect'],
  return_only: ['return_reserve'],
}

/** Calls the contract should refuse at each stage. */
const WRONG: Record<Review['stage'], { label: string; kind: Kind; by: Actor }[]> = {
  insufficient_for_fee: [],
  owner_control: [{ label: 'Claim before handover', kind: 'request', by: 'family' }],
  waiting_for_inactivity: [{ label: 'Claim too early', kind: 'request', by: 'family' }, { label: 'Owner checks in late', kind: 'check_in', by: 'owner' }],
  can_request: [{ label: 'Skip the review', kind: 'collect', by: 'family' }, { label: 'Owner checks in late', kind: 'check_in', by: 'owner' }],
  under_review: [{ label: 'Collect too early', kind: 'collect', by: 'family' }, { label: 'Cancel with the owner’s key', kind: 'cancel', by: 'owner' }],
  can_collect: [{ label: 'Cancel too late', kind: 'cancel', by: 'family' }, { label: 'Owner takes it back', kind: 'withdraw', by: 'owner' }],
  return_only: [{ label: 'Claim a second time', kind: 'request', by: 'family' }],
  window_expired: [{ label: 'Request after the cutoff', kind: 'request', by: 'family' }],
}

const STORIES = [
  { title: 'A claim is canceled', end: 'The deposit went back to the owner. The other share did not change.' },
  { title: 'The family gets paid', end: 'The fixed address got the payout. The reserve went back to the owner.' },
] as const

const TELL: Record<Kind, string> = {
  check_in: 'The owner checks in one block before handover.',
  withdraw: 'The owner takes the money back.',
  request: 'No new check-in arrives. The family asks for the payout.',
  cancel: 'It was a mistake. The action key cancels one block before the review ends.',
  collect: 'The review ends and nobody cancels. The family collects.',
  return_reserve: 'The leftover fee reserve goes back to the owner.',
}

const noid = (micro: number) => `${formatNoid(String(Math.round(micro)))} NOID`

export function ClaimScreen() {
  const [params, setParams] = useSearchParams()
  const fixed = params.get('notice') === 'fixed'
  const { busy } = useSession()
  return (
    <div className="ds enter">
      <PageHead title="Rehearse the day it matters.">
        Play the owner or the family. Move the blocks forward, ask for a payout, cancel it or collect it. The contract
        rules are real. The money and the blocks are simulated.
      </PageHead>
      <div className="cl-schedule">
        <div className="pr-choices" role="group" aria-label="Claim schedule">
          <button type="button" aria-pressed={!fixed} disabled={busy} onClick={() => setParams({}, { replace: true })}>Rolling notice</button>
          <button type="button" aria-pressed={fixed} disabled={busy} onClick={() => setParams({ notice: 'fixed' }, { replace: true })}>Fixed window</button>
        </div>
        <p className="sim-hint">{fixed
          ? 'Try the pilot amounts with practice addresses. Each deposit starts with 0.1884 NOID. The family has 48 blocks to ask. Collection opens 24 blocks after the last request block.'
          : 'Start with 100 practice NOID. The owner can check in before handover. Each request starts its own review.'} Changing the schedule restarts this exercise.</p>
      </div>
      <WithPractice>{(practice) => <Claim key={String(fixed)} practice={practice} fixed={fixed} />}</WithPractice>
    </div>
  )
}

interface View { steps: Step[]; height: number; replay: Replay; reviews: (Review | null)[] }

function Claim({ practice, fixed }: { practice: Practice; fixed: boolean }) {
  const { run, busy, finish } = useSession()
  const scenario = fixed ? fixedScenario(practice.scenario) : practice.scenario
  const { schedule, owner, beneficiaries } = scenario.plan
  const [view, setView] = useState<View | null>(null)
  const [failure, setFailure] = useState<PusakaError | null>(null)
  const [selected, setSelected] = useState(0)
  const [story, setStory] = useState<{ share: number; at: number } | null>(null)
  const turn = useRef(0)

  /** Asks the engine for the balances after `steps` and the stage of each share at `height`. */
  async function load(steps: Step[], height: number) {
    const mine = ++turn.current
    setFailure(null)
    try {
      const replay = await run({ op: 'replay', scenario: { ...scenario, steps } })
      const reviews: (Review | null)[] = []
      for (const share of replay.shares) {
        reviews.push(share ? await run({ op: 'review', share, height: String(height) }) : null)
      }
      if (mine === turn.current) setView({ steps, height, replay, reviews })
      return replay
    } catch (error) {
      if (mine === turn.current) setFailure(asFailure(error))
      return null
    }
  }

  useEffect(() => {
    void load([], START)
    return () => { turn.current++ }
    // The practice plan is fixed for this screen; a new wallet remounts it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  if (!view) {
    return failure
      ? <Verdict tone="stop" title="The rehearsal could not start" code={failure.code}>{failure.message}</Verdict>
      : <div className="pw-card pr-loading" role="status"><p>Opening the contracts…</p></div>
  }

  const { steps, height, replay, reviews } = view
  const review = reviews[selected] ?? null
  const share = replay.shares[selected] ?? null
  const person = PEOPLE[selected]!
  const beneficiary = beneficiaries[selected]!

  async function send(shareIndex: number, kind: Kind, by: Actor, at: number) {
    const step: Step = {
      share: shareIndex + 1,
      call: {
        action: { kind }, height: String(at), fee_micronoid: fixed ? pilotFee(kind) : FEE,
        authority: by === 'owner' ? owner : beneficiaries[shareIndex]!.action_address,
      },
    }
    const next = await load([...steps, step], at + 1)
    const last = next?.outcomes.at(-1)
    if (last?.status === 'applied' && (kind === 'cancel' || kind === 'collect')) finish('claim')
    return last
  }

  function restart(next: typeof story = null) {
    setStory(next)
    if (next) setSelected(next.share)
    void load([], START)
  }

  async function runBoth() {
    const result = await load(scenario.steps, Number(scenario.steps.at(-1)!.call.height) + 1)
    if (result?.shares.every(s => s === null) && result.outcomes.every(o => o.status === 'applied')) {
      setSelected(1)
      finish('claim')
    }
  }

  const script = story ? scenario.steps.filter((s) => s.share === story.share + 1) : []
  const nextStep = story ? script[story.at] : undefined

  async function advance() {
    if (!story || !nextStep) return
    const kind = nextStep.call.action.kind as Kind
    const last = await send(story.share, kind, ACTIONS[kind].actor, Number(nextStep.call.height))
    if (last?.status === 'applied') setStory({ ...story, at: story.at + 1 })
  }

  const jumps = review ? jumpsFor(review, height, Number(schedule.handover_height)) : []
  const last = replay.outcomes.at(-1)
  const paidTo = (address: string, shareNumber: number) => replay.outcomes.reduce((sum, o) => (
    o.status === 'applied' && o.share === shareNumber && o.paid_to === address ? sum + Number(o.paid_micronoid) : sum), 0)
  const stage = review ? STAGES[review.stage] : null
  const ring = ringFor(review, height, schedule)

  return (
    <div className="sim-layout">
      <section className="sim-stage" aria-label="Simulated contract">
        <div className="sim-caption">
          <span className="sim-status swap" key={review?.stage ?? 'closed'} data-status={!review ? 'paid' : review.stage === 'owner_control' ? 'active' : 'review'}>
            {stage?.title ?? 'Share closed'}
          </span>
          <p role="status"><Swap k={`${selected}-${steps.length}-${review?.stage}`}>{last && last.status === 'applied' && last.share === selected + 1 && !review ? ACTIONS[last.action.kind as Kind].done : stage?.text ?? 'Nothing is left in this contract.'}</Swap></p>
          <span className="sim-clock num">Block <Tween value={height} format={(n) => blocks(Math.round(n))} /></span>
        </div>

        <div className="sim-net">
          <div className="sim-rail" aria-hidden />
          <Packet outcome={last} count={steps.length} />
          <Party icon={<Hand />} role="You" title="Owner">
            <Amount label="Returned" value={paidTo(owner, selected + 1)} />
            <p className="sim-watch">{review?.stage === 'owner_control' ? 'Your key is in control.' : 'Your key has no control after handover.'}</p>
          </Party>
          <Party icon={<VaultIcon />} role={`${person.name}’s share`} title="Contract">
            <div className="sim-ring" data-tone={ring.tone} role="img" aria-label={ring.label}>
              <svg viewBox="0 0 120 120" aria-hidden>
                <circle className="sim-ring-track" cx="60" cy="60" r={52} />
                <circle className="sim-ring-arc" cx="60" cy="60" r={52} strokeDasharray={`${RING} ${RING}`} strokeDashoffset={RING * (1 - ring.fraction)} transform="rotate(-90 60 60)" />
              </svg>
              <div className="sim-ring-centre" aria-hidden>
                {ring.left === null
                  ? <span className="sim-ring-check pop">{review ? <Play size={17} /> : <Check size={20} />}</span>
                  : <strong className="num">{ring.left}</strong>}
                <span>{ring.caption}</span>
              </div>
            </div>
            <Amount label="Inside" value={Number(share?.snapshot.amount_micronoid ?? 0)} />
          </Party>
          <Party icon={<HandCoins />} role="Family" title={person.name}>
            <Amount label="Received" value={paidTo(beneficiary.recipient, selected + 1)} gold />
            <p className="sim-watch">{review && review.authority !== review.owner ? 'The action key is in control.' : review ? 'Waits for handover.' : 'This share is done.'}</p>
          </Party>
        </div>

        <ul className="cl-shares" aria-label="Choose a share">
          {PEOPLE.map((p, i) => {
            const r = reviews[i]
            return (
              <li key={p.name}>
                <button type="button" aria-pressed={selected === i} disabled={story !== null && story.share !== i} style={{ '--heir': p.color } as CSSProperties} onClick={() => setSelected(i)}>
                  <span className="sim-petal" aria-hidden />
                  <span><strong>{p.name}’s share</strong><small>{r ? STAGES[r.stage].title : 'Closed'}</small></span>
                  <b className="num">{noid(Number(replay.shares[i]?.snapshot.amount_micronoid ?? 0))}</b>
                </button>
              </li>
            )
          })}
        </ul>

        <dl className="cl-total" aria-label="Simulated deposits and call fees">
          <div><dt>In contracts</dt><dd className="num">{formatNoid(replay.remaining_micronoid)}</dd></div>
          <div><dt>Paid out</dt><dd className="num">{formatNoid(replay.paid_micronoid)}</dd></div>
          <div><dt>Call fees</dt><dd className="num">{formatNoid(replay.fees_micronoid)}</dd></div>
          <div><dt>Total</dt><dd className="num">{formatNoid(scenario.plan.deposit_micronoid)} NOID</dd></div>
        </dl>
        {fixed && <p className="cl-funding">Funding cost 0.0058 NOID per deposit. The totals above start after funding.</p>}
      </section>

      <aside className="sim-panel" aria-label="Controls">
        <div className="sim-card cl-story">
          <h2>{story ? STORIES[story.share]!.title : 'Follow a story'}</h2>
          {!story && (
            <>
              <p className="sim-hint">Choose an outcome. The contract checks each step.</p>
              <div className="sim-actions">
                {[1, 0].map((i) => (
                  <Button key={i} variant={i === 1 ? 'primary' : 'secondary'} icon={i === 1 ? <HandCoins /> : <ShieldCheck />} disabled={busy}
                    onClick={() => restart({ share: i, at: 0 })}>{STORIES[i]!.title}</Button>
                ))}
                <Button variant="ghost" icon={<FastForward />} disabled={busy} onClick={runBoth}>Run both cases</Button>
              </div>
            </>
          )}
          {story && (
            <>
              <ol className="cl-dots" aria-label={`Step ${Math.min(story.at + 1, script.length)} of ${script.length}`}>
                {script.map((_, i) => <li key={i} data-state={i < story.at ? 'done' : i === story.at ? 'now' : 'next'} />)}
              </ol>
              <p className="cl-tell"><Swap k={story.at}>{fixed && nextStep?.call.action.kind === 'request'
                ? story.share === 1 ? 'Ask on the last allowed block. The full review still applies.' : 'Ask four blocks after handover. The family can still cancel.'
                : nextStep ? TELL[nextStep.call.action.kind as Kind] : STORIES[story.share]!.end}</Swap></p>
              {nextStep && <p className="sim-hint num">At block {blocks(nextStep.call.height)}</p>}
              <div className="sim-actions">
                {nextStep
                  ? <Button icon={<SkipForward />} loading={busy} onClick={advance}>{ACTIONS[nextStep.call.action.kind as Kind].label}</Button>
                  : <Button icon={<Play />} disabled={busy} onClick={() => restart({ share: 1 - story.share, at: 0 })}>{STORIES[1 - story.share]!.title}</Button>}
                <Button variant="ghost" icon={nextStep ? <X /> : <RotateCcw />} disabled={busy} onClick={() => (nextStep ? setStory(null) : restart())}>
                  {nextStep ? 'Take over' : 'Explore on your own'}
                </Button>
              </div>
            </>
          )}
        </div>

        {!story && (
          <>
            <div className="sim-card">
              <h2>{person.name}’s share</h2>
              {review ? (
                <>
                  <p className="sim-hint">{review.stage === 'owner_control' ? 'You are the owner now.' : 'You hold the family’s action key now.'}</p>
                  <div className="sim-actions">
                    {LEGAL[review.stage].filter(kind => !fixed || kind !== 'check_in').map((kind, i) => {
                      const { label, actor, icon: Icon } = ACTIONS[kind]
                      return <Button key={kind} variant={i ? 'secondary' : 'primary'} icon={<Icon />} disabled={busy} onClick={() => send(selected, kind, actor, height)}>{label}</Button>
                    })}
                  </div>
                </>
              ) : <p className="sim-hint">This share is closed. Choose the other share or start again.</p>}
            </div>

            {review && (
              <div className="sim-card">
                <h2>Move time</h2>
                <div className="pr-choices">
                  {jumps.map((jump) => (
                    <button key={jump.label} type="button" disabled={busy} onClick={() => load(steps, jump.to)}><FastForward size={14} aria-hidden /> {jump.label}</button>
                  ))}
                  <button type="button" disabled={busy} onClick={() => load(steps, height + 1)}>1 block</button>
                  <button type="button" disabled={busy} onClick={() => load(steps, height + 10)}>10 blocks</button>
                </div>
              </div>
            )}

            {review && WRONG[review.stage].length > 0 && (
              <div className="sim-card">
                <h2>Try to break a rule</h2>
                <div className="pr-choices">
                  {WRONG[review.stage].map((test) => (
                    <button key={test.label} type="button" disabled={busy} onClick={() => send(selected, test.kind, test.by, height)}>{test.label}</button>
                  ))}
                </div>
              </div>
            )}
            <Button variant="ghost" icon={<RotateCcw />} disabled={busy} onClick={() => restart()}>Start again</Button>
          </>
        )}
      </aside>

      <section className="sim-card sim-log" aria-labelledby="claim-log">
        {failure && <Verdict tone="stop" title="That step did not run" code={failure.code}>{failure.message}</Verdict>}
        <div className="sim-log-head">
          <h2 id="claim-log">What the contract said</h2>
          <span className="sim-hint">Simulated. A refused call costs nothing here.</span>
        </div>
        {replay.outcomes.length === 0 && <p className="sim-hint">No calls yet. Follow a story or send your own.</p>}
        <ol>{replay.outcomes.map((outcome, i) => <Entry key={i} outcome={outcome} />).reverse()}</ol>
      </section>
    </div>
  )
}

const RING = 2 * Math.PI * 52

function ringFor(review: Review | null, height: number, schedule: Practice['scenario']['plan']['schedule']) {
  const open = (caption: string, label: string) => ({ left: null, fraction: 1, caption, label, tone: 'done' })
  const wait = (left: number, total: number, caption: string, tone: string) => (
    { left, fraction: Math.min(1, left / total), caption, label: `${left} ${caption}`, tone })
  if (!review) return open('Closed', 'Share closed')
  switch (review.stage) {
    case 'owner_control': return wait(Number(schedule.handover_height) - height, 100, 'to handover', 'active')
    case 'waiting_for_inactivity': return wait(Number(review.earliest_request_height) - height, Number(schedule.idle_blocks), 'quiet left', 'active')
    case 'under_review': return wait(Number(review.collect_from_height) - height, Number(schedule.review_blocks), 'review left', 'review')
    case 'can_request': return open('Can claim', 'Ready for a claim')
    case 'window_expired': return open('Window closed', 'Return to the owner')
    case 'can_collect': return open('Can collect', 'Ready to collect')
    default: return open('Reserve', 'Only the reserve is left')
  }
}

function jumpsFor(review: Review, height: number, handover: number) {
  const points: { label: string; to: number }[] = []
  if (review.stage === 'owner_control') points.push({ label: 'Last owner block', to: handover - 1 }, { label: 'Handover', to: handover })
  if (review.earliest_request_height) points.push({ label: 'First claim block', to: Number(review.earliest_request_height) })
  if (review.earliest_request_height && review.last_request_height) {
    const cutoff = Number(review.last_request_height)
    points.push({ label: 'Last request block', to: cutoff }, { label: 'Miss the window', to: cutoff + 1 })
  }
  if (review.collect_from_height) {
    const open = Number(review.collect_from_height)
    points.push({ label: 'Last review block', to: open - 1 }, { label: 'Payout opens', to: open })
  }
  return points.filter((p, i) => p.to > height && points.findIndex((q) => q.to === p.to) === i)
}

function Party({ icon, role, title, children }: { icon: ReactNode; role: string; title: string; children: ReactNode }) {
  return (
    <div className="sim-node">
      <span className="sim-node-mark cl-mark" aria-hidden>{icon}</span>
      <p className="sim-node-chain">{role}</p>
      <p className="sim-node-title">{title}</p>
      <div className="sim-node-body">{children}</div>
    </div>
  )
}

function Amount({ label, value, gold }: { label: string; value: number; gold?: boolean }) {
  return <div className="sim-vault" data-paid={gold && value > 0}><span>{label}</span><strong className="num"><Tween value={value} format={(n) => noid(n === value ? n : Math.round(n / 10_000) * 10_000)} /></strong></div>
}

/** A light that crosses the rail after each accepted call, toward whoever it reaches. */
function Packet({ outcome, count }: { outcome: Outcome | undefined; count: number }) {
  if (!outcome || outcome.status !== 'applied') return null
  const kind = outcome.action.kind as Kind
  const route = kind === 'collect' ? 'to-family' : kind === 'check_in' ? 'from-owner' : kind === 'request' ? 'from-family' : 'to-owner'
  return <span key={count} className="cl-packet" data-route={route} aria-hidden><i /></span>
}

function Entry({ outcome }: { outcome: Outcome }) {
  const ok = outcome.status === 'applied'
  const call = ok ? outcome : outcome.step.call
  const share = ok ? outcome.share : outcome.step.share
  const kind = call.action.kind as Kind
  return (
    <li className="sim-entry" data-ok={ok}>
      <span className="cl-tick" aria-hidden>{ok ? <Check size={14} /> : <X size={14} />}</span>
      <div>
        <p className="sim-entry-note">{ok ? ACTIONS[kind].done : <><b>Refused: {ACTIONS[kind].label.toLowerCase()}.</b> {plain(outcome.error.message)}</>}</p>
        <p className="sim-entry-meta">
          <code>{kind}</code><span className="sim-entry-chain">{PEOPLE[share - 1]?.name}’s share</span>
          {ok && Number(outcome.paid_micronoid) > 0 && <span className="sim-entry-chain num">{formatNoid(outcome.paid_micronoid)} NOID paid</span>}
          {ok && <span className="sim-entry-chain num">{formatNoid(call.fee_micronoid)} NOID fee</span>}
        </p>
      </div>
      <span className="num sim-entry-time">{blocks(call.height)}</span>
      <span className="sr-only">{ok ? 'Accepted' : 'Refused'}</span>
    </li>
  )
}
