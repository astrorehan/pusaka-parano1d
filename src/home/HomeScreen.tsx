import { useEffect } from 'react'
import { ArrowRight } from 'lucide-react'
import { ButtonLink } from '../components/Button'
import { PROOF_URL } from '../lib/env'
import { FlowerStage } from './FlowerStage'
import { WhyPusaka } from './WhyPusaka'
import { SealedLetters } from './SealedLetters'
import { TimeScroll } from './TimeScroll'
import { SubakPayout } from './SubakPayout'
import { StepsFrame } from './StepsFrame'
import { SafetySection } from './SafetySection'
import { ClosingCta, HeirBand } from './ClosingSections'
import { HomeFooter } from './HomeFooter'
import './home.css'
import './home-hero.css'
import './home-landing.css'
import './landing.css'
import './landing-parano1d.css'

export function HomeScreen() {
  useEffect(() => { document.title = 'Pusaka · Your NOID. Their future.' }, [])
  return (
    <div className="home home--studio">
      <section className="home-hero" aria-labelledby="home-title">
        <div className="home-hero__text enter">
          <h1 id="home-title" className="home-hero__title">Your NOID. <span>Their future.</span></h1>
          <p className="home-hero__lead">
            Get your Parano1d wallet back after a loss. Pass NOID to your family when you are gone. No bank, and no
            company holding your keys. Practice both now, with no real money.
          </p>
          <div className="home-hero__ctas">
            <ButtonLink to="/recover" size="lg" className="pill-fx btn--gold-shine">
              Start practice <span className="home-cta__dot" aria-hidden><ArrowRight /></span>
            </ButtonLink>
            <ButtonLink href={PROOF_URL} variant="secondary" size="lg" className="pill-fx">Mainnet evidence</ButtonLink>
          </div>
          <ul className="home-facts" aria-label="How it runs">
            <li>Native Parano1d contracts</li>
            <li>Runs on your device</li>
            <li>No account</li>
          </ul>
        </div>
        <div className="home-hero__scene"><FlowerStage /></div>
      </section>

      <WhyPusaka />
      <SealedLetters />
      <TimeScroll />
      <SubakPayout />
      <div className="lp-sheet">
        <StepsFrame />
        <SafetySection />
        <HeirBand />
        <ClosingCta />
        <HomeFooter />
      </div>
    </div>
  )
}
