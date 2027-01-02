import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import './index.css'
import { applyTheme, getTheme } from './lib/theme'
import { PracticeProvider } from './practice/session'
import { router } from './router'

applyTheme(getTheme())

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <PracticeProvider><RouterProvider router={router} /></PracticeProvider>
  </StrictMode>,
)

function hideSplash() {
  requestAnimationFrame(() => document.getElementById('splash')?.remove())
}
if (router.state.initialized) hideSplash()
else {
  const stop = router.subscribe((state) => {
    if (!state.initialized) return
    stop()
    hideSplash()
  })
}
