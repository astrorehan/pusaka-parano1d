import type { PusakaError, Replies, Request } from './pusaka'

// Each operation gets a fresh Wasm heap. Terminating the worker releases
// session data and stops a hostile or unusually slow decoder.
export async function runPractice<R extends Request>(request: R): Promise<Replies[R['op']]> {
  if (request.op.startsWith('node_') || request.op.startsWith('pilot_')) {
    throw { code: 'desktop_required', message: 'Open the desktop app to check a local node.' } satisfies PusakaError
  }
  if (!globalThis.isSecureContext || !globalThis.crypto?.getRandomValues) {
    throw { code: 'secure_context_required', message: 'Use HTTPS or localhost to start a practice session.' } satisfies PusakaError
  }
  const worker = new Worker('/engine/worker.js', { type: 'module' })
  let timer: ReturnType<typeof setTimeout> | undefined
  try {
    return await new Promise<Replies[R['op']]>((resolve, reject) => {
      const fail = () => reject({ code: 'worker_error', message: 'The local exercise stopped. Reload the app and try again.' } satisfies PusakaError)
      timer = setTimeout(fail, 60_000)
      worker.onerror = fail
      worker.onmessageerror = fail
      worker.onmessage = ({ data }) => {
        if (data?.error) reject(data.error)
        else if (data?.result !== undefined) resolve(data.result)
        else fail()
      }
      worker.postMessage(JSON.stringify(request))
    })
  } finally {
    clearTimeout(timer)
    worker.terminate()
  }
}
