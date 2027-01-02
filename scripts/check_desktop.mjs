// Exercise only a fresh release build with its own isolated WebView2 profile.
// Pass --nodes to check both read-only profiles. Pass --card CASE_FOLDER to
// compare an existing, funded family card without printing receipt data.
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
      await page.locator('input[type=file]').setInputFiles(join(folder, 'family-funded.png'))
      await page.getByLabel('Payout address you expect').fill(initial.terms.recipient)
      await page.getByLabel('Contract address').fill(initial.address)
      for (const role of ['family', 'owner']) {
        await page.locator('select').selectOption(role)
        await click('Compare')
        await text('This deposit is on the chain now')
        console.log('Live card and ' + role + ' node agree.')
      }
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
