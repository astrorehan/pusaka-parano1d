// Sets the saved theme and preloads the matching hero picture before the app loads.
try {
  const saved = localStorage.getItem('pusaka-theme')
  if (saved === 'light' || saved === 'dark') document.documentElement.dataset.theme = saved
} catch {}
if (!location.hash || location.hash === '#/') {
  const theme = document.documentElement.dataset.theme
  const dark = theme === 'dark' || (!theme && matchMedia('(prefers-color-scheme: dark)').matches)
  const poster = document.createElement('link')
  poster.rel = 'preload'
  poster.as = 'image'
  poster.fetchPriority = 'high'
  poster.href = '/hero/pusaka-sawah-v3-' + (matchMedia('(min-width: 900px)').matches ? 'wide' : 'tall') + (dark ? '-dark' : '') + '.webp'
  if (!('__TAURI_INTERNALS__' in window)) document.head.append(poster)
}
