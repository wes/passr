import { expect, test } from "bun:test"
import { testRender } from "@opentui/react/test-utils"
import { App } from "../src/app.tsx"
import { boot, until } from "./harness.tsx"

test("lists the store, grouped by folder", async () => {
  const h = await boot()
  const frame = h.captureCharFrame()
  console.log(frame)
  expect(frame).toContain("passr")
  for (const folder of ["aws", "banking", "github"]) expect(frame).toContain(folder)
  expect(frame).toContain("email")
  expect(frame).toContain("5 entries")
})

test("indents entries under a folder, but not top-level ones", async () => {
  const h = await boot()
  const lines = h.captureCharFrame().split("\n")
  const lineFor = (name: string) => lines.find((l) => l.includes(name))!

  // Column 0 is the selection bar; folder headers start at column 1.
  expect(lineFor("banking ")).toMatch(/^ banking/)
  // A nested entry is indented past its header...
  expect(lineFor("chase")).toMatch(/^ {3}chase/)
  // ...while a top-level entry stays flush with the headers.
  expect(lineFor("email")).toMatch(/^ email/)
})

test("footer truncates instead of wrapping over the rule above it", async () => {
  const h = await testRender(<App />, { width: 58, height: 22 })
  await until(h, (f) => f.includes("PASSWORD"))
  const lines = h.captureCharFrame().split("\n")
  const footer = lines.find((l) => l.includes("modified"))!
  // Word gaps must be spaces; box-drawing here means the rule bled through.
  expect(footer).not.toMatch(/modified\S*─/)
  h.renderer.destroy()
})

test("masks the password until revealed", async () => {
  const h = await boot()
  expect(h.captureCharFrame()).toContain("hidden")
  expect(h.captureCharFrame()).not.toContain("letmein-aws")

  h.mockInput.pressKey(" ")
  const revealed = await until(h, (f) => f.includes("visible"))
  console.log(revealed)
  expect(revealed).toContain("letmein-aws")
})

test("re-hides the password when the selection moves", async () => {
  const h = await boot()
  h.mockInput.pressKey(" ")
  await until(h, (f) => f.includes("letmein-aws"))
  h.mockInput.pressKey("j")
  const next = await until(h, (f) => f.includes("banking/chase") && f.includes("PASSWORD"))
  expect(next).toContain("hidden")
  expect(next).not.toContain("letmein-aws")
})

test("fuzzy search narrows the list", async () => {
  const h = await boot()
  h.mockInput.pressKey("/")
  await until(h, (f) => f.includes("type to filter"))
  await h.mockInput.typeText("ghw")
  const frame = await until(h, (f) => f.includes("1/5"))
  console.log(frame)
  expect(frame).toContain("github/work")
  expect(frame).not.toContain("banking")
})

test("escape clears the search and restores the full list", async () => {
  const h = await boot()
  h.mockInput.pressKey("/")
  await until(h, (f) => f.includes("type to filter"))
  await h.mockInput.typeText("ghw")
  await until(h, (f) => f.includes("1/5"))
  h.mockInput.pressEscape()
  const frame = await until(h, (f) => f.includes("press / to search"))
  expect(frame).toContain("banking")
  expect(frame).toContain("github")
  expect(frame).not.toContain("1/5")
})

test("shows metadata fields and the strength meter", async () => {
  const h = await boot()
  const frame = h.captureCharFrame()
  expect(frame).toContain("FIELDS")
  expect(frame).toContain("username")
  expect(frame).toContain("root")
  expect(frame).toMatch(/bits/)
})

test("help overlay opens and closes", async () => {
  const h = await boot()
  h.mockInput.pressKey("?")
  const help = await until(h, (f) => f.includes("Keys"))
  console.log(help)
  expect(help).toContain("new entry")
  h.mockInput.pressEscape()
  await until(h, (f) => !f.includes("new entry"))
})

test("delete dialog asks before removing", async () => {
  const h = await boot()
  h.mockInput.pressKey("d")
  const dialog = await until(h, (f) => f.includes("Delete entry"))
  console.log(dialog)
  expect(dialog).toContain("cannot be undone")
  expect(dialog).toContain("aws/prod")
  h.mockInput.pressEscape()
  await until(h, (f) => !f.includes("Delete entry"))
})

test("rename dialog prefills the current path", async () => {
  const h = await boot()
  h.mockInput.pressKey("r")
  const dialog = await until(h, (f) => f.includes("Rename entry"))
  console.log(dialog)
  expect(dialog).toContain("aws/prod")
  h.mockInput.pressEscape()
  await until(h, (f) => !f.includes("Rename entry"))
})

test("new entry dialog renders its fields", async () => {
  const h = await boot()
  h.mockInput.pressKey("n")
  const dialog = await until(h, (f) => f.includes("New entry"))
  console.log(dialog)
  expect(dialog).toContain("generate")
  expect(dialog).toContain("length")
  h.mockInput.pressEscape()
  await until(h, (f) => !f.includes("New entry"))
})

test("edit dialog loads the decrypted body", async () => {
  const h = await boot()
  h.mockInput.pressKey("e")
  const dialog = await until(h, (f) => f.includes("Edit aws/prod"))
  console.log(dialog)
  expect(dialog).toContain("username: root")
  h.mockInput.pressEscape()
  await until(h, (f) => !f.includes("Edit aws/prod"))
})

test("lock forgets decrypted secrets", async () => {
  const h = await boot()
  h.mockInput.pressKey(" ")
  await until(h, (f) => f.includes("letmein-aws"))

  h.mockInput.pressKey("l", { ctrl: true })
  const frame = await until(h, (f) => f.includes("Press enter to unlock"))
  console.log(frame)
  expect(frame).not.toContain("letmein-aws")
  expect(frame).not.toContain("PASSWORD")
})

test("stays locked while navigating, until explicitly unlocked", async () => {
  const h = await boot()
  h.mockInput.pressKey("l", { ctrl: true })
  await until(h, (f) => f.includes("Press enter to unlock"))

  // Moving around must not quietly decrypt again.
  h.mockInput.pressKey("j")
  const moved = await until(h, (f) => f.includes("banking/chase"))
  expect(moved).toContain("Press enter to unlock")
  expect(moved).not.toContain("PASSWORD")

  h.mockInput.pressEnter()
  const unlocked = await until(h, (f) => f.includes("PASSWORD"))
  expect(unlocked).not.toContain("Press enter to unlock")
})
