import { createRoot } from 'react-dom/client'
import { useEffect, useState } from 'react'
import { ArrowRight, ArrowUpRight, BookOpen, Check, Download, FileCheck2, Fingerprint, Monitor, Moon, ShieldCheck, Sun, Terminal } from 'lucide-react'
import { Logo } from '../components/Logo'
import { useTheme } from '../lib/useTheme'
import { REPO_URL } from '../lib/env'
import { formatNoid, pusaka } from '../pusaka'
import { AmountMismatch, replayEvidence, type Report, type Settlement } from './replay'
import { version } from '../../package.json'
import '../index.css'
import './resources.css'

const guides = REPO_URL + '/blob/main/docs/'
const isProof = location.pathname.startsWith('/proof')
const platforms = ['Windows', 'Linux'] as const
const tools = {
  desktop: { title: 'Desktop app', icon: Monitor, guide: 'INTEGRATION', text: 'Run the exercises and check your local Parano1d nodes. Extract the full folder and keep the WebView2 loader beside the app.' },
  reader: { title: 'Practice reader', icon: BookOpen, guide: 'READER', text: 'Create recovery cards and rehearse both claim paths from a terminal. Use disposable wallets only.' },
  mainnet: { title: 'Mainnet pilot', icon: Terminal, guide: 'MAINNET', text: 'Review each transaction and verify the receipt with Core. This tool can spend real NOID. Limit it to a dedicated pilot wallet.' },
  vault: { title: 'Offline vault', icon: Fingerprint, guide: 'VAULT', text: 'Split access to a pilot wallet into four cards. Use a disconnected device and keep your original Core backup.' },
}
type Tool = keyof typeof tools
type Asset = { platform: typeof platforms[number]; tool: Tool; file: string; bytes: number; sha256: string }
type Funding = { deposited_micronoid: string; funding_fee_micronoid: string; wallet_debit_micronoid: string }
type EvidenceFile = { funding: Funding[] } | Settlement
const steps: Record<string, string> = { fund: 'Owner funded the contract', check_in: 'Owner checked in', request: 'Family requested payment', cancel: 'Family canceled the claim', collect: 'Recipient received the payout', return_reserve: 'Reserve returned to owner' }

function useFile<T>(path: string) {
  const [data, setData] = useState<T | null>()
  useEffect(() => {
    const controller = new AbortController()
    fetch(path, { signal: controller.signal }).then(response => {
      if (!response.ok) throw new Error()
      return response.json()
    }).then(setData).catch(() => { if (!controller.signal.aborted) setData(null) })
    return () => controller.abort()
  }, [path])
  return data
}

function Downloads() {
  const assets = useFile<Asset[]>('/downloads/manifest.json')
  const [platform, setPlatform] = useState<typeof platforms[number]>(navigator.userAgent.includes('Linux') ? 'Linux' : 'Windows')
  return <>
    <div className="rs-intro">
      <p className="rs-eyebrow">Pusaka · Downloads</p>
      <h1>Keep a copy close.</h1>
      <p>Install only the tools you need. You can start the practice session in your browser without a download.</p>
      <a className="rs-primary" href="/#/recover">Practice in this browser <ArrowRight size={18}/></a>
    </div>
    <div className="rs-section-title"><h2>Tools for your device</h2>
      <div className="rs-toggle" role="group" aria-label="Operating system">{platforms.map(p =>
        <button key={p} type="button" aria-pressed={platform === p} onClick={() => setPlatform(p)}>{p}</button>)}</div>
    </div>
    <p className="rs-note">Release {version} · 64-bit builds · Unsigned pilot. Compare the SHA-256 digest with the <a href={guides + 'releases/' + version + '.json'}>checksums on GitHub <ArrowUpRight size={14}/></a> before opening a file. Review the source before using real funds.</p>
    {assets === null && <p role="status">The download list is unavailable. Use the build instructions below.</p>}
    <div className="rs-grid">{(Object.keys(tools) as Tool[]).filter(tool => platform === 'Windows' || tool !== 'desktop').map(tool => {
      const { title, text, icon: Icon, guide } = tools[tool]
      const asset = assets?.find(t => t.platform === platform && t.tool === tool)
      return <article key={tool} className="rs-card">
        <div className="rs-row"><Icon size={25}/><span className="rs-eyebrow">{tool === 'vault' ? 'Offline only' : tool === 'mainnet' ? 'Real funds' : 'Practice'}</span></div>
        <h3>{title}</h3><p>{text}</p>
        <div className="rs-actions">
          {asset ? <a className="rs-primary" download href={'/downloads/' + asset.file}>
            <Download size={17}/> {(asset.bytes / 1048576).toFixed(1)} MB · {asset.file.endsWith('.zip') ? 'ZIP' : 'TAR.GZ'}</a>
          : assets === undefined ? 'Loading…' : <a href={REPO_URL + '#try-it-in-one-command'}>Build from source</a>}
          <a href={guides + guide + '.md'}>Guide <ArrowUpRight size={16}/></a>
        </div>
        {asset && <details><summary>SHA-256 checksum</summary><code>{asset.sha256}</code><a href={'/downloads/' + asset.file + '.sha256'} download>Save checksum</a></details>}
      </article>
    })}</div>
    <section className="rs-explain"><h2>Before you use real funds</h2>
      <p>Keep separate owner and family wallets. Back up both before sending a deposit. A card from the practice app cannot recover a Core wallet. Nobody from Pusaka needs your keys.</p>
      <a href={guides + 'SECURITY.md'}>Read the security limits <ArrowUpRight size={16}/></a>
    </section>
  </>
}

function Ledger({ name, report }: { name: string; report: Report }) {
  return <article className="rs-card">
    <div className="rs-row"><FileCheck2 size={24}/><span className="rs-verified"><Check size={16}/> Closed</span></div>
    <h3>{name}</h3>
    <ol>{report.events.map((ev, index) => <li key={index}>
      <div className="rs-row"><strong>{steps[ev.operation] ?? ev.operation}</strong>
        <span>{formatNoid(ev.fee_micronoid)} fee</span></div>
      <div className="rs-note">{formatNoid(ev.retained_micronoid)} retained · {formatNoid(ev.payout_micronoid)} paid</div>
    </li>)}</ol>
    <dl>{[
      ['Owner debit', report.wallet_debit_micronoid], ['Returned to owner', report.returned_to_owner_micronoid],
      ['Paid to recipient', report.paid_to_recipient_micronoid], ['Network fees', report.fees_micronoid],
    ].map(([label, value]) => <div key={label} className="rs-row"><dt>{label}</dt><dd>{formatNoid(value!)} NOID</dd></div>)}</dl>
  </article>
}

function CheckAmounts({ report }: { report: Settlement }) {
  const [state, setState] = useState<'idle' | 'checking' | 'match' | 'mismatch' | 'error'>('idle')
  async function check() {
    setState('checking')
    try {
      await replayEvidence(report, pusaka)
      setState('match')
    } catch (error) {
      setState(error instanceof AmountMismatch ? 'mismatch' : 'error')
    }
  }
  return <div className="rs-replay">
    <button type="button" className="rs-primary" onClick={check} disabled={state === 'checking'}>
      <FileCheck2 size={17} aria-hidden/>{state === 'checking' ? 'Checking…' : 'Check the amounts'}
    </button>
    <div className="rs-note">
      <div role="status">
        {state === 'match' && <strong>Both cases balance. The rules give the same payouts and zero remaining NOID. </strong>}
        {state === 'mismatch' && <strong>These amounts do not match the contract rules. Check the original records. </strong>}
        {state === 'error' && <strong>The local check could not run. Reload this page and try again. </strong>}
      </div>
      This browser runs both cases with practice addresses and example blocks. It cannot verify private receipts.
    </div>
  </div>
}

function Totals({ report }: { report: Settlement }) {
  const prior = report.prior_returns
  const fee = BigInt(prior?.fees_micronoid ?? 0) + BigInt(report.cancel.fees_micronoid) + BigInt(report.payout.fees_micronoid)
  const returned = BigInt(report.cancel.returned_to_owner_micronoid) + BigInt(report.payout.returned_to_owner_micronoid)
  return <div className="rs-totals">
    <dl>{[
      ['Paid to recipient', report.payout.paid_to_recipient_micronoid],
      ['Returned to owner in the last two cases', returned.toString()],
      ['Network fees across all cases', fee.toString()],
    ].map(([label,value]) => <div key={label}><dt>{label}</dt><dd>{formatNoid(value!)} <small>NOID</small></dd></div>)}</dl>
    {prior && <p className="rs-note">Two earlier deposits closed before any request entered a block.
      The owner received {formatNoid(prior.returned_to_owner_micronoid)} NOID back and used that amount for the two cases below.
      Their earlier fees of {formatNoid(prior.fees_micronoid)} NOID are part of the fee total.</p>}
    {prior && <CheckAmounts report={report}/>}
  </div>
}

function Evidence() {
  const data = useFile<EvidenceFile>('/evidence/settlements.json')
  const settled = data && 'payout' in data
  return <>
    <div className="rs-intro">
      <p className="rs-eyebrow">Parano1d mainnet · ABI 3</p>
      <h1>Where the NOID went.</h1>
      <p>{settled
        ? 'One contract returned the deposit to the owner. The other paid the fixed recipient after review. Both deposits are closed.'
        : 'The pilot uses separate owner and family wallets. Each deposit has its own contract. You can try both outcomes in practice without sending money.'}</p>
      <a className="rs-primary" href="/#/claim?notice=fixed">Rehearse both outcomes <ArrowRight size={18}/></a>
    </div>
    <section><div className="rs-section-title"><h2>{settled ? 'Settlement record' : 'Funding record'}</h2>
    {data && <a href="/evidence/settlements.json" download>Download JSON <Download size={16}/></a>}</div>
    {data === undefined ? <p role="status">Reading the report…</p> : data === null
      ? <p role="status">No settlement report is available here. See the <a href={guides + 'VERIFICATION.md'}>verification log</a>.</p>
      : 'funding' in data ? <>
        <p className="rs-note">Each deposit had at least 18 confirmations when checked. This summary covers funding only. It does not establish a payout, cancellation or current balance.</p>
        <div className="rs-grid">{data.funding.map((record, index) => <article key={index} className="rs-card">
          <div className="rs-row"><FileCheck2 size={24}/><span className="rs-verified"><Check size={16}/> Deposit confirmed</span></div>
          <h3>{index === 0 ? 'Cancellation test' : 'Payout test'}</h3>
          <dl>{[
            ['Owner debit', record.wallet_debit_micronoid], ['Contract deposit', record.deposited_micronoid],
            ['Funding fee', record.funding_fee_micronoid],
          ].map(([label, value]) => <div key={label} className="rs-row"><dt>{label}</dt><dd>{formatNoid(value!)} NOID</dd></div>)}</dl>
        </article>)}</div>
      </> : <>
        <p className="rs-note">Operator reports · All amounts in NOID. Each closing transaction had at least 18 confirmations when checked.</p>
        <Totals report={data}/>
        <div className="rs-grid"><Ledger name="Cancellation" report={data.cancel}/><Ledger name="Payout" report={data.payout}/></div>
      </>}
    </section>
    <section className="rs-explain"><ShieldCheck size={26}/><h2>How to check a result</h2>
      <p>Two synchronized Core profiles on one computer checked the receipts against the selected chain. The client compared the reviewed amounts, fees and destinations with the confirmed transactions.</p>
      <p>We omit addresses, block heights, transaction IDs and receipts from the public report. Amounts can still give clues on a public chain. Independent verification requires the original journal and a separate synchronized node.</p>
      <a href={guides + 'VERIFICATION.md'}>See the verification steps <ArrowUpRight size={16}/></a>
    </section>
  </>
}

function Resources() {
  const { dark, toggle } = useTheme()
  return <div className="rs">
    <header><a className="rs-brand" href="/"><Logo size={28}/> Pusaka</a>
      <nav aria-label="Resources"><a href={isProof ? '/downloads/' : '/proof/'}>{isProof ? 'Downloads' : 'Mainnet evidence'}</a>
        <button type="button" aria-label="Toggle dark theme" aria-pressed={dark} onClick={toggle}>{dark ? <Sun/> : <Moon/>}</button>
      </nav>
    </header>
    <main>{isProof ? <Evidence/> : <Downloads/>}</main>
    <footer><a href="/">Back to Pusaka</a><a href={REPO_URL}>Source on GitHub <ArrowUpRight size={16}/></a></footer>
  </div>
}

createRoot(document.getElementById('root')!).render(<Resources/>)
