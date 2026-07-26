import { afterEach } from "bun:test"
import { testRender } from "@opentui/react/test-utils"
import { App } from "../src/app.tsx"

export const SIZE = { width: 100, height: 30 } as const

export type Harness = Awaited<ReturnType<typeof testRender>>

/**
 * Poll on wall-clock time until the drawn frame satisfies `predicate`.
 *
 * `waitForFrame` spins render passes without letting real timers fire, which
 * is no good here: decryption is a debounced spawn of `pass`, so the frame we
 * want only exists after real milliseconds have passed.
 */
export async function until(
  harness: Harness,
  predicate: (frame: string) => boolean,
  { timeoutMs = 8000, stepMs = 20 }: { timeoutMs?: number; stepMs?: number } = {},
): Promise<string> {
  const deadline = Date.now() + timeoutMs
  let frame = ""
  while (Date.now() < deadline) {
    await harness.flush()
    frame = harness.captureCharFrame()
    if (predicate(frame)) return frame
    await Bun.sleep(stepMs)
  }
  throw new Error(`timed out waiting for frame condition.\nlast frame:\n${frame}`)
}

// Every renderer keeps listening to the mocked stdin, so a leftover one from a
// previous test would swallow keys meant for the current app. Tear each down.
let live: Harness | null = null

afterEach(() => {
  live?.renderer.destroy()
  live = null
})

/**
 * Let React commit and the renderer draw.
 *
 * Needed after anything that moves focus: `focused` is a declarative prop, so
 * the newly focused field only starts receiving keys once the tree re-renders.
 */
export async function settle(harness: Harness, ms = 40): Promise<void> {
  await harness.flush()
  await Bun.sleep(ms)
  await harness.flush()
}

/** Render the app and wait until the first entry has been decrypted. */
export async function boot(): Promise<Harness> {
  const harness = await testRender(<App />, SIZE)
  live = harness
  await until(harness, (f) => f.includes("PASSWORD"))
  return harness
}
