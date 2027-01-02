// Words and example figures for the landing page. The example matches the practice plan:
// 100 NOID in two shares, a 0.01 NOID fee per call and a 0.06 NOID reserve in each share.
export const POT = '100 NOID'

export const HEIRS = [
  { name: 'Aisha', pct: 60, noid: '59.92', color: 'var(--heir-1)' },
  { name: 'Omar', pct: 40, noid: '39.92', color: 'var(--heir-2)' },
] as const

export const NIGHT_TITLE = 'A separate deposit for each person.'
export const NIGHT_SUB =
  'Each share has its own review and payout address. After handover, the contract can only pay that person or return the money to you.'

/** When the pinned, scroll-driven paddy scene runs. The night section then pulls up under its title. */
export const PINNED_QUERY = '(min-width: 1024px) and (prefers-reduced-motion: no-preference)'

export const DRILLS = [
  {
    path: '/recover', art: 'equal', tint: 'var(--heir-1)', title: 'Recover a wallet',
    role: 'Lose a card. Bring the wallet back.',
    chips: ['Owner card', 'Contact 1', 'Contact 2', 'Contact 3'], marks: ['O', '1', '2', '3'],
    what: 'Four cards', note: 'Owner plus any two',
  },
  {
    path: '/family', art: 'custom', tint: 'var(--heir-2)', title: 'Check a family card',
    role: 'See who gets paid and when.',
    chips: ['Right person', 'Right contract', 'Review time'], marks: ['A', 'O'],
    what: 'One QR card', note: 'No wallet needed',
  },
  {
    path: '/claim', art: 'faraid', tint: 'var(--gold)', title: 'Rehearse a claim',
    role: 'Ask, review, then cancel or collect.',
    chips: ['Check in', 'Request', 'Cancel', 'Collect'], marks: ['A', 'O'],
    what: 'Two shares', note: '100 NOID, simulated',
  },
] as const

// Kawung: four ovals on the diagonals around each point of a centred square grid, with a dot at the centre.
export const KAWUNG = (() => {
  const points = [[0, 0], [48, 0], [0, 48], [48, 48], [24, 24]] as const
  const petals = points.flatMap(([x, y]) => ([[1, -1], [1, 1], [-1, 1], [-1, -1]] as const).map(([dx, dy]) => {
    const cx = x + dx * 6.4, cy = y + dy * 6.4
    return `<ellipse cx='${cx}' cy='${cy}' rx='7.2' ry='3.5' transform='rotate(${dx * dy * 45} ${cx} ${cy})'/>`
  }))
  const dots = points.map(([x, y]) => `<circle cx='${x}' cy='${y}' r='1.6'/>`)
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='48' height='48'><g fill='none' stroke='%23C9A56A' stroke-width='1' opacity='0.55'>${petals.join('')}</g><g fill='%23C9A56A' opacity='0.7'>${dots.join('')}</g></svg>`
  return `url("data:image/svg+xml,${svg.replace(/</g, '%3C').replace(/>/g, '%3E').replace(/"/g, "'")}")`
})()
