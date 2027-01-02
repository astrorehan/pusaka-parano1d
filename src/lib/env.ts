import { isTauri } from '@tauri-apps/api/core'

/** True inside the desktop app. Node checks only exist there. */
export const desktop = isTauri()

// Separate static pages on the website. The desktop app does not link to them.
export const PROOF_URL = '/proof/'
export const DOWNLOADS_URL = '/downloads/'
export const REPO_URL = 'https://github.com/astrorehan/pusaka-parano1d'
