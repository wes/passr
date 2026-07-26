import { test, expect } from "bun:test"
import { testRender } from "@opentui/react/test-utils"
import { App } from "../src/app.tsx"
import { until } from "./harness.tsx"
import { listEntries } from "../src/pass.ts"

test("nested store", async () => {
  const h = await testRender(<App />, { width: 76, height: 28 })
  await until(h, (f) => f.includes("PASSWORD"))
  console.log(h.captureCharFrame())
  // no folder header may repeat
  const entries = await listEntries()
  const runs: string[] = []
  for (const e of entries) if (runs[runs.length - 1] !== e.folder) runs.push(e.folder)
  const nonRoot = runs.filter((r) => r !== "")
  expect(new Set(nonRoot).size).toBe(nonRoot.length)
  h.renderer.destroy()
})
