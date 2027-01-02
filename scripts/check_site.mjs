// Exercise the built site without a server or a wallet. Route local assets
// in memory. Set SITE_ORIGIN to repeat the same checks on a deployed site.
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { resolve, sep } from 'node:path'

const { chromium } = createRequire(import.meta.url)('playwright-core')
const dist = resolve(process.env.SITE_DIR ?? 'dist')
const config = JSON.parse(readFileSync('vercel.json', 'utf8'))
const headers = Object.fromEntries(config.headers[0].headers.map(({key,value}) => [key,value]))
const origin = process.env.SITE_ORIGIN ?? 'https://pusaka.test'
const browser = await chromium.launch({ headless: true })
const errors = new Set()
async function check(width) {
  const context = await browser.newContext({ viewport: { width, height: 880 }, reducedMotion: 'reduce', serviceWorkers: 'block' })
  const page = await context.newPage()
  page.setDefaultTimeout(12000)
  page.on('pageerror', error => errors.add(error.name + ': ' + error.message.slice(0, 90)))
  page.on('console', msg => {
    if (/content security policy|blocked by csp/i.test(msg.text())) errors.add('Content security policy violation')
  })
  await context.route('**/*', async route => {
    const req = route.request()
    const url = new URL(req.url())
    if (url.protocol === 'data:' || url.protocol === 'blob:') return route.continue()
    if (url.origin !== origin || req.method() !== 'GET' || url.search) {
      errors.add('Unexpected request to ' + url.origin)
      return route.abort()
    }
    if (process.env.SITE_ORIGIN) return route.continue()
    const file = resolve(dist, '.' + url.pathname + (url.pathname.endsWith('/') ? 'index.html' : ''))
    if (!file.startsWith(dist + sep) || !existsSync(file) || !statSync(file).isFile()) {
      return route.fulfill({status:404})
    }
    await route.fulfill({ path: file, headers, ...(file.endsWith('.wasm') ? { contentType: 'application/wasm' } : {}) })
  })
  const click = name => page.getByRole('button', { name, exact: true }).first().click()
  const seen = text => page.getByText(text, { exact: false }).first().waitFor({ state: 'visible' })
  async function size(name) {
    const extra = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
    assert.ok(extra <= 1, name + ' overflows by ' + extra)
    if (process.env.SITE_SHOTS && !process.env.SITE_ORIGIN) {
      await page.screenshot({path: resolve(process.env.SITE_SHOTS, width + '-' + name + '.png'), animations: 'disabled'})
    }
    console.log(width, name, 'OK')
  }
  async function go(path) {
    await page.goto(origin + path)
    await page.locator('h1').first().waitFor()
  }
  try {
    await go('/')
    await seen('Your NOID.')
    await size('home')
    await page.locator('.home-hero').getByRole('link', { name: /Start practice/i }).click()
    await click('Recover the wallet')
    await seen('Out of date')
    await click('Load the newer record')
    await seen('Newer record')
    await size('recovery')
    await click('Make a new set')
    await click('Try one old card with the new set')
    await seen('The mix was refused')
    await go('/#/family')
    await click('Check this card')
    await seen('The person and contract both match')
    await click('Use the wrong person')
    await seen('The card names a different person')
    await size('family')
    await go('/#/claim')
    for (const op of ['A claim is canceled','Check in','Ask for the payout','Cancel and return it']) await click(op)
    await seen('The deposit went back to the owner')
    for (const op of ['The family gets paid','Ask for the payout','Collect the payout','Return the reserve']) await click(op)
    await seen('The fixed address got the payout')
    await size('contract')
    await go('/proof/')
    const evidence = resolve(dist, 'evidence/settlements.json')
    if (existsSync(evidence)) {
      const closed = 'payout' in JSON.parse(readFileSync(evidence, 'utf8'))
      await seen(closed ? 'Settlement record' : 'Funding record')
      await seen(closed ? 'Closed' : 'Deposit confirmed')
      assert.equal(await page.locator('.rs-verified').count(), 2)
      assert.doesNotMatch(await page.locator('main').innerText(), /\bo1[a-z0-9]{45,}|\b[0-9a-f]{64}\b/i)
    }
    await size('proof')
    await go('/downloads/')
    await click('Linux')
    if (process.env.SITE_ORIGIN || existsSync(resolve(dist, 'downloads/manifest.json'))) await seen('TAR.GZ')
    await size('downloads')
    const keys = await page.evaluate(() => {
      const positions = JSON.parse(sessionStorage.getItem('react-router-scroll-positions') ?? '{}')
      if (!Object.values(positions).every(Number.isFinite)) throw Error('Unexpected saved scroll data')
      return [...Object.keys(localStorage), ...Object.keys(sessionStorage).filter(k => k !== 'react-router-scroll-positions')]
    })
    assert.deepEqual(keys.filter(k => k !== 'pusaka-theme'), [])
  } catch (error) {
    console.error('Screen',page.url(), 'errors', [...errors])
    console.error('Controls', await page.locator('button').allTextContents())
    throw error
  } finally {
    await context.close()
  }
}
try {
  for (const width of [1366,390]) await check(width)
  assert.deepEqual([...errors], [])
} finally {
  await browser.close()
}
