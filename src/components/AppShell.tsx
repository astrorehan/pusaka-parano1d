import { useId, useLayoutEffect, useRef, useState } from 'react';
import { Link, NavLink, Outlet, ScrollRestoration, useLocation } from 'react-router-dom';
import { ExternalLink, Menu, Moon, Sun, X } from 'lucide-react';
import { Logo } from './Logo';
import { Popover } from './Popover';
import { Scrollbar } from './Scrollbar';
import { ButtonLink } from './Button';
import { usePillFx } from './pillFx';
import { DOWNLOADS_URL, PROOF_URL, REPO_URL } from '../lib/env';
import { useTheme } from '../lib/useTheme';
import './shell.css';

function PhoneMenu({ dark, onToggleTheme }: { dark: boolean; onToggleTheme: () => void }) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const id = useId();

  return (
    <div className="phone-menu">
      <button ref={trigger} type="button" className="icon-btn" aria-expanded={open} aria-controls={id}
        aria-label={open ? 'Close menu' : 'Open menu'} onClick={() => setOpen(!open)}>
        <span className="icon-swap" data-on={!open || undefined} aria-hidden><Menu /></span>
        <span className="icon-swap" data-on={open || undefined} aria-hidden><X /></span>
      </button>
      <Popover id={id} open={open} onClose={() => setOpen(false)} anchorRef={trigger} align="end" label="Menu" className="phone-menu__panel">
        <nav aria-label="Main">
          <ul className="menu-list">
            <li><NavLink to="/recover" className="menu-item">Recover a wallet</NavLink></li>
            <li><NavLink to="/family" className="menu-item">Check a family card</NavLink></li>
            <li><NavLink to="/claim" className="menu-item">Rehearse a claim</NavLink></li>
            <li><a href={PROOF_URL} className="menu-item">Mainnet evidence</a></li>
            <li><a href={DOWNLOADS_URL} className="menu-item">Downloads</a></li>
            <li><a href={REPO_URL} target="_blank" rel="noreferrer" className="menu-item">GitHub <ExternalLink aria-hidden className="menu-item__ext" /></a></li>
          </ul>
        </nav>
        <div className="menu-sep" />
        <button type="button" role="switch" aria-checked={dark} className="menu-item menu-item--switch" onClick={onToggleTheme}>
          <Moon aria-hidden className="menu-item__icon" /> Dark theme
          <span className="switch" aria-hidden><span className="switch__thumb" /></span>
        </button>
      </Popover>
    </div>
  );
}

export function AppShell() {
  const location = useLocation();
  const { dark, toggle } = useTheme();
  const shellRef = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLDivElement>(null);
  const headerSlot = useRef<HTMLDivElement>(null);
  const main = useRef<HTMLElement>(null);
  const home = location.pathname === '/';
  usePillFx();

  // On the home page, dock the header seamlessly into a floating frosted pill the exact pixel it reaches top: 12px.
  useLayoutEffect(() => {
    const shell = shellRef.current;
    if (!shell) return;
    if (!home) {
      shell.removeAttribute('data-scrolled');
      return;
    }

    const sync = () => {
      const slot = headerSlot.current;
      const docked = slot ? slot.getBoundingClientRect().top <= 12 : window.scrollY > 44;
      if (docked) shell.setAttribute('data-scrolled', 'true');
      else shell.removeAttribute('data-scrolled');
    };

    sync();
    window.addEventListener('scroll', sync, { passive: true });
    window.addEventListener('resize', sync, { passive: true });

    const slot = headerSlot.current;
    const io =
      slot && 'IntersectionObserver' in window
        ? new IntersectionObserver(sync, { rootMargin: '-12px 0px 0px 0px', threshold: [0, 0.98, 1] })
        : null;
    if (slot && io) io.observe(slot);

    return () => {
      window.removeEventListener('scroll', sync);
      window.removeEventListener('resize', sync);
      io?.disconnect();
    };
  }, [home]);

  // Publish the height of everything above <main>, so a screen can fill the first view exactly.
  useLayoutEffect(() => {
    const el = top.current;
    if (!el) return;
    const set = () => document.documentElement.style.setProperty('--shell-top', `${Math.round(el.getBoundingClientRect().height)}px`);
    set();
    const ro = new ResizeObserver(set);
    ro.observe(el);
    return () => {
      ro.disconnect();
      document.documentElement.style.removeProperty('--shell-top');
    };
  }, []);

  return (
    <div ref={shellRef} className={`shell${home ? ' shell--home' : ''}`}>
      <a className="skip-link" href="#main" onClick={(event) => {
        event.preventDefault();
        main.current?.focus({ preventScroll: true });
        main.current?.scrollIntoView();
      }}>Skip to content</a>
      <div ref={top} className="shell__top">
        <div ref={headerSlot} className="header-slot">
          <header className="header">
            <div className="header__start">
              <Link to="/" className="brand" aria-label="Pusaka home">
                <Logo size={26} />
                <span className="brand__name">Pusaka</span>
              </Link>
              <span className="testnet-badge">Parano1d</span>
            </div>
            <nav className="header__links" aria-label="Main">
              <NavLink to="/recover"><span>Recover</span></NavLink>
              <NavLink to="/claim"><span>Inherit</span></NavLink>
              <a href={PROOF_URL}><span>Evidence</span></a>
              <a href={DOWNLOADS_URL}><span>Downloads</span></a>
            </nav>
            <div className="header__actions">
              <button
                type="button"
                className="icon-btn header__theme"
                onClick={toggle}
                aria-label={dark ? 'Switch to light theme' : 'Switch to dark theme'}
              >
                <span className="icon-swap" data-on={!dark || undefined} aria-hidden><Moon /></span>
                <span className="icon-swap" data-on={dark || undefined} aria-hidden><Sun /></span>
              </button>
              <PhoneMenu key={`menu-${location.key}`} dark={dark} onToggleTheme={toggle} />
              <ButtonLink to="/start" className="wallet-btn pill-fx">Start practice</ButtonLink>
            </div>
          </header>
        </div>
      </div>
      <main id="main" ref={main} className="main" tabIndex={-1}>
        <Outlet />
      </main>
      {/* A new page starts at the top; Back and Forward return to where the reader was. */}
      <ScrollRestoration />
      <Scrollbar />
    </div>
  );
}
