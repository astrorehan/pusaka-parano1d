import type { Action, Scenario, Step } from '../pusaka'

type Entry = { operation: string; fee_micronoid: string; payout_micronoid: string; retained_micronoid: string }
type Totals = { fees_micronoid: string; wallet_debit_micronoid: string; returned_to_owner_micronoid: string; paid_to_recipient_micronoid: string }
export type Report = Totals & { events: Entry[] }
export type Settlement = { cancel: Report; payout: Report; prior_returns?: Totals }

export class AmountMismatch extends Error {}

function check(ok: boolean): asserts ok {
  if (!ok) throw new AmountMismatch('The amounts do not match the contract rules.')
}

function amount(value: string) {
  check(typeof value === 'string' && /^(0|[1-9]\d{0,6})$/.test(value))
  return BigInt(value)
}

function balance(item: Totals) {
  const debit = amount(item.wallet_debit_micronoid)
  check(debit === amount(item.fees_micronoid) + amount(item.returned_to_owner_micronoid)
    + amount(item.paid_to_recipient_micronoid))
  return debit
}

// These are the observed fees in the two fixed cases. They are never a quote.
export function pilotFee(kind: Action['kind']) {
  return kind === 'collect' ? '9000' : '5800'
}

export function fixedScenario({ plan, funded_height }: Scenario): Scenario {
  const schedule = { ...plan.schedule, request_window_blocks: 48, idle_blocks: '0', review_blocks: '24' }
  const handover = Number(schedule.handover_height)
  const last = handover + schedule.request_window_blocks - 1
  const due = last + Number(schedule.review_blocks)
  const step = (share: number, kind: 'request' | 'cancel' | 'collect' | 'return_reserve', block: number): Step => ({
    share,
    call: { action: { kind }, authority: plan.beneficiaries[share - 1]!.action_address,
      height: String(block), fee_micronoid: pilotFee(kind) },
  })
  return {
    plan: { ...plan, schedule, deposit_micronoid: '376800',
      beneficiaries: plan.beneficiaries.map(b => ({ ...b, weight: 1 })) },
    funded_height,
    steps: [
      step(1, 'request', handover + 4), step(2, 'request', last),
      step(1, 'cancel', due - 1), step(2, 'collect', due + 3), step(2, 'return_reserve', due + 5),
    ],
  }
}

// Rehearse only the two fixed-window cases. Use disposable addresses and
// example heights. The public summary cannot authenticate a chain receipt.
export async function replayEvidence(report: Settlement, run: typeof import('../pusaka').pusaka) {
  const { cancel, payout, prior_returns: earlier } = report
  check(cancel.events.map(e => e.operation).join() === 'fund,request,cancel')
  check(payout.events.map(e => e.operation).join() === 'fund,request,collect,return_reserve')
  const debit = balance(cancel) + balance(payout)
  if (earlier) {
    check(earlier.paid_to_recipient_micronoid === '0' && debit === amount(earlier.returned_to_owner_micronoid))
    balance(earlier)
  }
  const deposit = cancel.events[0]!.retained_micronoid
  for (const item of [cancel, payout]) {
    const funding = item.events[0]!
    const fee = amount(funding.fee_micronoid)
    check(funding.payout_micronoid === '0' && funding.retained_micronoid === deposit)
    check(fee === 5800n && fee + amount(deposit) === amount(item.wallet_debit_micronoid))
    check(item.events.reduce((sum, e) => sum + amount(e.fee_micronoid), 0n) === amount(item.fees_micronoid))
  }

  const scenario = fixedScenario((await run({ op: 'practice' })).scenario)
  const { plan, steps } = scenario
  check(amount(plan.deposit_micronoid) === 2n * amount(deposit))
  const result = await run({ op: 'replay', scenario })
  check(result.source === 'simulation' && result.outcomes.length === steps.length)
  check(result.remaining_micronoid === '0' && result.shares.length === 2 && result.shares.every(s => s === null))
  const entries = [cancel.events.slice(1), payout.events.slice(1)]
  steps.forEach(({ share, call }, i) => {
    const entry = entries[share - 1]!.shift()
    const kind = call.action.kind
    check(entry !== undefined && kind === entry.operation && call.fee_micronoid === entry.fee_micronoid)
    const event = result.outcomes[i]!
    const recipient = kind === 'collect' ? plan.beneficiaries[share - 1]!.recipient : plan.owner
    check(event.status === 'applied' && event.share === share && event.action.kind === kind)
    check(event.paid_to === (kind === 'request' ? null : recipient))
    check(event.retained_micronoid === entry.retained_micronoid && event.paid_micronoid === entry.payout_micronoid)
  })
  check(cancel.paid_to_recipient_micronoid === '0' && cancel.returned_to_owner_micronoid === cancel.events[2]!.payout_micronoid)
  check(payout.paid_to_recipient_micronoid === payout.events[2]!.payout_micronoid
    && payout.returned_to_owner_micronoid === payout.events[3]!.payout_micronoid)
  check(amount(result.fees_micronoid) === steps.reduce((sum, s) => sum + amount(s.call.fee_micronoid), 0n))
  check(amount(result.paid_micronoid) + amount(result.fees_micronoid) === 2n * amount(deposit))
}
