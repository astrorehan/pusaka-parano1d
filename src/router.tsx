import { createHashRouter, redirect } from 'react-router-dom'
import { ButtonLink } from './components/Button'
import { desktop } from './lib/env'

// The shareable demo has its own metadata. Enter the regular practice router
// without a network redirect, so links and reloads work on any static host.
if (!desktop && /^\/demo\/(index\.html)?$/.test(location.pathname)) {
  history.replaceState(null, '', '/#/demo')
}

// Hash routes work on any static host and inside the desktop app without rewrite rules.
const FirstLoad = () => null

function Problem() {
  return (
    <div className="app-problem">
      <h1>This page did not load.</h1>
      <p>Go back to practice and try again.</p>
      <ButtonLink to="/start">Open practice</ButtonLink>
    </div>
  )
}

export const router = createHashRouter([
  {
    lazy: async () => ({ Component: (await import('./workspace/Workspace')).Workspace }),
    HydrateFallback: FirstLoad,
    ErrorBoundary: Problem,
    children: [
      { path: 'start', handle: { title: 'Practice' }, lazy: async () => ({ Component: (await import('./practice/StartScreen')).StartScreen }) },
      { path: 'demo', handle: { title: 'Quick demo' }, lazy: async () => ({ Component: (await import('./practice/DemoScreen')).DemoScreen }) },
      { path: 'recover', handle: { title: 'Recover a wallet' }, lazy: async () => ({ Component: (await import('./practice/RecoverScreen')).RecoverScreen }) },
      { path: 'family', handle: { title: 'Check a family card' }, lazy: async () => ({ Component: (await import('./practice/FamilyScreen')).FamilyScreen }) },
      { path: 'claim', handle: { title: 'Rehearse a claim' }, lazy: async () => ({ Component: (await import('./practice/ClaimScreen')).ClaimScreen }) },
      { path: 'node', handle: { title: 'Local node' }, lazy: async () => ({ Component: (await import('./practice/NodeScreen')).NodeScreen }) },
    ],
  },
  {
    lazy: async () => ({ Component: (await import('./components/AppShell')).AppShell }),
    HydrateFallback: FirstLoad,
    ErrorBoundary: Problem,
    children: [
      {
        index: true,
        loader: () => (desktop ? redirect('/start') : null),
        lazy: async () => ({ Component: (await import('./home/HomeScreen')).HomeScreen }),
      },
      { path: '*', Component: Problem },
    ],
  },
])
