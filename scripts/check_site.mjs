// Exercise the built site without a server or a wallet. Route local assets
// in memory. Set SITE_ORIGIN to repeat the same checks on a deployed site.
// SITE_BROWSER accepts chromium, firefox or webkit from playwright-core.
// SITE_WIDTHS accepts a list such as 320,390,768,1024,1366.
// Set SITE_MOTION=full to exercise the optional desktop 3D scene.
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { resolve, sep } from 'node:path'

const engine = process.env.SITE_BROWSER ?? 'chromium'
assert.ok(['chromium', 'webkit', 'firefox'].includes(engine))
const browserType = createRequire(import.meta.url)('playwright-core')[engine]
const dist = resolve(process.env.SITE_DIR ?? 'dist')
const config = JSON.parse(readFileSync('vercel.json', 'utf8'))
const headers = Object.fromEntries(config.headers[0].headers.map(({key,value}) => [key,value]))
const origin = process.env.SITE_ORIGIN ?? 'https://pusaka.test'
const widths = (process.env.SITE_WIDTHS ?? '1366,390').split(',').map(Number)
assert.ok(widths.every(w => Number.isInteger(w) && w >= 320 && w <= 3840))
const fullMotion = process.env.SITE_MOTION === 'full'
const browser = await browserType.launch({ headless: true })
const errors = new Set()
async function check(width) {
  const context = await browser.newContext({ viewport: { width, height: 880 },
    colorScheme: width < 500 ? 'dark' : 'light', reducedMotion: fullMotion ? 'no-preference' : 'reduce', serviceWorkers: 'block' })
  const page = await context.newPage()
  page.setDefaultTimeout(process.env.SITE_ORIGIN ? 30000 : 15000)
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
  async function download(name, signature) {
    const [file] = await Promise.all([page.waitForEvent('download'), click(name)])
    try {
      const data = readFileSync(await file.path())
      assert.ok(data.subarray(0, signature.length).equals(signature), 'Unexpected file format')
      return data
    } finally {
      await file.delete()
    }
  }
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
    await seen('4 contracts closed on mainnet')
    await page.locator('.flower-stage__poster img').evaluate(img => img.decode())
    if (fullMotion && width >= 768) {
      await page.locator('.flower-stage:is([data-scene="ready"],[data-scene="failed"])').waitFor({ timeout: 30000 })
      const status = await page.locator('.flower-stage').getAttribute('data-scene')
      if (status === 'ready') await page.locator('.flower-stage canvas').waitFor()
      console.log(width, status === 'ready' ? '3D scene ready' : '3D unavailable, still image available')
    }
    await size('home')
    await page.getByRole('link', { name: 'Quick demo', exact: true }).first().click()
    await seen('Three cards are available')
    assert.equal(page.url(), origin + '/#/demo')
    await size('demo')
    await click('Recover with three cards')
    await seen('Wallet restored. Record out of date.')
    await click('Check the newer record')
    await seen('The newer record matches the snapshot.')
    await click('Try Aisha’s address')
    await seen('The engine rejected Aisha’s address.')
    await click('Read Omar’s card')
    await seen('Omar’s address and contract match.')
    await click('Settle both deposits')
    await seen('Both deposits closed.')
    assert.deepEqual(await page.locator('.demo-display dd').allTextContents(),
      ['0.1768 NOID', '0.1136 NOID', '0.0542 NOID', '0.0322 NOID'])
    await size('demo-complete')
    await click('Start a new demo')
    await seen('Three cards are available')
    await go('/')
    await page.locator('.home-hero').getByRole('link', { name: /Start practice/i }).click()
    await click('Recover the wallet')
    await seen('Out of date')
    await click('Load the newer record')
    await seen('Newer record')
    await download('Save practice sheet', Buffer.from('%PDF-'))
    await size('recovery')
    await click('Make a new set')
    await click('Try one old card with the new set')
    await seen('The mix was refused')
    await go('/#/family')
    await click('Check this card')
    await seen('The person and contract both match')
    const recipient = page.getByLabel('Your payout address')
    const contract = page.getByRole('textbox', { name: 'Contract address' })
    const expected = [await recipient.inputValue(), await contract.inputValue()]
    const png = await download('Save card', Buffer.from('89504e470d0a1a0a', 'hex'))
    await click('Use the wrong person')
    await seen('The card names a different person')
    await click('Use the wrong contract')
    await seen('The card belongs to another contract')
    await click('Scan a recovery card')
    await seen('This card is not a family card')
    await page.locator('input[type=file]').setInputFiles({ name: 'example.png', mimeType: 'image/png', buffer: png })
    await seen('example.png')
    assert.deepEqual([await recipient.inputValue(), await contract.inputValue()], ['', ''])
    await recipient.fill(expected[0])
    await click('Check this card')
    await seen('The person matches. The contract is not proven')
    await contract.fill(expected[1])
    await click('Check this card')
    await seen('The person and contract both match')
    await recipient.fill('')
    await seen('No check yet')
    await size('family')
    await go('/#/claim')
    const checkTotals = async (paid, fees, total, steps) => {
      await page.locator('.sim-log li').nth(steps - 1).waitFor()
      assert.equal(await page.locator('.sim-log li[data-ok="true"]').count(), steps)
      assert.deepEqual(await page.locator('.cl-total dd').allTextContents(), ['0', paid, fees, total + ' NOID'])
    }
    await click('Run both cases')
    await checkTotals('99.94', '0.06', '100', 6)
    for (const op of ['A claim is canceled','Check in','Ask for the payout','Cancel and return it']) await click(op)
    await seen('The deposit went back to the owner')
    for (const op of ['The family gets paid','Ask for the payout','Collect the payout','Return the reserve']) await click(op)
    await seen('The fixed address got the payout')
    await size('contract')
    await click('Fixed window')
    await click('Miss the window')
    await seen('The request window has closed')
    await click('Request after the cutoff')
    await page.locator('.sim-log li').filter({ hasText: 'Refused' }).first().waitFor()
    await seen('The request window has closed')
    for (const op of ['A claim is canceled','Ask for the payout','Cancel and return it']) await click(op)
    await seen('The deposit went back to the owner')
    for (const op of ['The family gets paid','Ask for the payout','Collect the payout','Return the reserve']) await click(op)
    await seen('The fixed address got the payout')
    await size('fixed-window')
    await go('/proof/')
    const evidence = resolve(dist, 'evidence/settlements.json')
    if (existsSync(evidence)) {
      const report = JSON.parse(readFileSync(evidence, 'utf8'))
      const closed = 'payout' in report
      await seen(closed ? 'Settlement record' : 'Funding record')
      await seen(closed ? 'Closed' : 'Deposit confirmed')
      assert.equal(await page.locator('.rs-verified').count(), 2)
      if (report.prior_returns) {
        await click('Check the amounts')
        await seen('Both cases balance.')
        await seen('zero remaining NOID')
      }
      assert.doesNotMatch(await page.locator('main').innerText(), /\bo1[a-z0-9]{45,}|\b[0-9a-f]{64}\b/i)
    }
    await size('proof')
    await page.getByRole('link', { name: /Rehearse both outcomes/ }).click()
    await page.locator('button[aria-pressed=true]').filter({ hasText: 'Fixed window' }).waitFor()
    await seen('Follow a story')
    await click('Run both cases')
    await checkTotals('0.3446', '0.0322', '0.3768', 5)
    for (const value of ['0.1768', '0.1136', '0.0542']) await seen(value + ' NOID paid')
    await size('pilot-replay')
    await go('/downloads/')
    if (process.env.SITE_ORIGIN || existsSync(resolve(dist, 'downloads/manifest.json'))) {
      // A late font swap can move the platform control under the pointer.
      await page.evaluate(() => document.fonts.ready.then(() => null))
      await page.locator('.rs-actions a[download]').first().waitFor()
      await click('Linux')
      await page.locator('.rs-toggle [aria-pressed="true"]').filter({ hasText: 'Linux' }).waitFor()
      await seen('TAR.GZ')
      assert.equal(await page.locator('.rs-primary[download]').count(), 3)
      await click('Windows')
      await page.locator('.rs-toggle [aria-pressed="true"]').filter({ hasText: 'Windows' }).waitFor()
      await seen('ZIP')
      assert.equal(await page.locator('.rs-primary[download]').count(), 4)
      await page.locator('summary').first().click()
      await page.locator('details[open] code').first().waitFor()
      const version = JSON.parse(readFileSync('package.json', 'utf8')).version
      const list = JSON.parse(readFileSync('docs/releases/' + version + '.json', 'utf8'))
      const desktop = list.find(item => item.tool === 'desktop')
      assert.equal(await page.locator('details[open] code').first().innerText(), desktop.sha256)
      const link = await page.getByRole('link', { name: /checksums on GitHub/ }).getAttribute('href')
      assert.equal(link, 'https://github.com/astrorehan/pusaka-parano1d/blob/main/docs/releases/' + version + '.json')
    } else await click('Linux')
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
  for (const width of widths) await check(width)
  assert.deepEqual([...errors], [])
} finally {
  await browser.close()
}
