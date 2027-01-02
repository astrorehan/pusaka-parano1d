// Three steps in a wide frame. They advance while in view, pause on hover, and never auto-advance under reduced motion.
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { Link } from 'react-router-dom';
import { ArrowRight, Check, Clock3, Hand } from 'lucide-react';
import { BlockRing } from '../components/BlockRing';
import { useMedia } from '../components/useMedia';
import { SplitWords } from './motion';
import { useInView } from './useInView';
import { BASE } from '../lib/asset';
import { HEIRS } from './content';

const STEPS = [
  { title: 'Give each person a share', line: 'Fix their payout address, the handover block and the review time. Each share is its own deposit.' },
  { title: 'Show you’re still here', line: 'Check in before handover. The quiet period starts again. You can also take the money back.' },
  { title: 'Let your family claim', line: 'After handover, their action key asks for the payout. The contract holds it until the review ends.' },
];

const TITLE = 'From your wallet to theirs.';

function SharesUi() {
  return (
    <div className="sf-ui">
      <p className="sf-ui__head"><span>Your family</span><span className="sf-ui__muted">Example, 100 NOID</span></p>
      <ul className="sf-ui__rows">
        {HEIRS.map((h) => (
          <li key={h.name} style={{ '--c': h.color } as CSSProperties}>
            <span className="sf-ui__avatar" aria-hidden>{h.name[0]}</span>
            <span className="sf-ui__who"><b>{h.name}</b><span>Fixed payout address</span></span>
            <span className="sf-ui__pct num">{h.pct}%</span>
          </li>
        ))}
      </ul>
      <div className="sf-ui__bar" aria-hidden>
        {HEIRS.map((h) => <span key={h.name} style={{ flexGrow: h.pct, background: h.color }} />)}
      </div>
      <p className="sf-ui__foot"><Clock3 aria-hidden /> 40-block review</p>
    </div>
  );
}

function StillHereUi() {
  return (
    <div className="sf-ui sf-ui--ring">
      <p className="sf-ui__head"><span>Aisha’s share</span><span className="sf-ui__ok"><Check aria-hidden /> Checked in</span></p>
      <div className="sf-ui__ring"><BlockRing left={100} total={100} unit="quiet blocks left" /></div>
      <span className="sf-ui__btn" aria-hidden><Hand /> I’m still here</span>
    </div>
  );
}

function PaidUi() {
  return (
    <div className="sf-ui">
      <p className="sf-ui__sent"><span className="sf-ui__tick" aria-hidden><Check /></span>Paid after review</p>
      <ul className="sf-ui__rows sf-ui__rows--paid">
        {HEIRS.map((h) => (
          <li key={h.name} style={{ '--c': h.color } as CSSProperties}>
            <span className="sf-ui__avatar" aria-hidden>{h.name[0]}</span>
            <span className="sf-ui__who"><b>{h.name}</b><span>{h.pct}% share</span></span>
            <span className="sf-ui__amt num">{h.noid} NOID</span>
            <Check className="sf-ui__paid" aria-label="Received" />
          </li>
        ))}
      </ul>
      <p className="sf-ui__foot sf-ui__foot--link">Simulated amounts</p>
    </div>
  );
}

const SCREENS = [SharesUi, StillHereUi, PaidUi];

export function StepsFrame() {
  const [ref, seen] = useInView<HTMLElement>(0.08);
  const [active, setActive] = useState(0);
  const [inView, setInView] = useState(false);
  const [paused, setPaused] = useState(false);
  const still = useMedia('(prefers-reduced-motion: reduce)');
  const section = useRef<HTMLElement | null>(null);

  // Auto-advance only while the frame is on screen.
  useEffect(() => {
    const el = section.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => setInView(!!e?.isIntersecting), { threshold: 0.35 });
    io.observe(el);
    return () => io.disconnect();
  }, []);
  const playing = seen && inView && !paused && !still;
  const words = TITLE.split(' ').length;

  return (
    <section
      ref={(node) => { ref.current = node; section.current = node; }}
      className="lp-section sf"
      aria-labelledby="sf-title"
      onPointerEnter={(e) => { if (e.pointerType === 'mouse') setPaused(true); }}
      onPointerLeave={() => setPaused(false)}
    >
      <header className="lp-head">
        <h2 id="sf-title" className="lp-h2" aria-label={TITLE}>
          <SplitWords text={TITLE} seen={seen} />
        </h2>
      </header>

      <div className={`sf-frame fade-up${seen ? ' is-seen' : ''}`} style={{ animationDelay: `${words * 60 + 120}ms` }}>
        <img className="sf-frame__photo" src={`${BASE}landing/steps-frame.webp`} alt="" width={1920} height={1080} loading="lazy" decoding="async" />
        <div className="grain sf-frame__grain" aria-hidden />
        <div className="sf-frame__stack" aria-live="polite">
          {SCREENS.map((Screen, i) => (
            <div key={i} className={`sf-frame__screen glass-float${i === active ? ' is-on' : ''}`} aria-hidden={i !== active}>
              <Screen />
            </div>
          ))}
        </div>
        <span className="sf-frame__tag">Step {active + 1} of 3</span>
      </div>

      <ol className="sf-steps" aria-label="The three steps">
        {STEPS.map((s, i) => (
          <li key={s.title} className={`rise-in${seen ? ' is-seen' : ''}`} style={{ animationDelay: `${words * 60 + 260 + i * 110}ms` }}>
            <button
              type="button"
              className="sf-step"
              aria-current={i === active ? 'step' : undefined}
              onClick={() => setActive(i)}
            >
              <span className="sf-step__num" aria-hidden>{i + 1}</span>
              <span className="sf-step__text">
                <span className="sf-step__title">{s.title}</span>
                <span className="sf-step__line">{s.line}</span>
              </span>
              <span className="sf-step__track" aria-hidden>
                {i === active && (
                  <span
                    key={`${active}`}
                    className="sf-step__fill"
                    data-playing={playing || undefined}
                    data-still={still || undefined}
                    onAnimationEnd={() => setActive((a) => (a + 1) % STEPS.length)}
                  />
                )}
              </span>
            </button>
          </li>
        ))}
      </ol>

      <p className="sf-more">
        <Link to="/claim" className="home-arrowlink">Rehearse these steps <ArrowRight aria-hidden /></Link>
      </p>
    </section>
  );
}
