import { Check } from 'lucide-react'
import './ring.css'

const R = 100
const C = 2 * Math.PI * R

/** A countdown measured in blocks. `left` is null when there is nothing to wait for. */
export function BlockRing({ left, total, unit, tone = 'ok' }: {
  left: number | null
  total: number
  unit: string
  tone?: 'ok' | 'warn'
}) {
  const fraction = left === null ? 1 : Math.min(1, Math.max(0, left / Math.max(1, total)))
  return (
    <div className={`ring ring--${tone}`} role="img" aria-label={left === null ? unit : `${left} ${unit}`}>
      <svg className="ring__svg" viewBox="0 0 220 220" aria-hidden>
        <circle className="ring__track" cx="110" cy="110" r={R} />
        {fraction > 0 && (
          <circle className="ring__arc" cx="110" cy="110" r={R} strokeDasharray={`${C} ${C}`}
            strokeDashoffset={C * (1 - fraction)} transform="rotate(-90 110 110)" />
        )}
      </svg>
      <div className="ring__centre" aria-hidden>
        {left === null
          ? <><span className="ring__check"><Check /></span><span className="ring__unit ring__unit--strong">{unit}</span></>
          : <><span className="ring__value num">{left}</span><span className="ring__unit">{unit}</span></>}
      </div>
    </div>
  )
}
