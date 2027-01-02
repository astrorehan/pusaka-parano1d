// Three practice drills as sealed letters. The open letter is the real card; the folded paper is drawn over it only
// while it opens. Reduced motion: the letters are open from the start.
import { useId, useState, type CSSProperties } from 'react';
import { Link } from 'react-router-dom';
import { ArrowRight } from 'lucide-react';
import { Logo } from '../components/Logo';
import { BASE } from '../lib/asset';
import { useMedia } from '../components/useMedia';
import { DRILLS, KAWUNG } from './content';
import { SplitWords } from './motion';
import { useInView } from './useInView';
import './sealed-letters.css';

type Drill = (typeof DRILLS)[number];
const TITLE = 'Practice today.\nLess to guess later.';
const FROM_TILT = [-5, 2, 6];

function DrillFace({ d }: { d: Drill }) {
  return (
    <article className="fc-front sl-card">
      <div className="fc-panel">
        <div className="fc-panel__text">
          <h3 className="fc-title">{d.title}</h3>
          <p className="fc-role">{d.role}</p>
        </div>
        <img className="fc-art" src={`${BASE}landing/bloom-${d.art}.webp`} alt="" decoding="async" />
        <ul className="fc-chips" aria-label={`In this practice: ${d.title}`}>
          {d.chips.map((chip, i) => (
            <li key={chip} className="fc-chip" style={{ '--c': `var(--heir-${i + 1})` } as CSSProperties}>
              <span className="fc-chip__dot" aria-hidden />{chip}
            </li>
          ))}
        </ul>
      </div>
      <div className="fc-foot">
        <div className="fc-who">
          <span className="fc-avatars" aria-hidden>
            {d.marks.slice(0, 3).map((mark, i) => (
              <span key={mark} style={{ '--c': `var(--heir-${i + 1})` } as CSSProperties}>{mark}</span>
            ))}
          </span>
          <span className="fc-who__text"><b>{d.what}</b><span>{d.note}</span></span>
        </div>
        <Link to={d.path} className="fc-cta" aria-label={`Start: ${d.title}`}>Start <ArrowRight aria-hidden /></Link>
      </div>
    </article>
  );
}

// A wax seal's edge: a circle that has spread a little unevenly.
const SEAL_EDGE = (() => {
  const pts: string[] = [];
  for (let i = 0; i < 60; i++) {
    const a = (i / 60) * Math.PI * 2;
    const r = 29 + 1.6 * Math.sin(5 * a + 0.6) + 1.1 * Math.sin(11 * a + 2.1) + 0.6 * Math.sin(19 * a + 1.3);
    pts.push(`${(32 + r * Math.cos(a)).toFixed(2)} ${(32 + r * Math.sin(a)).toFixed(2)}`);
  }
  return `M${pts.join('L')}Z`;
})();

function Seal() {
  const id = useId();
  return (
    <span className="sl-seal__wax">
      <svg viewBox="0 0 64 64" width="64" height="64">
        <defs>
          <radialGradient id={`${id}w`} cx="36%" cy="30%" r="78%">
            <stop offset="0" stopColor="#efd79c" />
            <stop offset="0.5" stopColor="#c99d58" />
            <stop offset="1" stopColor="#8a5f2c" />
          </radialGradient>
        </defs>
        <path d={SEAL_EDGE} fill={`url(#${id}w)`} />
        <circle cx="32" cy="32" r="20.5" fill="none" stroke="rgba(255, 238, 196, 0.55)" strokeWidth="1.2" transform="translate(-0.6 -0.6)" />
        <circle cx="32" cy="32" r="20.5" fill="none" stroke="rgba(92, 60, 22, 0.5)" strokeWidth="1.2" transform="translate(0.6 0.6)" />
      </svg>
      <span className="sl-seal__mark"><Logo size={26} /></span>
    </span>
  );
}

function Letter({ d, k, still, compact }: { d: Drill; k: number; still: boolean; compact: boolean }) {
  const [tilt, setTilt] = useState(0);
  const [ref, open] = useInView<HTMLLIElement>(compact ? 0.08 : 0.25);
  const direct = still || compact;
  return (
    <li
      ref={ref}
      className={`sl fc-hover${open ? ' is-open' : ''}${still ? ' sl--still' : ''}${compact && !still ? ' sl--compact' : ''}`}
      style={{ '--tilt': `${tilt}deg`, '--k': k, '--from-tilt': `${FROM_TILT[k]}deg`, '--tint': d.tint } as CSSProperties}
      onPointerEnter={(e) => { if (e.pointerType === 'mouse') setTilt((Math.random() < 0.5 ? -1 : 1) * (1.2 + Math.random() * 1.8)); }}
    >
      <DrillFace d={d} />
      {!direct && (
        <div className="sl-fold" aria-hidden>
          <div className="sl-mid" />
          <div className="sl-flap sl-flap--bottom">
            <div className="sl-face sl-face--in" />
            <div className="sl-face sl-face--out" style={{ backgroundImage: KAWUNG }} />
          </div>
          <div className="sl-flap sl-flap--top">
            <div className="sl-face sl-face--in" />
            <div className="sl-face sl-face--out" style={{ backgroundImage: KAWUNG }} />
          </div>
          <div className="sl-seal">
            <span className="sl-seal__half sl-seal__half--l"><Seal /></span>
            <span className="sl-seal__half sl-seal__half--r"><Seal /></span>
          </div>
        </div>
      )}
    </li>
  );
}

export function SealedLetters() {
  const still = useMedia('(prefers-reduced-motion: reduce)');
  const compact = useMedia('(max-width: 1023px)');
  const [headRef, headSeen] = useInView<HTMLElement>(0.1);
  return (
    <section className="lp-section fc" aria-labelledby="fc-title">
      <header ref={headRef} className="lp-head">
        <h2 id="fc-title" className="lp-h2" aria-label={TITLE.replace('\n', ' ')}>
          <SplitWords text={TITLE} seen={headSeen} />
        </h2>
        <p className={`lp-sub fade-up${headSeen ? ' is-seen' : ''}`} style={{ animationDelay: '420ms' }}>
          Use throwaway wallets and simulated NOID. The results come from the same rules the real contract uses.
        </p>
      </header>
      <ul className="fc-grid">
        {DRILLS.map((d, k) => <Letter key={d.path} d={d} k={k} still={still} compact={compact} />)}
      </ul>
    </section>
  );
}
