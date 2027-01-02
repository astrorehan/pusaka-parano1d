import { useEffect, type ReactNode } from 'react'
import { Ban, Check, CircleAlert, RotateCcw } from 'lucide-react'
import { Button } from '../components/Button'
import { CopyButton } from '../components/CopyButton'
import { Logo } from '../components/Logo'
import type { Practice, PusakaError } from '../pusaka'
import { usePractice } from './session'

export const PEOPLE = [
  { name: 'Aisha', color: 'var(--heir-1)' },
  { name: 'Omar', color: 'var(--heir-2)' },
] as const

export const pngUrl = (base64: string) => `data:image/png;base64,${base64}`

export function shortAddress(address: string) {
  return address.length > 24 ? `${address.slice(0, 12)}…${address.slice(-6)}` : address
}

export const blocks = (height: number | string) =>
  (typeof height === 'string' ? BigInt(height) : height).toLocaleString('en-US')

export function saveFile(name: string, base64: string, type: string) {
  const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))
  const url = URL.createObjectURL(new Blob([bytes], { type }))
  const link = document.createElement('a')
  link.href = url
  link.download = name
  document.body.append(link)
  link.click()
  link.remove()
  window.setTimeout(() => URL.revokeObjectURL(url), 1_000)
}

const MAX_IMAGE = 8 * 1024 * 1024

export async function readImage(file: File): Promise<string> {
  if (!/^image\/(png|jpeg)$/.test(file.type)) throw { code: 'invalid_image', message: 'Choose a PNG or JPEG picture.' } satisfies PusakaError
  if (file.size > MAX_IMAGE) throw { code: 'invalid_image', message: 'Choose a picture under 8 MB.' } satisfies PusakaError
  const url = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () => reject({ code: 'invalid_image', message: 'This picture could not be read.' } satisfies PusakaError)
    reader.readAsDataURL(file)
  })
  return url.slice(url.indexOf(',') + 1)
}

export function PageHead({ title, children }: { title: string; children: ReactNode }) {
  return <header className="ds-intro"><h1>{title}</h1><p>{children}</p></header>
}

export function AddressLine({ value, label }: { value: string; label: string }) {
  return (
    <span className="pr-address">
      <span className="mono" title={value}>{shortAddress(value)}</span>
      <CopyButton value={value} label={`Copy ${label}`} size="sm" />
    </span>
  )
}

/** What the engine said. `expected` marks a refusal the exercise was looking for. */
export function Verdict({ tone, title, children, code }: {
  tone: 'ok' | 'stop' | 'blocked' | 'wait'
  title: string
  children?: ReactNode
  code?: string
}) {
  const Icon = tone === 'ok' ? Check : tone === 'blocked' ? Ban : CircleAlert
  return (
    <div className="pr-verdict rise" data-tone={tone} role="status">
      <span className="pr-verdict__icon" aria-hidden><Icon /></span>
      <div>
        <strong>{title}</strong>
        {children && <p>{children}</p>}
        {code && <code>{code}</code>}
      </div>
    </div>
  )
}

/** Loads the practice wallet, or explains why it could not load. */
export function WithPractice({ children }: { children: (practice: Practice) => ReactNode }) {
  const { practice, failure, start, round } = usePractice()
  useEffect(() => { window.scrollTo({ top: 0 }) }, [])
  if (practice) return <div className="pr-round" key={round}>{children(practice)}</div>
  return (
    <div className="pw-card pw-empty pr-loading" role="status">
      {failure ? (
        <>
          <span className="pw-symbol"><CircleAlert aria-hidden /></span>
          <h2>Practice could not start</h2>
          <p>{failure.message}</p>
          <Button icon={<RotateCcw />} onClick={start}>Try again</Button>
        </>
      ) : (
        <>
          <Logo size={64} bloom="loop" />
          <h2>Making a throwaway wallet</h2>
          <p>Your device creates new keys and four cards. Nothing leaves it.</p>
        </>
      )}
    </div>
  )
}
