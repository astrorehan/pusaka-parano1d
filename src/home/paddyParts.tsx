import { useState } from 'react'
import { Check, Clock3, Hand } from 'lucide-react'
import { Logo } from '../components/Logo'

/** Pusaka's quiet reminder, like a message beside the plan. */
export function PlanBubble({ glass }: { glass: string }) {
  return (
    <div className="pb">
      <div className="pb__from">
        <span className="pb__avatar"><Logo size={16} /></span>
        <span className="pb__name">Pusaka</span>
      </div>
      <p className={`pb__text ${glass}`}>Still here? A check-in starts the quiet period again.</p>
    </div>
  )
}

/** A small working example. Nothing is sent. */
export function ScenePlanCard({ glass }: { glass: string }) {
  const [restarted, setRestarted] = useState(false)
  return (
    <div className={`pc ${glass}`}>
      <div className="pc__top">
        <span className="pc__label">Aisha’s share</span>
        <span className="pc__badge" data-tone={restarted ? 'ok' : 'wait'}>
          {restarted ? <Check aria-hidden /> : <Clock3 aria-hidden />}{restarted ? 'Restarted' : 'Waiting'}
        </span>
      </div>
      <p className="pc__big"><span className="num">{restarted ? 100 : 42}</span><span className="pc__unit">blocks left</span></p>
      <p className="pc__line">Then Aisha’s key can ask for her <b className="num">60 NOID</b> share.</p>
      <p className="pc__meta"><span>Handover block</span><span>Fixed by you</span></p>
      <div className="pc__actions">
        <button type="button" className="pc__btn pc__btn--primary" onClick={() => setRestarted(true)}>
          {restarted ? <Check aria-hidden /> : <Hand aria-hidden />} I’m still here
        </button>
      </div>
      <p className="pc__note" role="status">{restarted ? 'Quiet period restarted in this example.' : ''}</p>
    </div>
  )
}
