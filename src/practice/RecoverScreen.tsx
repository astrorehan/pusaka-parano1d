// Lose a wallet, then bring it back from the owner card and two contacts. Every verdict comes from the engine.
import { useState } from 'react'
import { Link } from 'react-router-dom'
import { ArrowRight, Download, FileClock, KeyRound, RefreshCw, RotateCcw, Shuffle, Smartphone } from 'lucide-react'
import { Button } from '../components/Button'
import { Swap } from '../components/Motion'
import { formatNoid, type CopyCheck, type Kit, type Practice, type PusakaError, type RecoveryReport } from '../pusaka'
import { AddressLine, PageHead, Verdict, WithPractice, blocks, pngUrl, saveFile } from './parts'
import { asFailure, useSession } from './session'

const ROLES = [
  { role: 'owner', name: 'Owner card', holder: 'Kept by you' },
  { role: 'contact-1', name: 'Contact 1', holder: 'A sister' },
  { role: 'contact-2', name: 'Contact 2', holder: 'An old friend' },
  { role: 'contact-3', name: 'Contact 3', holder: 'A lawyer' },
] as const

const PRESETS = [
  { label: 'One contact lost', lost: [2] },
  { label: 'Two contacts lost', lost: [2, 3] },
  { label: 'Owner card lost', lost: [0] },
] as const

const COPY: Record<CopyCheck, string> = {
  unchecked: 'Not checked',
  matches_snapshot: 'Current',
  stale_or_different_terms: 'Out of date',
  different_slot: 'Different deposit',
  reused_slot: 'Different deposit',
  amount_mismatch: 'Different amount',
  older_observation: 'Older than this check',
  unreadable: 'Cannot be opened',
}

const card = (kit: Kit, role: string) => kit.cards.find((c) => c.role === role)!.png_base64

export function RecoverScreen() {
  return (
    <div className="ds enter">
      <PageHead title="Lose the phone. Keep the wallet.">
        This practice wallet has four cards. The owner card and any two contacts bring it back. Choose what went
        missing, then try.
      </PageHead>
      <WithPractice>{(practice) => <Recover practice={practice} />}</WithPractice>
    </div>
  )
}

function Recover({ practice }: { practice: Practice }) {
  const { run, busy, update, finish, reset } = useSession()
  const [lost, setLost] = useState<readonly number[]>([2])
  const [report, setReport] = useState<RecoveryReport | null>(null)
  const [refusal, setRefusal] = useState<PusakaError | null>(null)
  const [newer, setNewer] = useState(false)
  const [oldKit, setOldKit] = useState<Kit | null>(null)
  const [mixed, setMixed] = useState<PusakaError | 'opened' | null>(null)
  const { kit, first, second } = practice
  const cards = ROLES.filter((_, i) => !lost.includes(i)).map(({ role }) => card(kit, role))
  const contacts = [1, 2, 3].filter((i) => !lost.includes(i)).length

  function choose(next: readonly number[]) {
    setLost(next)
    setReport(null)
    setRefusal(null)
    setMixed(null)
  }

  async function recover(withUpdate: boolean) {
    setRefusal(null)
    try {
      const result = await run({
        op: 'recover', cards, expected: kit.addresses, observation: first.snapshot,
        copies: withUpdate ? [first.previous, first.current] : [first.previous],
      })
      setReport(result)
      setNewer(withUpdate)
      if (result.identity_check === 'addresses_match') finish('recover')
    } catch (error) {
      setReport(null)
      setRefusal(asFailure(error))
    }
  }

  async function replace() {
    try {
      const next = await run({ op: 'reissue', cards, copies: [first.previous, first.current, second.current] })
      const [previous, current, other] = next.copies
      if (!previous || !current || !other) throw new Error('missing copies')
      setOldKit(kit)
      setMixed(null)
      setLost([])
      setReport(null)
      update({ ...practice, kit: next, first: { ...first, previous, current }, second: { ...second, current: other } })
    } catch (error) {
      setRefusal(asFailure(error))
    }
  }

  async function mix(old: Kit) {
    try {
      await run({ op: 'recover', cards: [card(kit, 'owner'), card(kit, 'contact-1'), card(old, 'contact-3')] })
      setMixed('opened')
    } catch (error) {
      setMixed(asFailure(error))
    }
  }

  const matched = report?.identity_check === 'addresses_match'
  const status = matched ? 'recovered' : refusal ? 'refused' : 'lost'

  return (
    <div className="sim-layout">
      <section className="sim-stage" aria-label="Recovery cards">
        <div className="sim-caption">
          <span className="sim-status swap" key={status} data-status={matched ? 'active' : 'review'}>
            {matched ? 'Wallet back' : refusal ? 'Still locked' : 'Phone lost'}
          </span>
          <p>
            <Swap k={`${status}-${oldKit?.kit_id ?? ''}`}>
              {matched ? 'The same addresses came back.'
                : refusal ? 'These cards are not enough.'
                  : oldKit ? 'You now have a new set of four cards.' : 'Tap a card to lose it or find it.'}
            </Swap>
          </p>
          <span className="sim-clock">{4 - lost.length} of 4 cards</span>
        </div>

        <ul className="rc-cards">
          {ROLES.map(({ role, name, holder }, i) => {
            const missing = lost.includes(i)
            return (
              <li key={role}>
                <button type="button" className="rc-card" aria-pressed={!missing} data-owner={i === 0 || undefined}
                  disabled={busy} onClick={() => choose(missing ? lost.filter((n) => n !== i) : [...lost, i])}>
                  <span className="rc-card__qr"><img src={pngUrl(card(kit, role))} alt="" /></span>
                  <span className="rc-card__text"><strong>{name}</strong><small>{holder}</small></span>
                  <span className="rc-card__state">{missing ? 'Lost' : 'Have it'}</span>
                </button>
              </li>
            )
          })}
        </ul>

        <div className="rc-rule" aria-label="What recovery needs">
          <span data-met={!lost.includes(0)}>Owner card</span>
          <i aria-hidden>+</i>
          <span data-met={contacts >= 2}>{Math.min(contacts, 2)} of 2 contacts</span>
        </div>
        <p className="sim-scale">Practice cards. Never use them for a wallet that holds money.</p>
      </section>

      <aside className="sim-panel" aria-label="Recovery controls">
        <div className="sim-card">
          <h2>What went missing?</h2>
          <div className="pr-choices">
            {PRESETS.map((preset) => (
              <button key={preset.label} type="button" disabled={busy}
                aria-pressed={preset.lost.length === lost.length && preset.lost.every((n) => lost.includes(n))}
                onClick={() => choose(preset.lost)}>{preset.label}</button>
            ))}
          </div>
          <div className="sim-actions">
            <Button icon={<KeyRound />} loading={busy} onClick={() => recover(false)}>Recover the wallet</Button>
          </div>
          <p className="sim-hint">Pusaka scans the cards you still have.</p>
        </div>
        <div className="sim-card">
          <h2>Keep a copy</h2>
          <p className="sim-hint">The sheet has all four practice cards. Together they open the practice wallet.</p>
          <div className="sim-actions">
            <Button variant="secondary" icon={<Download />}
              onClick={() => saveFile('pusaka-practice-cards.pdf', kit.sheet_pdf_base64, 'application/pdf')}>Save practice sheet</Button>
            <Button variant="ghost" icon={<RotateCcw />} disabled={busy} onClick={reset}>New practice wallet</Button>
          </div>
        </div>
      </aside>

      <section className="sim-log pr-results" aria-label="Recovery results">
        {refusal && (
          <Verdict tone="blocked" title="The wallet stays locked" code={refusal.code}>
            {refusal.message} This protects you too. Nobody can open the wallet without the owner card and two contacts.
          </Verdict>
        )}

        {report && (
          <>
            <div className="pw-card">
              <div className="pw-card-heading"><div>
                <h2>{matched ? 'Your wallet is back' : 'This is a different wallet'}</h2>
                <p>
                  {matched ? 'All three addresses match the list saved with this practice.' : 'The addresses do not match. Stop here.'}{' '}
                  In real life, keep that list apart from the cards.
                </p>
              </div></div>
              <dl className="pw-details">
                <div><dt>Main address</dt><dd><AddressLine value={report.addresses.index_0} label="main address" /></dd></div>
                <div><dt>Address 1</dt><dd><AddressLine value={report.addresses.index_1} label="address 1" /></dd></div>
                <div><dt>Address 20</dt><dd><AddressLine value={report.addresses.index_20} label="address 20" /></dd></div>
              </dl>
            </div>

            <div className="pw-card">
              <div className="pw-card-heading"><div>
                <h2>Is the saved contract record current?</h2>
                <p>A wallet can come back with an old record. Pusaka compares each record with the contract you expect.</p>
              </div></div>
              <ul className="rc-records">
                {report.copies.map((copy, i) => (
                  <li key={i} className="rise" data-ok={copy.check === 'matches_snapshot'}>
                    <FileClock aria-hidden />
                    <span><strong>{i === 0 ? 'First record' : 'Newer record'}</strong><small>{i === 0 ? 'Saved before the last check-in' : 'Saved after the last check-in'}</small></span>
                    <b>{COPY[copy.check]}</b>
                  </li>
                ))}
              </ul>
              {!newer && matched && (
                <Button variant="secondary" icon={<RefreshCw />} loading={busy} onClick={() => recover(true)}>Load the newer record</Button>
              )}
              {report.matching_share && (
                <p className="pw-fine">
                  The current record holds <b className="num">{formatNoid(report.matching_share.snapshot.amount_micronoid)} NOID</b> of
                  simulated money at block <span className="num">{blocks(report.matching_share.snapshot.height)}</span>.
                </p>
              )}
            </div>

            {newer && matched && (
              <div className="pw-card">
                <div className="pw-card-heading"><div>
                  <h2>Now replace the lost card</h2>
                  <p>Make four new cards for the same wallet. Destroy the old set. A full old set still opens the wallet.</p>
                </div></div>
                <Button icon={<Shuffle />} loading={busy} onClick={replace}>Make a new set</Button>
              </div>
            )}
          </>
        )}

        {oldKit && !report && !refusal && (
          <div className="pw-card">
            <div className="pw-card-heading"><div>
              <h2>New cards, same wallet</h2>
              <p>
                {oldKit.addresses.index_0 === kit.addresses.index_0
                  ? 'The main address did not change. Your saved records now open with the new cards.'
                  : 'The main address changed. Stop and start a new practice.'}{' '}
                Cards from different sets do not work together.
              </p>
            </div></div>
            {mixed === null && <Button variant="secondary" icon={<Shuffle />} loading={busy} onClick={() => mix(oldKit)}>Try one old card with the new set</Button>}
            {mixed && mixed !== 'opened' && <Verdict tone="blocked" title="The mix was refused" code={mixed.code}>{mixed.message}</Verdict>}
            {mixed === 'opened' && <Verdict tone="stop" title="The mixed cards opened a wallet">This should not happen. Stop using this build.</Verdict>}
            <Link className="pw-link" to="/family">Next: check a family card <ArrowRight size={16} aria-hidden /></Link>
          </div>
        )}

        {!report && !refusal && !oldKit && (
          <div className="pw-card pr-next">
            <span className="pw-symbol"><Smartphone aria-hidden /></span>
            <div><h2>The phone is gone</h2><p className="pw-fine">You have {cards.length} cards left. Press “Recover the wallet” to scan them.</p></div>
          </div>
        )}
      </section>
    </div>
  )
}
