// The view layer only needs this module. Never persist, log or send card
// images, request payloads or printable sheets to a remote service.
import { invoke, isTauri } from '@tauri-apps/api/core'

/** Canonical, unsigned decimal text for Rust u64 values. */
export type Decimal = string
export type Address = string

const maxU64 = 18_446_744_073_709_551_615n

export function toMicronoid(noid: string): Decimal {
  if (typeof noid !== 'string' || !/^(0|[1-9]\d{0,13})(\.\d{1,6})?$/.test(noid)) {
    throw new RangeError('Enter NOID with up to six decimal places.')
  }
  const [whole, fraction = ''] = noid.split('.')
  const n = BigInt(whole!) * 1_000_000n + BigInt(fraction.padEnd(6, '0'))
  if (n > maxU64) throw new RangeError('Amount exceeds the supported range.')
  return n.toString()
}

export function formatNoid(micronoid: Decimal): string {
  if (typeof micronoid !== 'string' || !/^(0|[1-9]\d{0,19})$/.test(micronoid) || BigInt(micronoid) > maxU64) {
    throw new RangeError('Expected a whole number of microNOID.')
  }
  const text = micronoid.padStart(7, '0')
  const fraction = text.slice(-6).replace(/0+$/, '')
  return text.slice(0, -6) + (fraction ? '.' + fraction : '')
}

export interface Identity { index_0: Address; index_1: Address; index_20: Address }
export interface Schedule {
  handover_height: Decimal
  idle_blocks: Decimal
  request_window_blocks?: number
  review_blocks: Decimal
  max_fee_micronoid: Decimal
}
export interface Beneficiary { recipient: Address; action_address: Address; weight: number }
export interface Plan {
  owner: Address
  schedule: Schedule
  deposit_micronoid: Decimal
  beneficiaries: Beneficiary[]
}
export interface Terms extends Omit<Beneficiary, 'weight'> { owner: Address; schedule: Schedule }
export interface PublicRecord { terms: Terms; address: Address; opening_hex: string }
export interface Snapshot {
  height: Decimal
  address: Address
  slot_index: number
  creation_id: Decimal
  amount_micronoid: Decimal
}
export interface SavedShare { record: PublicRecord; snapshot: Snapshot }
export interface Allocation {
  record: PublicRecord
  deposit_micronoid: Decimal
  payout_at_fee_cap_micronoid: Decimal
  closing_reserve_micronoid: Decimal
}
export type Action =
  | { kind: 'check_in' | 'withdraw' | 'request' | 'cancel' | 'collect' | 'return_reserve' }
  | { kind: 'owner_payment'; destination: Address; amount_micronoid: Decimal }
export interface Call {
  action: Action
  authority: Address
  height: Decimal
  fee_micronoid: Decimal
}
export interface Review {
  stage: 'insufficient_for_fee' | 'owner_control' | 'waiting_for_inactivity' | 'can_request' | 'window_expired' | 'under_review' | 'can_collect' | 'return_only'
  owner: Address
  recipient: Address
  authority: Address
  earliest_request_height: Decimal | null
  last_request_height?: Decimal
  scheduled_collection_height?: Decimal
  request_height: Decimal | null
  collect_from_height: Decimal | null
  action_key_can_return_to_owner: boolean
  reserve_micronoid: Decimal
}
export interface Transition {
  call: Call
  payout: { address: Address; amount_micronoid: Decimal } | null
  retained_micronoid: Decimal
  successor: PublicRecord | null
}
export interface Simulation {
  source: 'simulation'
  transition: Transition
  next_snapshot: Snapshot | null
}
export interface FamilyCheck {
  source: 'provided_snapshot'
  recipient_matches: true
  commitment_checked: boolean
  review_height: Decimal
  review: Review
  share: SavedShare
}
export interface Kit {
  kit_id: string
  addresses: Identity
  cards: { role: 'owner' | 'contact-1' | 'contact-2' | 'contact-3'; png_base64: string }[]
  sheet_pdf_base64: string
  copies: string[]
}
export type CopyCheck = 'unchecked' | 'matches_snapshot' | 'stale_or_different_terms' |
  'different_slot' | 'reused_slot' | 'amount_mismatch' | 'older_observation' | 'unreadable'
export type IdentityCheck = 'local_only' | 'addresses_match' | 'different_wallet'
export interface RecoveryReport {
  kit_id: string
  addresses: Identity
  identity_check: IdentityCheck
  source: 'provided_snapshot' | 'offline'
  copies: { check: CopyCheck; address: Address | null; recipient: Address | null }[]
  matching_share: SavedShare | null
}
export interface PublicInspection {
  source: 'public_terms'
  address: Address
  terms: Terms
  recipient_matches: true
  code_id: string
  request_pending: boolean
  threshold: Decimal
  earliest_request_height: Decimal | null
  last_request_height: Decimal | null
  scheduled_collection_height: Decimal | null
  collect_from_height: Decimal | null
  reserve_micronoid: Decimal
  action_key_can_cancel_during_review: true
}
export interface Health {
  source: 'local_node'
  testnet: boolean
  synced: boolean
  connected_peers: number
  height: Decimal
  tip_hash: string
  abi_version: number
  activation_height: Decimal | null
  active_at_next_block: boolean
  runtime_available: boolean
  call_fee_micronoid: Decimal
  payment_fee_micronoid: Decimal
}
export interface Inspection {
  health: Health
  address: Address
  opening_accepted: true
  finding: 'inactive' | 'not_synced' | 'runtime_unavailable' | 'no_matching_output' |
    'found' | 'slot_empty' | 'different_opening' | 'reused_slot' | 'different_amount' | 'exact_match'
  fee_cap_covers_payment_estimate: boolean
  instances: Snapshot[]
}
export interface CheckedCall {
  source: 'node_preview' | 'historical_receipt'
  health: Health
  txid: string
  transition: Transition
}
export type PilotRole = 'owner' | 'family'
export interface PilotProfile {
  health: Health
  genesis: string
  ready: boolean
  reason: string | null
  dispatchable_peers: number
  tip_unix: Decimal
}
export interface PilotBudget {
  source: 'mainnet_estimate'
  height: Decimal
  assumptions: string
  deposits_micronoid: Decimal
  estimated_wallet_needed_micronoid: Decimal
  estimated_fees_micronoid: Decimal
  within_pilot_cap: boolean
  exchange_costs_included: false
  sent: false
}
export interface Step { share: number; call: Call; expected?: Snapshot }
export interface Scenario { plan: Plan; funded_height: Decimal; steps: Step[] }
export interface PracticeShare { current: string; snapshot: Snapshot; family_png_base64: string }
export interface Practice {
  kit: Kit
  scenario: Scenario
  first: PracticeShare & { previous: string }
  second: PracticeShare
}
export interface AppliedCall extends Call {
  share: number
  paid_micronoid: Decimal
  paid_to: Address | null
  retained_micronoid: Decimal
  next_snapshot: Snapshot | null
}
export interface Replay {
  source: 'simulation'
  shares: (SavedShare | null)[]
  outcomes: ((AppliedCall & { status: 'applied' }) | { status: 'rejected'; step: Step; error: PusakaError })[]
  remaining_micronoid: Decimal
  paid_micronoid: Decimal
  fees_micronoid: Decimal
}
export interface DrillSummary {
  source: 'simulation'
  identity_check: IdentityCheck
  first_copy: CopyCheck
  replacement_copy: CopyCheck
  gross_deposits_micronoid: Decimal
  owner_returns_micronoid: Decimal
  recipient_payout_micronoid: Decimal
  call_fees_micronoid: Decimal
  events: AppliedCall[]
}
export type Request =
  | { op: 'pilot_health'; role: PilotRole }
  | { op: 'pilot_inspect'; role: PilotRole; share: SavedShare }
  | { op: 'family_card'; share: SavedShare }
  | { op: 'read_family'; image: string; recipient: Address; commitment?: Address; height: Decimal }
  | { op: 'replay'; scenario: Scenario }
  | { op: 'demo' | 'practice' | 'issue' | 'node_health' }
  | { op: 'reissue'; cards: string[]; copies?: string[] }
  | { op: 'recover'; cards: string[]; expected?: Identity; copies?: string[]; observation?: Snapshot }
  | { op: 'seal'; cards: string[]; share: SavedShare }
  | { op: 'open'; cards: string[]; copy: string }
  | { op: 'example_plan'; owner: Address }
  | { op: 'allocate'; plan: Plan }
  | { op: 'inspect'; record: PublicRecord; recipient: Address }
  | { op: 'review'; share: SavedShare; height: Decimal }
  | { op: 'simulate' | 'node_preview'; share: SavedShare; call: Call }
  | { op: 'node_inspect'; record: PublicRecord; expected?: Snapshot }
  | { op: 'node_receipt'; record: PublicRecord; action: Action; receipt_hex: string }

export interface Replies {
  pilot_health: { profile: PilotProfile; budget: PilotBudget | null }
  pilot_inspect: { inspection: Inspection; review: Review | null }
  practice: Practice
  family_card: { png_base64: string }
  read_family: FamilyCheck
  replay: Replay
  demo: DrillSummary
  issue: Kit
  reissue: Kit
  recover: RecoveryReport
  seal: { copy: string }
  open: SavedShare
  example_plan: Plan
  allocate: Allocation[]
  inspect: PublicInspection
  review: Review
  simulate: Simulation
  node_health: Health
  node_inspect: Inspection
  node_preview: CheckedCall & { source: 'node_preview' }
  node_receipt: CheckedCall & { source: 'historical_receipt' }
}

export interface PusakaError { code: string; message: string }

export async function pusaka<R extends Request>(request: R): Promise<Replies[R['op']]> {
  if (!isTauri()) {
    if (typeof Worker !== 'undefined' && typeof window !== 'undefined') {
      const { runPractice } = await import('./browser-engine')
      return runPractice(request)
    }
    throw { code: 'desktop_required', message: 'Open Pusaka in the desktop app.' } satisfies PusakaError
  }
  return invoke<Replies[R['op']]>('pusaka', { request: JSON.stringify(request) })
}
