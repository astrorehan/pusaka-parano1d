import assert from 'node:assert/strict'
import { test } from 'node:test'
import { formatNoid, pusaka, toMicronoid } from '../src/pusaka.ts'

test('keeps every microNOID without floating point rounding', () => {
  for (const [noid, micro] of [
    ['0', '0'], ['0.000001', '1'], ['39.92', '39920000'],
    ['9007199254.740993', '9007199254740993'], ['18446744073709.551615', '18446744073709551615'],
  ]) {
    assert.equal(toMicronoid(noid), micro)
    assert.equal(formatNoid(micro), noid)
  }
  for (const bad of ['', '00', '0.0000001', '1.', '+1', '1e2', '-3', '18446744073709.551616', 1.5]) {
    assert.throws(() => toMicronoid(bad), RangeError)
  }
  for (const bad of ['0.5', '00', '5e8', '-1', '18446744073709551616', 12]) {
    assert.throws(() => formatNoid(bad), RangeError)
  }
})

test('requires the desktop host and keeps a typed operation inside one JSON request', async t => {
  await assert.rejects(pusaka({ op: 'demo' }), { code: 'desktop_required' })
  t.after(() => { delete globalThis.isTauri; delete globalThis.window })
  globalThis.isTauri = true
  globalThis.window = { __TAURI_INTERNALS__: {
    invoke: async (command, args) => {
      assert.equal(command, 'pusaka')
      assert.deepEqual(JSON.parse(args.request), { op: 'node_health' })
      return { source: 'local_node' }
    },
  } }
  const result = await pusaka({ op: 'node_health' })
  assert.equal(result.source, 'local_node')
})

test('uses fixed mainnet roles and keeps a fee estimate distinct from a payment', async t => {
  t.after(() => { delete globalThis.isTauri; delete globalThis.window })
  globalThis.isTauri = true
  globalThis.window = { __TAURI_INTERNALS__: {
    invoke: async (command, args) => {
      assert.equal(command, 'pusaka')
      const request = JSON.parse(args.request)
      assert.deepEqual(Object.keys(request).sort(), ['op', 'role'])
      assert.equal(request.op, 'pilot_health')
      const ready = request.role === 'owner'
      return {
        profile: { ready },
        budget: ready ? { sent: false, estimated_fees_micronoid: '56000' } : null,
      }
    },
  } }
  const current = await pusaka({ op: 'pilot_health', role: 'owner' })
  assert.equal(current.budget.sent, false)
  assert.equal(formatNoid(current.budget.estimated_fees_micronoid), '0.056')
  assert.equal((await pusaka({ op: 'pilot_health', role: 'family' })).budget, null)
})
