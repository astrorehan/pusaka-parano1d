// Exercise only a fresh release build with its own isolated WebView2 profile.
// Pass --nodes to check both read-only profiles. Pass --card CASE_FOLDER to
// compare an existing, funded family card without printing receipt data. Add
// --during-review to check the stale first card and the live successor card.
// Once the case closes, use --closed to check all exported cards as stale.
import { createRequire } from 'node:module'
import { spawn } from 'node:child_process'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'
import { once } from 'node:events'

if (process.platform !== 'win32') throw Error('This test needs Windows and WebView2.')
const { chromium } = createRequire(import.meta.url)('playwright-core')
const directory = await mkdtemp(join(tmpdir(), 'pusaka-desktop-check-'))
const exe = resolve(process.env.PUSAKA_DESKTOP ?? 'src-tauri/target/release/pusaka-parano1d.exe')
const proc = spawn(exe, [], { windowsHide: true, stdio: 'ignore', env: { ...process.env,
  WEBVIEW2_USER_DATA_FOLDER: directory,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0 --remote-debugging-address=127.0.0.1',
} })
let browser
let step = 'start'
try {
  let port
  for (let i = 0; i < 100 && proc.exitCode === null; i++) {
    const file = await readFile(join(directory, 'EBWebView', 'DevToolsActivePort'), 'utf8').catch(() => '')
    port = Number(file.split('\n')[0])
    if (port > 0) break
    await wait(150)
  }
  if (!port) throw Error('The isolated WebView2 profile did not open.')
  browser = await chromium.connectOverCDP('http://127.0.0.1:' + port, { timeout: 10000 })
  const context = browser.contexts()[0]
  const page = context.pages()[0] ?? await context.waitForEvent('page', { timeout: 10000 })
  page.setDefaultTimeout(12000)
  step = 'practice'
  await page.waitForURL('http://tauri.localhost/#/start')
  const text = name => page.getByText(name, { exact: true }).first().waitFor()
  const click = name => page.getByRole('button', { name, exact: true }).first().click()
  await page.locator('a[href="#/recover"]:visible').first().click()
  await click('Recover the wallet')
  await text('Out of date')
  await click('Load the newer record')
  await text('Newer record')
  console.log('Desktop practice recovery passed.')
  step = 'quick demo'
  await page.locator('a[href="#/demo"]:visible').first().click()
  await click('Recover with three cards')
  await text('Wallet restored. Record out of date.')
  await click('Check the newer record')
  await click('Try Aisha’s address')
  await text('The engine rejected Aisha’s address.')
  await click('Read Omar’s card')
  await click('Settle both deposits')
  await text('Both deposits closed.')
  await text('0.1136 NOID')
  console.log('Desktop demo rejected the wrong recipient and completed both settlements.')
  if (process.argv.includes('--nodes')) {
    step = 'node inspection'
    await page.locator('a[href="#/node"]:visible').first().click()
    for (const name of ['Owner node', 'Family node']) {
      const area = page.getByRole('region', { name, exact: true })
      await area.getByRole('button', { name: 'Check node' }).click()
      await area.getByText('Ready for checks').waitFor()
      await area.getByText('Of that, fees').waitFor()
      console.log(name + ' and fee estimate passed.')
    }
    if (process.argv.includes('--card')) {
      step = 'family card'
      const folder = process.argv[process.argv.indexOf('--card') + 1]
      const { initial } = JSON.parse(await readFile(join(folder, 'pilot.json'), 'utf8'))
      const compare = async (image, commitment, role) => {
        await page.locator('input[type=file]').setInputFiles(join(folder, image))
        await page.getByText(image, { exact: true }).waitFor()
        await page.getByLabel('Payout address you expect').fill(initial.terms.recipient)
        await page.getByLabel('Contract address').fill(commitment)
        await page.locator('select').selectOption(role)
        await click('Compare')
      }
      const during = process.argv.includes('--during-review')
      const closed = process.argv.includes('--closed')
      const stale = async (image, commitment, role) => {
        await compare(image, commitment, role)
        await page.getByText(/^(This deposit has moved|Stop\. This is another deposit|The terms have changed|No match for these terms)$/).first().waitFor()
        if (await page.getByText('Confirmed contract balance').count()) throw Error('Stale balance')
      }
      const live = during
        ? JSON.parse(await readFile(join(folder, '0002-proof.json'), 'utf8')).live_at_confirmation.record
        : initial
      for (const role of ['family', 'owner']) {
        if (closed) {
          if (during) throw Error('Choose one stage.')
          const names = ['family-funded.png', 'family-review.png', 'family-reserve.png']
          for (const [i, image] of names.entries()) {
            const proof = JSON.parse(await readFile(join(folder, '000' + (i + 1) + '-proof.json'), 'utf8'))
            if (!proof.live_at_confirmation) {
              if (i === 0) throw Error('Missing funded card.')
              break
            }
            await stale(image, proof.live_at_confirmation.record.address, role)
            console.log('Historical card ' + (i + 1) + ' showed no live balance on the ' + role + ' node.')
          }
          continue
        }
        if (during) {
          await stale('family-funded.png', initial.address, role)
          console.log('Original card recognized as stale by ' + role + ' node.')
        }
        await compare(during ? 'family-review.png' : 'family-funded.png', live.address, role)
        await text('This deposit is on the chain now')
        await text('Confirmed contract balance')
        await text('Current two-output fee estimate')
        if (during) {
          await text('Under review')
          await text('First collection block')
        }
        if (initial.terms.schedule.request_window_blocks) await text('Fixed window')
        console.log('Live card and ' + role + ' node agree.')
      }
      await page.getByLabel('Payout address you expect').fill('')
      await page.getByText('This deposit is on the chain now').waitFor({ state: 'hidden' })
    }
  }
} catch (error) {
  if (step === 'family card') throw Error('The private family card check did not pass.')
  console.error('Failed during', step)
  throw error
} finally {
  await browser?.close().catch(() => {})
  if (proc.exitCode === null) {
    const exited = once(proc, 'exit')
    proc.kill()
    await exited
  }
  await rm(directory, { recursive: true, force: true, maxRetries: 8, retryDelay: 400 })
}
