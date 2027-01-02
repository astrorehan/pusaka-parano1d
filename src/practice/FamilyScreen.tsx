// A family member checks a public card on their own. They need the picture, their own address and, for a full
// check, the contract address from a second source.
import { useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import { ArrowRight, Download, ScanLine, Upload } from 'lucide-react'
import { Button } from '../components/Button'
import { formatNoid, type FamilyCheck, type Practice, type PusakaError, type Review } from '../pusaka'
import { AddressLine, PEOPLE, PageHead, Verdict, WithPractice, blocks, pngUrl, readImage, saveFile, shortAddress } from './parts'
import { asFailure, useSession } from './session'

export const STAGES: Record<Review['stage'], { title: string; text: string }> = {
  insufficient_for_fee: { title: 'Too little left', text: 'The deposit cannot cover a fee.' },
  owner_control: { title: 'The owner is in control', text: 'The handover block has not come yet. The family cannot claim.' },
  waiting_for_inactivity: { title: 'Waiting for quiet', text: 'Handover has passed. The quiet period after the last check-in is still running.' },
  can_request: { title: 'Ready for a claim', text: 'The action key can ask for the payout. The review starts then.' },
  window_expired: { title: 'The request window has closed', text: 'No claim opened in time. The action key can return the deposit to the owner.' },
  under_review: { title: 'Under review', text: 'A claim is open. The action key can still cancel it.' },
  can_collect: { title: 'Ready to collect', text: 'The review is over. The contract can pay the recipient.' },
  return_only: { title: 'Only the reserve is left', text: 'What remains goes back to the owner.' },
}

type Mode = 'practice' | 'upload'

export function FamilyScreen() {
  return (
    <div className="ds enter">
      <PageHead title="Check the card before you trust it.">
        A family card shows public terms. It cannot move money. Compare it with your own address and with the contract
        address the owner gave you another way.
      </PageHead>
      <WithPractice>{(practice) => <Family practice={practice} />}</WithPractice>
    </div>
  )
}

function Family({ practice }: { practice: Practice }) {
  const { run, busy, finish } = useSession()
  const { scenario, first, second } = practice
  const people = [first, second].map((share, i) => ({ ...PEOPLE[i]!, share, terms: scenario.plan.beneficiaries[i]! }))
  const [who, setWho] = useState(1)
  const [mode, setMode] = useState<Mode>('practice')
  const [upload, setUpload] = useState<{ name: string; image: string } | null>(null)
  const [recipient, setRecipient] = useState(people[1]!.terms.recipient)
  const [commitment, setCommitment] = useState(people[1]!.share.snapshot.address)
  const [height, setHeight] = useState('240250')
  const [check, setCheck] = useState<FamilyCheck | null>(null)
  const [refusal, setRefusal] = useState<{ error: PusakaError; test: string | null } | null>(null)
  const file = useRef<HTMLInputElement>(null)
  const person = people[who]!
  const other = people[1 - who]!
  const image = mode === 'upload' ? upload?.image : person.share.family_png_base64

  // Ignore an older decoder reply if a field or picture changed in flight.
  const revision = useRef(0)
  function clear() { setCheck(null); setRefusal(null); return ++revision.current }

  function pick(index: number) {
    const next = people[index]!
    setWho(index)
    setMode('practice')
    setRecipient(next.terms.recipient)
    setCommitment(next.share.snapshot.address)
    clear()
  }

  async function choose(files: FileList | null) {
    const picked = files?.[0]
    if (!picked) return
    const token = clear()
    setUpload(null)
    setMode('upload')
    setRecipient('')
    setCommitment('')
    try {
      const image = await readImage(picked)
      if (token === revision.current) setUpload({ name: picked.name, image })
    } catch (error) {
      if (token === revision.current) setRefusal({ error: asFailure(error), test: null })
    }
    if (file.current) file.current.value = ''
  }

  async function read(test: string | null, change: { image?: string; recipient?: string; commitment?: string } = {}) {
    const picture = change.image ?? image
    if (!picture) return
    const token = clear()
    const trusted = (change.commitment ?? commitment).trim()
    try {
      const result = await run({
        op: 'read_family', image: picture, recipient: (change.recipient ?? recipient).trim(), height: height.trim(),
        ...(trusted ? { commitment: trusted } : {}),
      })
      if (token !== revision.current) return
      setCheck(result)
      if (result.commitment_checked) finish('family')
    } catch (error) {
      if (token === revision.current) setRefusal({ error: asFailure(error), test })
    }
  }

  const heightValid = /^[1-9]\d{0,19}$/.test(height.trim()) && BigInt(height) <= 18_446_744_073_709_551_615n

  return (
    <div className="sim-layout">
      <section className="sim-stage" aria-label="Family card">
        <div className="fm-tabs" role="group" aria-label="Choose a card">
          {people.map((p, i) => (
            <button key={p.name} type="button" aria-pressed={mode === 'practice' && who === i} disabled={busy} onClick={() => pick(i)}>{p.name}’s card</button>
          ))}
          <button type="button" aria-pressed={mode === 'upload'} disabled={busy} onClick={() => file.current?.click()}><Upload size={15} aria-hidden /> Use a picture</button>
          <input ref={file} className="sr-only" type="file" accept="image/png,image/jpeg" tabIndex={-1} aria-label="Family card picture"
            onChange={(event) => void choose(event.target.files)} />
        </div>

        <div className="fm-card" data-busy={busy || undefined}>
          <div className="fm-card__qr">
            {mode === 'practice' ? <img src={pngUrl(person.share.family_png_base64)} alt={`${person.name}’s family QR code`} /> : <p className="fm-upload"><Upload aria-hidden /><strong>{upload?.name}</strong><span>Read on this device only</span></p>}
            <span className="fm-scan" aria-hidden />
          </div>
          <div className="fm-card__text">
            <p className="fm-kicker">Family card</p>
            <h2>{mode === 'upload' ? 'Your picture' : `For ${person.name}`}</h2>
            <p>{mode === 'upload' ? 'Type your address and the trusted contract address. Get both from somewhere other than this card.' : 'Public terms only. It holds no key and cannot start a claim.'}</p>
            {mode === 'practice' && (
              <Button variant="secondary" icon={<Download />} onClick={() => saveFile(`pusaka-practice-${person.name.toLowerCase()}.png`, person.share.family_png_base64, 'image/png')}>Save card</Button>
            )}
          </div>
        </div>
        <p className="sim-scale">Save the card, then open it with “Use a picture” on another device. That is a true second check.</p>
      </section>

      <aside className="sim-panel" aria-label="Check details">
        <form className="sim-card pr-form" onSubmit={(event) => { event.preventDefault(); void read(null) }}>
          <h2>What you already know</h2>
          <p className="sim-hint">{mode === 'practice' ? 'Practice filled these in. Normally they come from you and a separate message.' : 'Do not copy these from the card.'}</p>
          <label>Your payout address
            <input className="mono" value={recipient} spellCheck={false} autoComplete="off" required onChange={(e) => { setRecipient(e.target.value); clear() }} />
          </label>
          <label>Contract address <small>from the owner</small>
            <input className="mono" value={commitment} spellCheck={false} autoComplete="off" placeholder="Optional, but safer" onChange={(e) => { setCommitment(e.target.value); clear() }} />
          </label>
          <label>At block
            <input className="num" value={height} inputMode="numeric" autoComplete="off" required aria-invalid={!heightValid}
              onChange={(e) => { setHeight(e.target.value.replace(/[,\s]/g, '')); clear() }} />
          </label>
          <Button type="submit" block icon={<ScanLine />} loading={busy} disabled={!image || !recipient.trim() || !heightValid}>Check this card</Button>
        </form>

        {mode === 'practice' && (
          <div className="sim-card">
            <h2>Try to fool it</h2>
            <div className="pr-choices">
              <button type="button" disabled={busy} onClick={() => read('The card names a different person.', { recipient: other.terms.recipient })}>Use the wrong person</button>
              <button type="button" disabled={busy} onClick={() => read('The card belongs to another contract.', { commitment: other.share.snapshot.address })}>Use the wrong contract</button>
              <button type="button" disabled={busy} onClick={() => read('This card is not a family card.', { image: card(practice) })}>Scan a recovery card</button>
            </div>
          </div>
        )}
      </aside>

      <section className="sim-log pr-results" aria-label="Check result">
        {refusal && (
          <Verdict tone={refusal.test ? 'blocked' : 'stop'} title={refusal.test ?? 'This card did not pass'} code={refusal.error.code}>
            {refusal.error.message}{refusal.test ? '' : ' Do not act on it. Ask the owner again.'}
          </Verdict>
        )}
        {check && <FamilyResult check={check} />}
        {!check && !refusal && (
          <div className="pw-card pr-next">
            <span className="pw-symbol"><ScanLine aria-hidden /></span>
            <div><h2>No check yet</h2><p className="pw-fine">Press “Check this card”. Pusaka rebuilds the whole contract from the QR code.</p></div>
          </div>
        )}
      </section>
    </div>
  )
}

const card = (practice: Practice) => practice.kit.cards[1]!.png_base64

export function FamilyResult({ check }: { check: FamilyCheck }) {
  const { review, share } = check
  const stage = STAGES[review.stage]
  return (
    <div className="pw-card rise">
      <Verdict tone={check.commitment_checked ? 'ok' : 'wait'} title={check.commitment_checked ? 'The person and contract both match' : 'The person matches. The contract is not proven'}>
        {check.commitment_checked ? 'The QR code rebuilt the exact contract address you trust.' : 'Get the contract address from the owner another way, then check again.'}
      </Verdict>
      <div className="pw-card-heading"><div>
        <h2>At block <span className="num">{blocks(check.review_height)}</span>: {stage.title.toLowerCase()}</h2>
        <p>{stage.text}</p>
      </div></div>
      <dl className="pw-details">
        <div><dt>Pays only</dt><dd><AddressLine value={review.recipient} label="recipient address" /></dd></div>
        <div><dt>Who can act at this block</dt><dd>{review.authority === review.owner ? 'The owner' : <span className="fm-who">Action key <AddressLine value={review.authority} label="action address" /></span>}</dd></div>
        {review.earliest_request_height && <div><dt>First block for a claim</dt><dd className="num">{blocks(review.earliest_request_height)}</dd></div>}
        {review.last_request_height && <div><dt>Last block for a claim</dt><dd className="num">{blocks(review.last_request_height)}</dd></div>}
        {review.scheduled_collection_height && !review.collect_from_height && review.earliest_request_height && <div><dt>First payout block if claimed</dt><dd className="num">{blocks(review.scheduled_collection_height)}</dd></div>}
        {review.collect_from_height && <div><dt>First block for a payout</dt><dd className="num">{blocks(review.collect_from_height)}</dd></div>}
        <div><dt>{review.last_request_height ? 'Minimum review time' : 'Review time'}</dt><dd className="num">{share.record.terms.schedule.review_blocks} blocks</dd></div>
        <div><dt>Amount written on the card</dt><dd className="num">{formatNoid(share.snapshot.amount_micronoid)} NOID</dd></div>
        <div><dt>Contract</dt><dd><AddressLine value={share.record.address} label="contract address" /></dd></div>
      </dl>
      <p className="pw-fine">The card does not prove that money is there now. Only a synced Parano1d node can show that. Owner: <span className="mono">{shortAddress(review.owner)}</span></p>
      <Link className="pw-link" to="/claim">Next: rehearse the claim <ArrowRight size={16} aria-hidden /></Link>
    </div>
  )
}
