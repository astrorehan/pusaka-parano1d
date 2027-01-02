// One practice session, held in memory only. Closing or reloading the page drops it. Nothing here is logged,
// stored or sent: card images are key material, even for a throwaway wallet.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { pusaka, type Practice, type PusakaError, type Replies, type Request } from '../pusaka'

export type Drill = 'recover' | 'family' | 'claim'

/** The engine's sentence without its category prefix, which the code already shows. */
export const plain = (message: string) => message.replace(/^(Invalid input|The action is unavailable)\. /, '')

export function asFailure(error: unknown): PusakaError {
  if (error && typeof error === 'object' && 'code' in error && 'message' in error) {
    return { code: String(error.code), message: plain(String(error.message)) }
  }
  return { code: 'engine_error', message: 'The practice engine stopped. Reload and try again.' }
}

interface Session {
  practice: Practice | null
  /** Changes with every new practice wallet, so a screen can drop its old results. */
  round: number
  failure: PusakaError | null
  busy: boolean
  done: Partial<Record<Drill, boolean>>
  run<R extends Request>(request: R): Promise<Replies[R['op']]>
  start(): void
  reset(): void
  update(practice: Practice): void
  finish(drill: Drill): void
}

const Context = createContext<Session | null>(null)

export function PracticeProvider({ children }: { children: ReactNode }) {
  const [practice, setPractice] = useState<Practice | null>(null)
  const [round, setRound] = useState(0)
  const [failure, setFailure] = useState<PusakaError | null>(null)
  const [pending, setPending] = useState(0)
  const [done, setDone] = useState<Session['done']>({})
  const starting = useRef(false)
  const queue = useRef<Promise<unknown>>(Promise.resolve())

  // The engine takes one request at a time, so later calls wait for earlier ones.
  const run = useCallback(<R extends Request>(request: R): Promise<Replies[R['op']]> => {
    setPending((n) => n + 1)
    const reply = queue.current.then(() => pusaka(request))
    queue.current = reply.catch(() => undefined)
    return reply.finally(() => setPending((n) => n - 1))
  }, [])

  const create = useCallback(() => {
    if (starting.current) return
    starting.current = true
    setFailure(null)
    run({ op: 'practice' })
      .then((next) => {
        setPractice(next)
        setRound((n) => n + 1)
      }, (error) => setFailure(asFailure(error)))
      .finally(() => { starting.current = false })
  }, [run])

  const reset = useCallback(() => {
    setPractice(null)
    setDone({})
    create()
  }, [create])
  const finish = useCallback((drill: Drill) => setDone((old) => (old[drill] ? old : { ...old, [drill]: true })), [])

  const session = useMemo<Session>(() => ({
    practice, round, failure, busy: pending > 0, done, run, start: create, reset, update: setPractice, finish,
  }), [practice, round, failure, pending, done, run, create, reset, finish])
  return <Context value={session}>{children}</Context>
}

export function useSession(): Session {
  const session = useContext(Context)
  if (!session) throw new Error('PracticeProvider is missing')
  return session
}

/** Starts a practice wallet the first time a drill needs one. */
export function usePractice(): Session {
  const session = useSession()
  const { practice, failure, start } = session
  useEffect(() => { if (!practice && !failure) start() }, [practice, failure, start])
  return session
}
