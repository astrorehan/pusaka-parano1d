import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import { Link, Outlet, ScrollRestoration, useLocation, useMatches } from 'react-router-dom'
import {
  ArrowUpRight, Check, ChevronRight, CreditCard, Download, FileCheck2, HandCoins, House, Menu, Moon, PanelLeftClose,
  PanelLeftOpen, PlayCircle, QrCode, RotateCcw, Server, Sun, X,
} from 'lucide-react'
import { Button } from '../components/Button'
import { Logo } from '../components/Logo'
import { useMedia } from '../components/useMedia'
import { DOWNLOADS_URL, PROOF_URL, desktop as desktopApp } from '../lib/env'
import { useTheme } from '../lib/useTheme'
import { useSession, type Drill } from '../practice/session'
import './workspace-theme.css'
import './workspace-layout.css'
import './workspace.css'
import '../practice/claim.css'
import '../practice/practice.css'

const FOLD_KEY = 'pusaka.workspace.folded'
const NAVIGATION: { path: string; title: string; short: string; icon: typeof House; drill?: Drill }[] = [
  { path: '/start', title: 'Practice', short: 'Practice', icon: House },
  { path: '/recover', title: 'Recover a wallet', short: 'Recover', icon: CreditCard, drill: 'recover' },
  { path: '/family', title: 'Check a family card', short: 'Family', icon: QrCode, drill: 'family' },
  { path: '/claim', title: 'Rehearse a claim', short: 'Claim', icon: HandCoins, drill: 'claim' },
  { path: '/node', title: 'Local node', short: 'Node', icon: Server },
]

function folding() {
  try { return localStorage.getItem(FOLD_KEY) === '1' } catch { return false }
}

function Links({ dock = false, onNavigate }: { dock?: boolean; onNavigate?: () => void }) {
  const { pathname } = useLocation()
  const { done } = useSession()
  return (
    <nav className={dock ? 'pw-dock' : 'pw-nav'} aria-label={dock ? 'Quick navigation' : 'Practice'}
      style={dock ? { gridTemplateColumns: `repeat(${NAVIGATION.length}, minmax(0, 1fr))` } : undefined}>
      {NAVIGATION.map(({ path, title, short, icon: Icon, drill }) => (
        <Link key={path} to={path} className={dock ? 'pw-dock-link' : 'pw-nav-link'} title={title}
          aria-current={pathname === path ? 'page' : undefined} onClick={onNavigate}>
          <Icon aria-hidden /><span className="pw-nav-label">{dock ? short : title}</span>
          {!dock && drill && done[drill] && <span className="pr-done pw-nav-label"><Check aria-hidden /><span className="sr-only">Done</span></span>}
        </Link>
      ))}
    </nav>
  )
}

function Sidebar({ rail = false, drawer = false, wide, onToggle, onNavigate }: {
  rail?: boolean
  drawer?: boolean
  wide: boolean
  onToggle: () => void
  onNavigate?: () => void
}) {
  const { pathname } = useLocation()
  const { dark, toggle } = useTheme()
  const ToggleIcon = drawer ? X : rail ? PanelLeftOpen : PanelLeftClose
  const toggleLabel = drawer ? 'Close navigation' : !wide ? 'Open navigation' : rail ? 'Expand sidebar' : 'Collapse sidebar'
  const appearance = dark ? 'Light appearance' : 'Dark appearance'
  return (
    <div className={`pw-sidebar-body${rail ? ' pw-sidebar-body--rail' : ''}`}>
      <div className="pw-sidebar-head">
        <Link to="/start" className="pw-brand" aria-label="Pusaka practice" onClick={onNavigate}>
          <span className="pw-brand-mark"><Logo size={30} /></span><span className="pw-nav-label">Pusaka</span>
        </Link>
        <button type="button" className="pw-icon" aria-label={toggleLabel} title={toggleLabel} onClick={onToggle}><ToggleIcon aria-hidden /></button>
      </div>
      <div className="pw-sidebar-scroll">
        <Links onNavigate={onNavigate} />
        <nav aria-label="Resources" className="pw-nav">
          <div className="pw-sidebar-label">Resources</div>
          <Link to="/demo" className="pw-nav-link" title="Quick demo" aria-current={pathname === '/demo' ? 'page' : undefined} onClick={onNavigate}>
            <PlayCircle aria-hidden /><span className="pw-nav-label">Quick demo</span>
          </Link>
          {!desktopApp && <>
            <a href={PROOF_URL} className="pw-nav-link" title="Mainnet evidence"><FileCheck2 aria-hidden /><span className="pw-nav-label">Mainnet evidence</span></a>
            <a href={DOWNLOADS_URL} className="pw-nav-link" title="Downloads"><Download aria-hidden /><span className="pw-nav-label">Downloads</span></a>
          </>}
        </nav>
      </div>
      <div className="pw-sidebar-foot">
        <button type="button" className="pw-nav-link" aria-label={appearance} title={appearance} onClick={toggle}>
          {dark ? <Sun aria-hidden /> : <Moon aria-hidden />}<span className="pw-nav-label">{appearance}</span>
        </button>
        {!desktopApp && (
          <Link to="/" className="pw-nav-link" title="Pusaka home" onClick={onNavigate}>
            <ArrowUpRight aria-hidden /><span className="pw-nav-label">Pusaka home</span>
          </Link>
        )}
      </div>
    </div>
  )
}

export function Workspace() {
  const location = useLocation()
  const title = (useMatches().at(-1)?.handle as { title: string } | undefined)?.title ?? 'Practice'
  const wide = useMedia('(min-width: 1280px)')
  const { practice, busy, reset } = useSession()
  const [folded, setFolded] = useState(folding)
  const [drawerKey, setDrawerKey] = useState<string | null>(null)
  const drawer = useRef<HTMLDialogElement>(null)
  const main = useRef<HTMLElement>(null)
  const drawerId = useId()
  const rail = !wide || folded
  const open = !wide && drawerKey === location.key
  if (drawerKey !== null && !open) setDrawerKey(null)

  useLayoutEffect(() => {
    const dialog = drawer.current
    if (!dialog) return
    if (open && !dialog.open) dialog.showModal()
    if (!open && dialog.open) dialog.close()
  }, [open])
  useEffect(() => { document.title = `${title} · Pusaka` }, [title])

  function toggleSidebar() {
    if (!wide) { setDrawerKey(location.key); return }
    setFolded(!folded)
    try { localStorage.setItem(FOLD_KEY, folded ? '0' : '1') } catch { /* keep the choice for this visit */ }
  }
  const close = () => setDrawerKey(null)

  return (
    <div className={`pw-app${rail ? ' pw-app--rail' : ''}`}>
      <a className="skip-link" href="#workspace-main" onClick={(event) => {
        event.preventDefault()
        main.current?.focus({ preventScroll: true })
        main.current?.scrollIntoView()
      }}>Skip to content</a>
      <aside className="pw-sidebar"><Sidebar wide={wide} rail={rail} onToggle={toggleSidebar} /></aside>
      <div className="pw-workspace">
        <header className="pw-topbar">
          <button type="button" className="pw-icon pw-menu-trigger" aria-label="Open navigation" aria-controls={drawerId} aria-expanded={open} onClick={toggleSidebar}><Menu aria-hidden /></button>
          <Link to="/start" className="pw-mobile-brand" aria-label="Pusaka practice"><Logo size={19} /><span>Pusaka</span></Link>
          <nav className="pw-location" aria-label="Breadcrumb">
            <Link to="/start">Pusaka</Link><ChevronRight size={14} aria-hidden /><strong aria-current="page">{title}</strong>
          </nav>
          <span className="pw-testnet" title="Throwaway keys and simulated NOID. Never send money to a practice address."><i aria-hidden />{location.pathname === '/node' ? 'Read only' : 'Practice'}</span>
          {practice && location.pathname !== '/node' && <Button variant="ghost" className="pr-restart" icon={<RotateCcw />} disabled={busy} onClick={reset} aria-label="New practice wallet"><span>New wallet</span></Button>}
        </header>
        <main id="workspace-main" tabIndex={-1} ref={main}><Outlet /></main>
        <Links dock />
      </div>
      <dialog id={drawerId} ref={drawer} className="pw-nav-drawer" aria-label="Navigation"
        onCancel={(event) => { event.preventDefault(); close() }} onClick={(event) => { if (event.target === drawer.current) close() }}>
        {open && <Sidebar wide={wide} drawer onToggle={close} onNavigate={close} />}
      </dialog>
      <ScrollRestoration />
    </div>
  )
}
