// Read-only checks against the two local pilot nodes. The desktop host picks the ports. There is no way to send.
import { useRef, useState } from 'react'
import { Download, FileCheck2, RefreshCw, ScanLine, Server, ShieldCheck, Upload } from 'lucide-react'
import { Button, ButtonLink } from '../components/Button'
import { DOWNLOADS_URL, PROOF_URL, desktop } from '../lib/env'
import { formatNoid, type Inspection, type PilotRole, type PusakaError, type Replies } from '../pusaka'
import { STAGES } from './FamilyScreen'
import { PageHead, Verdict, blocks, readImage } from './parts'
import { asFailure, useSession } from './session'

const ROLES: { role: PilotRole; title: string; text: string }[] = [
  { role: 'owner', title: 'Owner node', text: 'The wallet that makes the deposit' },
  { role: 'family', title: 'Family node', text: 'The wallet that can claim' },
]

const FINDINGS: Record<Inspection['finding'], { title: string; text: string; tone: 'ok' | 'wait' | 'stop' }> = {
  exact_match: { tone: 'ok', title: 'This deposit is on the chain now', text: 'The node shows the same contract, slot and amount.' },
  found: { tone: 'wait', title: 'A deposit uses this contract', text: 'Compare the exact deposit before you rely on it.' },
  inactive: { tone: 'wait', title: 'No answer about money yet', text: 'Contracts are not active on this node.' },
  not_synced: { tone: 'wait', title: 'No answer about money yet', text: 'The node is still catching up.' },
  runtime_unavailable: { tone: 'wait', title: 'No answer about money yet', text: 'The contract runtime is not available.' },
  no_matching_output: { tone: 'wait', title: 'No match for these terms', text: 'The contract may have moved on. Ask for newer terms or a receipt. This does not mean the money is lost.' },
  slot_empty: { tone: 'wait', title: 'This deposit has moved', text: 'Ask for newer terms or a receipt. This does not mean the money is lost.' },
  different_opening: { tone: 'wait', title: 'The terms have changed', text: 'Ask for the newest card. This does not mean the money is lost.' },
  reused_slot: { tone: 'stop', title: 'Stop. This is another deposit', text: 'The slot now belongs to something else.' },
  different_amount: { tone: 'stop', title: 'Stop. The amount is different', text: 'The card and the chain do not agree.' },
}

export function NodeScreen() {
  return (
    <div className="ds enter">
      <PageHead title="Ask your own node.">
        A card can only repeat what someone wrote. Your Parano1d node can check the chain. Pusaka reads it and never
        sends money.
      </PageHead>
      {desktop ? <LocalNode /> : <NeedsDesktop />}
    </div>
  )
}

function NeedsDesktop() {
  return (
    <div className="st-row">
      <section className="pw-card" aria-labelledby="nd-title">
        <span className="pw-symbol"><Server aria-hidden /></span>
        <h2 id="nd-title">This part needs the desktop app</h2>
        <p className="pw-fine">A website should not reach into the node on your computer. The desktop app can, on your computer only.</p>
        <ul className="nd-list">
          <li>See if each node is synced and connected</li>
          <li>Estimate the cost of a small pilot</li>
          <li>Compare a family card with the live chain</li>
        </ul>
        <div><ButtonLink href={DOWNLOADS_URL} icon={<Download />}>Get the desktop app</ButtonLink></div>
      </section>
      <section className="pw-card" aria-labelledby="nd-proof">
        <span className="pw-symbol pw-symbol--accent"><FileCheck2 aria-hidden /></span>
        <h2 id="nd-proof">Want to see real checks first?</h2>
        <p className="pw-fine">The evidence page lists what was checked on Parano1d mainnet and what is still open.</p>
        <div><ButtonLink href={PROOF_URL} variant="secondary">Open mainnet evidence</ButtonLink></div>
      </section>
    </div>
  )
}

type Health = Replies['pilot_health']

function LocalNode() {
  return (
    <>
      <div className="st-row">{ROLES.map((r) => <NodeCard key={r.role} {...r} />)}</div>
      <LiveCard />
    </>
  )
}

function NodeCard({ role, title, text }: (typeof ROLES)[number]) {
  const { run, busy } = useSession()
  const [health, setHealth] = useState<Health | null>(null)
  const [failure, setFailure] = useState<PusakaError | null>(null)
  async function check() {
    setFailure(null)
    try { setHealth(await run({ op: 'pilot_health', role })) }
    catch (error) { setHealth(null); setFailure(asFailure(error)) }
  }
  const profile = health?.profile
  const budget = health?.budget
  return (
    <section className="pw-card" aria-label={title}>
      <div className="pw-card-heading">
        <div><h2>{title}</h2><p>{text}</p></div>
        <Button variant="secondary" icon={<RefreshCw />} loading={busy} onClick={check}>{profile ? 'Check again' : 'Check node'}</Button>
      </div>
      {failure && <Verdict tone="wait" title="The node did not answer" code={failure.code}>{failure.message} This does not mean a balance is zero.</Verdict>}
      {profile && (
        <>
          <Verdict tone={profile.ready ? 'ok' : 'wait'} title={profile.ready ? 'Ready for checks' : 'Not ready'}>
            {profile.ready ? 'Synced with Parano1d mainnet. This does not prove a deposit.' : profile.reason ?? 'Wait for the node to catch up.'}
          </Verdict>
          <dl className="pw-details">
            <div><dt>Block</dt><dd className="num">{blocks(profile.health.height)}</dd></div>
            <div><dt>Synced</dt><dd>{profile.health.synced ? 'Yes' : 'No'}</dd></div>
            <div><dt>Connected peers</dt><dd className="num">{profile.health.connected_peers}</dd></div>
            <div><dt>Contract ABI</dt><dd className="num">{profile.health.abi_version}</dd></div>
            {budget && <div><dt>NOID needed for a two-case pilot</dt><dd className="num">{formatNoid(budget.estimated_wallet_needed_micronoid)}</dd></div>}
            {budget && <div><dt>Of that, fees</dt><dd className="num">{formatNoid(budget.estimated_fees_micronoid)}</dd></div>}
          </dl>
          {budget && <p className="pw-fine">This is an estimate. Nothing was sent. Exchange costs are not included.</p>}
        </>
      )}
    </section>
  )
}

function LiveCard() {
  const { run, busy } = useSession()
  const [picture, setPicture] = useState<{ name: string; image: string } | null>(null)
  const [recipient, setRecipient] = useState('')
  const [commitment, setCommitment] = useState('')
  const [role, setRole] = useState<PilotRole>('family')
  const [result, setResult] = useState<(Replies['pilot_inspect'] & { amount: string }) | null>(null)
  const [failure, setFailure] = useState<PusakaError | null>(null)
  const file = useRef<HTMLInputElement>(null)

  const revision = useRef(0)
  function clear() { setResult(null); setFailure(null); return ++revision.current }
  async function choose(files: FileList | null) {
    const picked = files?.[0]
    if (!picked) return
    const token = clear()
    setPicture(null)
    try {
      const image = await readImage(picked)
      if (token === revision.current) setPicture({ name: picked.name, image })
    } catch (error) { if (token === revision.current) setFailure(asFailure(error)) }
    if (file.current) file.current.value = ''
  }
  async function check() {
    if (!picture) return
    const token = clear()
    try {
      const { profile } = await run({ op: 'pilot_health', role })
      if (token !== revision.current) return
      const card = await run({
        op: 'read_family', image: picture.image, recipient: recipient.trim(), commitment: commitment.trim(),
        height: String(BigInt(profile.health.height) + 1n),
      })
      if (token !== revision.current) return
      const inspected = await run({ op: 'pilot_inspect', role, share: card.share })
      if (token === revision.current) setResult({ ...inspected, amount: card.share.snapshot.amount_micronoid })
    } catch (error) { if (token === revision.current) setFailure(asFailure(error)) }
  }
  const finding = result && FINDINGS[result.inspection.finding]

  return (
    <section className="pw-card" aria-labelledby="nd-live">
      <div className="pw-card-heading"><div>
        <h2 id="nd-live">Compare a family card with the chain</h2>
        <p>Use a card from a real pilot. Practice cards are not on the chain.</p>
      </div></div>
      <form className="pr-form nd-form" onSubmit={(event) => { event.preventDefault(); void check() }}>
        <div className="nd-file">
          <Button variant="secondary" icon={<Upload />} disabled={busy} onClick={() => file.current?.click()} type="button">{picture ? 'Change picture' : 'Choose card picture'}</Button>
          <span className="pw-fine">{picture?.name ?? 'PNG or JPEG, up to 8 MB'}</span>
          <input ref={file} className="sr-only" type="file" accept="image/png,image/jpeg" tabIndex={-1} aria-label="Family card picture" onChange={(e) => void choose(e.target.files)} />
        </div>
        <label>Payout address you expect
          <input className="mono" value={recipient} required spellCheck={false} autoComplete="off" onChange={(e) => { setRecipient(e.target.value); clear() }} />
        </label>
        <label>Contract address <small>from a separate message</small>
          <input className="mono" value={commitment} required spellCheck={false} autoComplete="off" onChange={(e) => { setCommitment(e.target.value); clear() }} />
        </label>
        <label>Ask this node
          <select value={role} onChange={(e) => { setRole(e.target.value as PilotRole); clear() }}>
            {ROLES.map((r) => <option key={r.role} value={r.role}>{r.title}</option>)}
          </select>
        </label>
        <div><Button type="submit" icon={<ScanLine />} loading={busy} disabled={!picture || !recipient.trim() || !commitment.trim()}>Compare</Button></div>
      </form>
      {failure && <Verdict tone="stop" title="The check did not finish" code={failure.code}>{failure.message}</Verdict>}
      {result && finding && (
        <>
          <Verdict tone={finding.tone} title={finding.title} code={result.inspection.finding}>{finding.text}</Verdict>
          {result.review && result.inspection.finding === 'exact_match' && (
            <dl className="pw-details">
              <div><dt>Confirmed contract balance</dt><dd className="num">{formatNoid(result.amount)} NOID</dd></div>
              <div><dt>Checked through block</dt><dd className="num">{blocks(result.inspection.health.height)}</dd></div>
              <div><dt>Schedule</dt><dd>{result.review.last_request_height ? 'Fixed window' : 'Rolling notice'}</dd></div>
              {result.review.earliest_request_height && <div><dt>First request block</dt><dd className="num">{blocks(result.review.earliest_request_height)}</dd></div>}
              {result.review.collect_from_height && <div><dt>First collection block</dt><dd className="num">{blocks(result.review.collect_from_height)}</dd></div>}
              <div><dt>Current two-output fee estimate</dt><dd className="num">{formatNoid(result.inspection.health.payment_fee_micronoid)} NOID</dd></div>
            </dl>
          )}
          {result.review && !result.inspection.fee_cap_covers_payment_estimate && <Verdict tone="stop" title="The fee exceeds the contract limit">Check Core again before opening a claim. This fee could prevent a payout.</Verdict>}
          {result.review && (
            <div className="pr-next">
              <span className="pw-symbol pw-symbol--accent"><ShieldCheck aria-hidden /></span>
              <div>
                <h2>{STAGES[result.review.stage].title}</h2>
                <p className="pw-fine">{STAGES[result.review.stage].text} Checked for the block after {blocks(result.inspection.health.height)}.</p>
                {result.review.last_request_height && result.review.scheduled_collection_height &&
                  <p className="pw-fine">The last request block is {blocks(result.review.last_request_height)}. An accepted claim allows collection from block {blocks(result.review.scheduled_collection_height)}.</p>}
              </div>
            </div>
          )}
        </>
      )}
    </section>
  )
}
