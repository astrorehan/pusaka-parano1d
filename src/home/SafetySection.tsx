// What can go wrong, on one stage. Pick a case to see the event, the rule and the result. All cases share one grid
// cell, so the stage keeps its height.
import { useState, type CSSProperties } from 'react';
import { Ban, Check, Clock3, CreditCard, Fingerprint, History, KeyRound, TrendingUp, Undo2, UserX, type LucideIcon } from 'lucide-react';
import { Logo } from '../components/Logo';
import { BASE } from '../lib/asset';
import { SplitWords } from './motion';
import { useInView } from './useInView';
import './safety.css';

type Tone = 'stop' | 'ok' | 'wait';

interface Case {
  title: string;
  icon: LucideIcon;
  event: string;
  reply: string;
  card: { label: string; badge: string; tone: Tone; big?: string; unit?: string; line: string; meta: [string, string] };
}

const GROUPS: { title: string; kind: 'cheat' | 'stall'; cases: Case[] }[] = [
  {
    title: 'Someone makes a wrong move',
    kind: 'cheat',
    cases: [
      {
        title: 'Someone collects too early', icon: Clock3, event: 'Payout tried at block 240,120',
        reply: 'The review is not over. The contract rejects the call.',
        card: { label: 'Omar’s share', badge: 'Rejected', tone: 'stop', big: '20', unit: 'review blocks left', line: 'Nothing was paid.', meta: ['Review', '40 blocks'] },
      },
      {
        title: 'The payout address is swapped', icon: Fingerprint, event: 'A family card names someone else',
        reply: 'The card must match your address and the contract address you got separately.',
        card: { label: 'Family card', badge: 'Rejected', tone: 'stop', line: 'Ask the owner for the address again.', meta: ['Compare with', 'A separate note'] },
      },
      {
        title: 'One contact acts alone', icon: UserX, event: 'Contact 1 scans a card',
        reply: 'Recovery needs the owner card and two different contacts.',
        card: { label: 'Practice wallet', badge: 'Locked', tone: 'stop', big: '1', unit: 'card found', line: 'One card cannot open the wallet.', meta: ['Needs', 'Owner and 2 contacts'] },
      },
      {
        title: 'A claim starts by mistake', icon: Undo2, event: 'Payout requested at block 240,100',
        reply: 'The action key can cancel before the review ends. The owner gets the deposit back.',
        card: { label: 'Aisha’s share', badge: 'Canceled', tone: 'ok', line: 'The other share did not change.', meta: ['Cancel with', 'Action key'] },
      },
    ],
  },
  {
    title: 'Something is lost or stuck',
    kind: 'stall',
    cases: [
      {
        title: 'A contact loses a card', icon: CreditCard, event: 'Contact 2 has no card',
        reply: 'The owner card and the other two contacts still work. Then make a new set.',
        card: { label: 'Practice wallet', badge: 'Recovered', tone: 'ok', big: '3', unit: 'addresses match', line: 'The same addresses came back.', meta: ['Used', '3 of 4 cards'] },
      },
      {
        title: 'Your backup is out of date', icon: History, event: 'A file saved before the last check-in',
        reply: 'Pusaka compares it with the current terms and marks it old.',
        card: { label: 'Saved record', badge: 'Out of date', tone: 'wait', line: 'Load the newer file before you act.', meta: ['Compare with', 'Current contract'] },
      },
      {
        title: 'The action key is lost', icon: KeyRound, event: 'No one holds the action key',
        reply: 'After handover, nobody else can request, cancel or collect. The deposit stays locked.',
        card: { label: 'Omar’s share', badge: 'Locked', tone: 'stop', line: 'Test this key before you add money.', meta: ['Held by', 'Your family'] },
      },
      {
        title: 'Fees pass the limit', icon: TrendingUp, event: 'The network asks for a higher fee',
        reply: 'Each contract has a fee limit that cannot change. Calls wait until fees fall.',
        card: { label: 'Omar’s share', badge: 'Waiting', tone: 'wait', line: 'A ready payout can stay locked.', meta: ['Fee limit', 'Fixed at the start'] },
      },
    ],
  },
];

const CASES = GROUPS.flatMap((g) => g.cases.map((c) => ({ ...c, kind: g.kind })));
// Where each group's cases start in CASES.
const STARTS = GROUPS.map((_, gi) => GROUPS.slice(0, gi).reduce((n, g) => n + g.cases.length, 0));
const TITLE = 'What if something goes wrong?';

function Badge({ tone, children }: { tone: Tone; children: string }) {
  const Icon = tone === 'stop' ? Ban : tone === 'ok' ? Check : Clock3;
  return <span className="pc__badge" data-tone={tone}><Icon aria-hidden /> {children}</span>;
}

export function SafetySection() {
  const [ref, seen] = useInView<HTMLElement>(0.12);
  const [active, setActive] = useState(0);

  return (
    <section ref={ref} className="lp-section sg" aria-labelledby="sg-title">
      <header className="lp-head">
        <h2 id="sg-title" className="lp-h2" aria-label={TITLE}><SplitWords text={TITLE} seen={seen} /></h2>
        <p className={`lp-sub fade-up${seen ? ' is-seen' : ''}`} style={{ animationDelay: '300ms' }}>
          Some problems have a way out. Some do not. Pick a case to see the rule.
        </p>
      </header>

      <div className={`sg-body fade-up${seen ? ' is-seen' : ''}`} style={{ animationDelay: '380ms' }}>
        <div className="sg-pick">
          {GROUPS.map((group, gi) => (
            <div key={group.kind} className="sg-group" role="group" aria-labelledby={`sg-${group.kind}`}>
              <p id={`sg-${group.kind}`} className="sg-group__title">{group.title}</p>
              <ul className="sg-list">
                {group.cases.map((c, ci) => {
                  const i = STARTS[gi]! + ci;
                  return (
                    <li key={c.title}>
                      <button
                        type="button"
                        className="sg-case"
                        data-kind={group.kind}
                        aria-pressed={i === active}
                        aria-controls="sg-stage"
                        onClick={() => setActive(i)}
                      >
                        <span className="sg-case__mark" aria-hidden />
                        {c.title}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </div>

        <div id="sg-stage" className="sg-stage">
          <img className="sg-stage__photo" src={`${BASE}landing/paddy-scene.webp`} alt="" width={3600} height={1200} loading="lazy" decoding="async" />
          <div className="grain sg-stage__grain" aria-hidden />
          <div className="sg-scenes">
            {CASES.map((c, i) => {
              const Icon = c.icon;
              const on = seen && i === active;
              return (
                <div key={c.title} className={`sg-scene${on ? ' is-on' : ''}`} data-kind={c.kind} aria-hidden={!on} aria-live={on ? 'polite' : undefined}>
                  <p className="sg-event glass-water">
                    <span className="sg-event__icon"><Icon aria-hidden /></span>
                    <span>{c.event}</span>
                  </p>
                  <div className="pb sg-reply">
                    <div className="pb__from">
                      <span className="pb__avatar"><Logo size={16} /></span>
                      <span className="pb__name">Pusaka</span>
                    </div>
                    <p className="pb__text glass-water">{c.reply}</p>
                  </div>
                  <div className="pc glass-water sg-card" style={{ '--tilt': i % 2 ? '1.2deg' : '-1deg' } as CSSProperties}>
                    <div className="pc__top">
                      <span className="pc__label">{c.card.label}</span>
                      <Badge tone={c.card.tone}>{c.card.badge}</Badge>
                    </div>
                    {c.card.big && (
                      <p className="pc__big"><span className="num">{c.card.big}</span><span className="pc__unit">{c.card.unit}</span></p>
                    )}
                    <p className="pc__line">{c.card.line}</p>
                    <p className="pc__meta"><span>{c.card.meta[0]}</span><span className="sg-meta">{c.card.meta[1]}</span></p>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </section>
  );
}
