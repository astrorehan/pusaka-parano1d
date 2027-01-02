// Only the offline practice API is compiled into this worker.
import init, { practice_request } from './pusaka.js'

self.onmessage = async ({ data }) => {
  try {
    await init()
    self.postMessage(JSON.parse(practice_request(data)))
  } catch {
    self.postMessage({ error: { code: 'worker_error', message: 'Could not complete this exercise on this device.' } })
  }
}
