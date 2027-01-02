import { HandCoins, KeyRound, Landmark, ScrollText, Smartphone, type LucideIcon } from 'lucide-react'
import { Logo } from '../components/Logo'
import { SplitWords } from './motion'
import { useInView } from './useInView'
import './why-pusaka.css'

const TITLE = 'A bank has a help desk.\nYour wallet has Pusaka.'

const ROWS: { icon: LucideIcon; when: string; bank: string; seed: string; pusaka: string }[] = [
  {
    icon: Smartphone, when: 'You lose your device',
    bank: 'Your bank can check your ID and reset access.',
    seed: 'You need the original words in the right order.',
    pusaka: 'Your owner card and two of three contact cards restore the wallet.',
  },
  {
    icon: KeyRound, when: 'Someone finds a backup',
    bank: 'The bank can block the account.',
    seed: 'A complete phrase can give someone access to the wallet.',
    pusaka: 'One card cannot unlock the wallet. A complete old set still works.',
  },
  {
    icon: HandCoins, when: 'You are gone',
    bank: 'The bank may ask your family for documents.',
    seed: 'Your family needs a way to find the phrase.',
    pusaka: 'After handover, the family can request payment. They must collect it after review.',
  },
  {
    icon: ScrollText, when: 'Who decides',
    bank: 'The bank applies its account rules.',
    seed: 'Whoever holds the phrase.',
    pusaka: 'The rules you set. No company holds your keys.',
  },
]

export function WhyPusaka() {
  const [headRef, headSeen] = useInView<HTMLElement>(0.1)
  const [ref, seen] = useInView<HTMLDivElement>(0.08)
  return (
    <section className="lp-section why" aria-labelledby="why-title">
      <header ref={headRef} className="lp-head">
        <h2 id="why-title" className="lp-h2" aria-label={TITLE.replace('\n', ' ')}><SplitWords text={TITLE} seen={headSeen} /></h2>
        <p className={`lp-sub fade-up${headSeen ? ' is-seen' : ''}`} style={{ animationDelay: '420ms' }}>
          A lost phone and a family handover need different plans. Practice both before you need them.
        </p>
      </header>
      <div ref={ref} className={`why-card fade-up${seen ? ' is-seen' : ''}`}>
        <table className="why-table">
          <caption className="sr-only">How a bank, a seed phrase and Pusaka handle a loss</caption>
          <thead>
            <tr>
              <td />
              <th scope="col"><span><Landmark aria-hidden /> A bank</span></th>
              <th scope="col"><span><KeyRound aria-hidden /> A seed phrase alone</span></th>
              <th scope="col" className="why-us"><span><Logo size={20} /> Pusaka</span></th>
            </tr>
          </thead>
          <tbody>
            {ROWS.map(({ icon: Icon, when, bank, seed, pusaka }) => (
              <tr key={when}>
                <th scope="row"><span><Icon aria-hidden /> {when}</span></th>
                <td data-who="A bank">{bank}</td>
                <td data-who="A seed phrase alone">{seed}</td>
                <td data-who="Pusaka" className="why-us">{pusaka}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="why-note">
        Lose your owner card, or two of your three contacts, and the cards cannot bring the wallet back.
        The contract follows block deadlines. It cannot verify a death. Pusaka is unaudited, so start with practice.
      </p>
    </section>
  )
}
