import type { CSSProperties } from 'react'
import { Link } from 'react-router-dom'
import { ArrowRight, Check, FileCheck2, Server } from 'lucide-react'
import { ButtonLink } from '../components/Button'
import { BASE } from '../lib/asset'
import { PROOF_URL, desktop } from '../lib/env'
import { PageHead } from './parts'
import { useSession } from './session'

const DRILLS = [
  { id: 'recover', path: '/recover', art: 'equal', tint: 'var(--heir-1)', title: 'Recover a wallet', text: 'Lose a card. Use the others to get the same addresses back.' },
  { id: 'family', path: '/family', art: 'custom', tint: 'var(--heir-2)', title: 'Check a family card', text: 'Scan a QR code. See who gets paid, and try to fool the check.' },
  { id: 'claim', path: '/claim', art: 'faraid', tint: 'var(--gold)', title: 'Rehearse a claim', text: 'Move through the blocks. Ask for a payout, cancel it or collect it.' },
] as const

export function StartScreen() {
  const { done } = useSession()
  const count = DRILLS.filter((d) => done[d.id]).length
  const next = DRILLS.find((d) => !done[d.id]) ?? DRILLS[0]
  return (
    <div className="ds enter">
      <PageHead title={count === 3 ? 'You have done all three.' : 'Practice before it matters.'}>
        {count === 3
          ? 'You brought back a wallet, checked a card and finished a claim. Try it with the person you trust most.'
          : 'Try three short drills with a throwaway wallet. The contract runs on your device with simulated NOID.'}
      </PageHead>
      <div className="st-actions">
        <ButtonLink to={next.path} size="lg" icon={<ArrowRight />}>{count === 0 ? 'Start the first drill' : count === 3 ? 'Practice again' : next.title}</ButtonLink>
        <ButtonLink to="/demo" variant="secondary" size="lg">Try the quick demo</ButtonLink>
      </div>

      <ol className="st-drills">
        {DRILLS.map((d, i) => (
          <li key={d.id} className="rise" style={{ '--i': i, '--tint': d.tint } as CSSProperties}>
            <Link to={d.path} className="st-drill">
              <span className="st-drill__art"><img src={`${BASE}landing/bloom-${d.art}.webp`} alt="" /></span>
              <span className="st-drill__text">
                <strong>{d.title}</strong><span>{d.text}</span>
                <em>{done[d.id] ? <><Check size={16} aria-hidden /> Done</> : <>Open <ArrowRight size={16} aria-hidden /></>}</em>
              </span>
            </Link>
          </li>
        ))}
      </ol>

      <div className="st-row">
        <section className="pw-card" aria-labelledby="st-real">
          <h2 id="st-real">What is real here?</h2>
          <dl className="pw-details">
            <div><dt>Cards and recovery</dt><dd>Real cryptography</dd></div>
            <div><dt>Contract rules</dt><dd>Parano1d ABI 3 code</dd></div>
            <div><dt>Wallets</dt><dd>Throwaway. Never fund them</dd></div>
            <div><dt>NOID, blocks and fees</dt><dd>Simulated</dd></div>
          </dl>
          <p className="pw-fine">Practice runs on this device. Reloading the page erases it.</p>
        </section>
        <section className="pw-card" aria-labelledby="st-live">
          <span className="pw-symbol pw-symbol--accent">{desktop ? <Server aria-hidden /> : <FileCheck2 aria-hidden />}</span>
          <h2 id="st-live">{desktop ? 'Check your own node' : 'Look at the real chain'}</h2>
          <p className="pw-fine">
            {desktop
              ? 'Read the state of your local Parano1d nodes and compare a family card with the chain. This app cannot send money.'
              : 'See what was checked on Parano1d mainnet, and what was not. The practice on this site never touches the chain.'}
          </p>
          <div>{desktop ? <ButtonLink to="/node" variant="secondary">Open local node</ButtonLink> : <ButtonLink href={PROOF_URL} variant="secondary">Open mainnet evidence</ButtonLink>}</div>
        </section>
      </div>
    </div>
  )
}
