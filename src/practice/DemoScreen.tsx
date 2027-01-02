import { useState } from 'react'
import { ArrowRight, Check, FileClock, KeyRound, RotateCcw, ScanLine, Wallet } from 'lucide-react'
import { Button, ButtonLink } from '../components/Button'
import { fixedScenario } from '../engine/replay'
import { desktop, PROOF_URL } from '../lib/env'
import { formatNoid, type AppliedCall, type Practice, type Replay, type SavedShare } from '../pusaka'
import { PageHead, Verdict, WithPractice, pngUrl, shortAddress } from './parts'
import { asFailure, useSession } from './session'
import './demo.css'

const steps = [
  { name: 'Recover', icon: KeyRound, action: 'Recover with three cards', title: 'Your phone is gone.',
    text: 'One contact is away. Try your owner card and the two remaining contact cards. Pusaka will compare three restored addresses with your saved list.' },
  { name: 'Update', icon: FileClock, action: 'Check the newer record', title: 'Your wallet is back. Is the record current?',
    text: 'You checked in after saving the first copy. Open the newer copy and compare the contract, slot, creation ID and balance with the practice snapshot.' },
  { name: 'Verify', icon: ScanLine, action: 'Read Omar’s card', title: 'Now you are Omar.',
    text: 'For the next test, use two new fixed-window deposits. Check your public QR against your own payout address and a contract address from a separate source.' },
  { name: 'Settle', icon: Wallet, action: 'Settle both deposits', title: 'One family. Two decisions.',
    text: 'Aisha cancels during review. Omar requests on the last permitted block and collects after review. Run the five calls with the pilot amounts and example blocks.' },
] as const

type Card = { share: SavedShare; image: string }
type Stage = { step: 0 | 1 } | { step: 2 | 3; card: Card } | { step: 4; payments: AppliedCall[]; fees: string }

function payments(result: Replay) {
  const applied = result.outcomes.filter(event => event.status === 'applied')
  const paid = applied.filter(event => event.paid_to !== null)
  if (result.source !== 'simulation' || applied.length !== 5 || result.remaining_micronoid !== '0'
    || paid.map(event => event.action.kind).join() !== 'cancel,collect,return_reserve') {
    throw Error('Unexpected outcome')
  }
  return paid
}

export function DemoScreen() {
  return <div className="ds enter">
    <PageHead title="Can your family still claim?">
      Try four checks with a disposable Parano1d wallet. Your device runs the contract rules. No real money moves.
    </PageHead>
    <WithPractice>{practice => <Demo practice={practice}/>}</WithPractice>
  </div>
}

function Demo({ practice }: { practice: Practice }) {
  const { busy, run, reset } = useSession()
  const [stage, setStage] = useState<Stage>({ step: 0 })
  const [error, setError] = useState(false)
  const [refused, setRefused] = useState(false)
  const { kit, first } = practice
  const scenario = fixedScenario(practice.scenario)
  const current = steps.at(stage.step)
  const Icon = current?.icon ?? Check
  const cards = kit.cards.filter(card => card.role !== 'contact-2')

  async function advance(wrongPerson = false) {
    setError(false)
    setRefused(false)
    try {
      if (stage.step < 2) {
        const result = await run({ op: 'recover', cards: cards.map(card => card.png_base64),
          expected: kit.addresses, observation: first.snapshot, copies: [stage.step ? first.current : first.previous] })
        if (result.identity_check !== 'addresses_match') throw Error('Wallet mismatch')
        if (stage.step === 0) {
          if (result.copies[0]?.check !== 'stale_or_different_terms') throw Error('Expected stale terms')
          setStage({ step: 1 })
        } else {
          if (result.copies[0]?.check !== 'matches_snapshot' || !result.matching_share) throw Error('Record mismatch')
          const initial = await run({ op: 'replay', scenario: { ...scenario, steps: [] } })
          const share = initial.shares[1]
          if (!share) throw Error('Missing deposit')
          const { png_base64 } = await run({ op: 'family_card', share })
          setStage({ step: 2, card: { share, image: png_base64 } })
        }
      } else if (stage.step === 2) {
        const { image, share } = stage.card
        const recipient = scenario.plan.beneficiaries[wrongPerson ? 0 : 1]!.recipient
        const result = await run({ op: 'read_family', image, recipient, commitment: share.record.address,
          height: scenario.plan.schedule.handover_height })
        if (wrongPerson || !result.commitment_checked || !result.recipient_matches) throw Error('Card mismatch')
        setStage({ step: 3, card: stage.card })
      } else if (stage.step === 3) {
        const result = await run({ op: 'replay', scenario })
        setStage({ step: 4, payments: payments(result), fees: result.fees_micronoid })
      }
    } catch (err) {
      if (wrongPerson && asFailure(err).code === 'invalid_input') setRefused(true)
      else setError(true)
    }
  }

  return <div className="demo">
    <ol className="demo-steps" aria-label="Demo progress">
      {steps.map(({ name }, index) => <li key={name} aria-current={index === stage.step ? 'step' : undefined}
        data-done={index < stage.step}><span>{index < stage.step ? <Check size={14} aria-label="Done"/> : index + 1}</span>{name}</li>)}
    </ol>
    <div className="demo-grid">
      <section className="demo-display" aria-label="Practice data">
        {stage.step === 0 && <>
          <h2>Three cards are available</h2>
          <div className="demo-cards">{cards.map((card, i) =>
            <div key={card.role}><img src={pngUrl(card.png_base64)} alt="" />
              <span>{['Owner', 'Contact 1', 'Contact 3'][i]}</span></div>)}</div>
          <p>Contact 2 is missing. These cards open only this practice wallet.</p>
        </>}
        {stage.step === 1 && <>
          <h2>Three addresses match</h2>
          <dl>{Object.entries(kit.addresses).map(([key, address]) =>
            <div key={key}><dt>Index {key.slice(6)}</dt><dd className="mono">{shortAddress(address)} <Check size={16}/></dd></div>)}</dl>
          <p>The old record fails the snapshot check. Using it could point your family to the wrong deposit.</p>
        </>}
        {'card' in stage && <>
          <h2>Omar’s practice card</h2>
          <img className="demo-qr" src={pngUrl(stage.card.image)} alt="Omar’s public family QR code" />
          <dl>
            <div><dt>Recipient</dt><dd className="mono">{shortAddress(scenario.plan.beneficiaries[1]!.recipient)}</dd></div>
            <div><dt>Contract</dt><dd className="mono">{shortAddress(stage.card.share.record.address)}</dd></div>
            <div><dt>Deposit</dt><dd>{formatNoid(stage.card.share.snapshot.amount_micronoid)} NOID</dd></div>
          </dl>
        </>}
        {stage.step === 4 && <>
          <h2>Where the {formatNoid(scenario.plan.deposit_micronoid)} NOID went</h2>
          <dl>{stage.payments.map((payment, index) => <div key={payment.action.kind}>
            <dt>{['Cancellation to owner', 'Omar’s payment', 'Reserve to owner'][index]}</dt>
            <dd>{formatNoid(payment.paid_micronoid)} NOID</dd></div>)}
            <div><dt>Five call fees</dt><dd>{formatNoid(stage.fees)} NOID</dd></div>
          </dl>
          <p>This simulation starts after funding. The mainnet report also includes funding fees and two earlier returns.</p>
        </>}
      </section>
      <section className="pw-card demo-controls" aria-label="Demo controls">
        <span className="pw-symbol"><Icon aria-hidden/></span>
        <div aria-live="polite" aria-atomic="true">
          <h2>{current?.title ?? 'Both deposits closed.'}</h2>
          <p>{current?.text ?? 'The canceled share returned to the owner. Omar received his payment. The reserve went back to the owner. Both contracts hold zero NOID.'}</p>
        </div>
        {stage.step === 1 && <Verdict tone="wait" title="Wallet restored. Record out of date."/>}
        {stage.step === 2 && <Verdict tone="ok" title="The newer record matches the snapshot."/>}
        {stage.step === 3 && <Verdict tone="ok" title="Omar’s address and contract match."/>}
        {refused && <Verdict tone="blocked" title="The engine rejected Aisha’s address."/>}
        {error && <Verdict tone="stop" title="The check did not pass.">Try again or start with a new practice wallet.</Verdict>}
        {current ? <>
          <Button block icon={<ArrowRight/>} loading={busy} onClick={() => advance()}>{current.action}</Button>
          {stage.step === 2 && <Button block variant="secondary" disabled={busy} onClick={() => advance(true)}>Try Aisha’s address</Button>}
        </> : <>
          {desktop ? <ButtonLink to="/node" block>Check a local node</ButtonLink>
            : <ButtonLink href={PROOF_URL} block>Compare with mainnet</ButtonLink>}
          <ButtonLink to="/claim?notice=fixed" variant="secondary" block>Try each call yourself</ButtonLink>
          <Button variant="ghost" icon={<RotateCcw/>} onClick={reset}>Start a new demo</Button>
        </>}
      </section>
    </div>
  </div>
}
