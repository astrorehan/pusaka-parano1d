import { ArrowRight, QrCode } from 'lucide-react'
import { ButtonLink } from '../components/Button'
import { BASE } from '../lib/asset'
import { DOWNLOADS_URL } from '../lib/env'
import { HEIRS } from './content'
import { SplitWords } from './motion'
import { useInView } from './useInView'

const CTA_TITLE = 'Leave your family a way back.'

export function HeirBand() {
  const [ref, seen] = useInView<HTMLElement>(0.08)
  return (
    <section ref={ref} className="lp-section hb" aria-labelledby="hb-title">
      <div className={`hb-card fade-up${seen ? ' is-seen' : ''}`}>
        <div className="hb-copy">
          <h2 id="hb-title" className="hb-title">Did someone give you a family card?</h2>
          <p className="lp-sub">
            Read its QR code on your own device. Check your address, the contract and the review time.
            The card cannot move money, and you do not need a wallet.
          </p>
          <ButtonLink to="/family" size="lg" icon={<QrCode />} className="hb-btn pill-fx">Check a card</ButtonLink>
        </div>
        <div className="hb-art water-box" aria-hidden>
          <div className="hb-link glass-lite"><QrCode /> <span>Family card, public terms only</span></div>
          <div className="hb-share glass-lite">
            <span className="hb-share__who"><span className="hb-share__dot" />{HEIRS[1].name}’s share</span>
            <strong className="num">40 NOID</strong>
            <span className="hb-share__when">40-block review before payout</span>
          </div>
        </div>
      </div>
    </section>
  )
}

export function ClosingCta() {
  const [ref, seen] = useInView<HTMLElement>(0.08)
  return (
    <section ref={ref} className="cta" aria-labelledby="cta-title">
      <div className="cta__inner">
        <div className="cta__copy">
          <h2 id="cta-title" className="lp-display" aria-label={CTA_TITLE}><SplitWords text={CTA_TITLE} seen={seen} /></h2>
          <p className={`lp-sub rise-in${seen ? ' is-seen' : ''}`} style={{ animationDelay: '380ms' }}>
            Run the full practice in your browser. Get the desktop app to check your own Parano1d node.
          </p>
          <div className={`cta__btns rise-in${seen ? ' is-seen' : ''}`} style={{ animationDelay: '480ms' }}>
            <ButtonLink to="/start" size="lg" className="pill-fx btn--gold-shine">
              Start practice <span className="home-cta__dot" aria-hidden><ArrowRight /></span>
            </ButtonLink>
            <ButtonLink href={DOWNLOADS_URL} variant="secondary" size="lg" className="pill-fx">Download</ButtonLink>
          </div>
        </div>
      </div>
      <div className={`cta__art${seen ? ' is-seen' : ''}`} aria-hidden>
        <div className="cta__float">
          <span className="cta__shadow" />
          <img src={`${BASE}landing/cta-bloom.webp`} alt="" width={1156} height={1022} loading="lazy" decoding="async" />
        </div>
      </div>
    </section>
  )
}
