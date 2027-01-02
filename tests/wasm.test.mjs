import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import init, { practice_request } from '../public/engine/pusaka.js'

const bytes = readFileSync(new URL('../public/engine/pusaka_bg.wasm', import.meta.url))
await init({ module_or_path: bytes })

function call(request) {
  const reply = JSON.parse(practice_request(JSON.stringify(request)))
  if (reply.error) throw new Error(reply.error.code)
  return reply.result
}

test('web build has no network, wallet-file or submission interface', () => {
  const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes))
  assert.ok(!imports.some(({ name }) => /fetch|socket|readFile|writeFile|spawn|XmlHttpRequest/i.test(name)))
  for (const op of ['pilot_health', 'node_health', 'node_receipt', 'walletFundObject', 'walletCallObject', 'recover_wallet']) {
    assert.throws(() => call({ op, role: 'owner' }), /invalid_format/)
  }
})

test('Wasm exercises wallet loss, sealed copies, family terms and both settlements', () => {
  const { kit, first, second, scenario } = call({ op: 'practice' })
  const cards = kit.cards.filter(c => c.role !== 'contact-2').map(c => c.png_base64)
  assert.equal(cards.length, 3)
  assert.ok(Buffer.from(kit.sheet_pdf_base64, 'base64').subarray(0, 5).equals(Buffer.from('%PDF-')))
  const request = { op: 'recover', cards, expected: kit.addresses,
    observation: first.snapshot, copies: [first.previous, first.current] }
  const result = call(request)
  assert.equal(result.identity_check, 'addresses_match')
  assert.deepEqual(result.copies.map(c => c.check), ['stale_or_different_terms', 'matches_snapshot'])
  assert.throws(() => call({ ...request, cards: cards.slice(0, 2) }), /missing_cards/)
  const family = { op: 'read_family', image: second.family_png_base64, height: '240250',
    recipient: scenario.plan.beneficiaries[1].recipient, commitment: second.snapshot.address }
  const recipient = call(family)
  assert.equal(recipient.recipient_matches, true)
  assert.deepEqual(recipient.share.snapshot, second.snapshot)
  assert.throws(() => call({ ...family, recipient: scenario.plan.beneficiaries[0].recipient }), /invalid_input/)
  const replay = call({ op: 'replay', scenario })
  assert.equal(replay.source, 'simulation')
  assert.equal(replay.outcomes.filter(o => o.status === 'applied').length, 6)
  assert.deepEqual(replay.shares, [null, null])
  assert.equal(replay.fees_micronoid, '60000')
  assert.equal(replay.paid_micronoid, '99940000')
  const secondSession = call({ op: 'issue' })
  assert.ok(secondSession.kit_id !== kit.kit_id && secondSession.addresses.index_0 !== kit.addresses.index_0)
})
