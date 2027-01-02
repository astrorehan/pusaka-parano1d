import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (file) => readFileSync(new URL('../' + file, import.meta.url), 'utf8')
const config = JSON.parse(read('src-tauri/tauri.conf.json'))

test('desktop and frontend use the same project version', () => {
  assert.equal(config.version, JSON.parse(read('package.json')).version)
  assert.ok(read('src-tauri/Cargo.toml').includes(`version = "${config.version}"`))
  assert.ok(read('src-tauri/engine/Cargo.toml').includes(`version = "${config.version}"`))
  assert.equal(JSON.parse(read('package-lock.json')).packages[''].version, config.version)
})

test('development uses loopback and the packaged app uses bundled files', () => {
  assert.equal(config.build.devUrl, 'http://127.0.0.1:1420')
  assert.equal(config.build.frontendDist, '../dist')
  assert.equal(config.app.withGlobalTauri, undefined)
  assert.match(config.app.security.csp, /default-src 'self'/)
  assert.doesNotMatch(config.app.security.csp, /https?:\/\/(?!ipc\.localhost\b)/)
})
