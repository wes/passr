/**
 * Benchmark against a large store. Opt-in, because it needs a prebuilt store
 * that the shared setup deliberately doesn't create:
 *
 *   ROOT=$(bash scripts/make-large-store.sh)
 *   PASSR_TEST_USE_EXISTING_STORE=1 \
 *     GNUPGHOME=$ROOT/gnupg PASSWORD_STORE_DIR=$ROOT/store \
 *     bun test ./test/perf.test.tsx
 */
import { expect, test } from "bun:test"
import { testRender } from "@opentui/react/test-utils"
import { App } from "../src/app.tsx"
import { settle, until } from "./harness.tsx"
import { listEntries } from "../src/pass.ts"

const OPTED_IN = process.env.PASSR_TEST_USE_EXISTING_STORE === "1"

test.skipIf(!OPTED_IN)("stays responsive on a large store", async () => {
  const t0 = performance.now()
  const entries = await listEntries()
  console.log(`listEntries: ${entries.length} in ${(performance.now() - t0).toFixed(0)}ms`)
  expect(entries.length).toBeGreaterThan(50)

  const h = await testRender(<App />, { width: 110, height: 32 })
  const tBoot = performance.now()
  await until(h, (f) => f.includes(`${entries.length} entries`))
  console.log(`first paint: ${(performance.now() - tBoot).toFixed(0)}ms`)

  // A burst of key repeats must each advance a row, not coalesce into one step.
  const moves = Math.min(200, entries.length - 1)
  const tScroll = performance.now()
  for (let i = 0; i < moves; i++) h.mockInput.pressKey("j")
  await settle(h)
  console.log(`${moves} moves: ${(performance.now() - tScroll).toFixed(0)}ms`)
  expect(h.captureCharFrame()).toContain(entries[moves]!.path)

  h.mockInput.pressKey("/")
  await settle(h)
  const tFilter = performance.now()
  await h.mockInput.typeText(entries[42]!.name)
  await settle(h)
  console.log(`filter: ${(performance.now() - tFilter).toFixed(0)}ms`)

  h.renderer.destroy()
})
