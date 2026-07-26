/**
 * Drives create / rename / delete through the UI and verifies the change
 * landed in the real store via `pass` itself.
 *
 * Each test uses its own entry name so the suite stays order-independent.
 */
import { expect, test } from "bun:test"
import { boot, settle, until } from "./harness.tsx"
import { listEntries, parseEntry, showEntry } from "../src/pass.ts"

async function paths(): Promise<string[]> {
  return (await listEntries()).map((e) => e.path)
}

test("creates an entry with a generated password", async () => {
  const h = await boot()
  const name = "scratch/generated"

  h.mockInput.pressKey("n")
  await until(h, (f) => f.includes("New entry"))

  // The name field starts focused and pre-seeded with the current folder.
  for (let i = 0; i < 40; i++) h.mockInput.pressBackspace()
  await h.mockInput.typeText(name)
  await until(h, (f) => f.includes(name))

  h.mockInput.pressKey("s", { ctrl: true })
  const frame = await until(h, (f) => f.includes(`Created ${name}`))
  console.log(frame)

  expect(await paths()).toContain(name)
  const parsed = parseEntry(await showEntry(name))
  expect(parsed.password.length).toBe(24)
})

test("creates an entry with a typed password and extra fields", async () => {
  const h = await boot()
  const name = "scratch/typed"

  h.mockInput.pressKey("n")
  await until(h, (f) => f.includes("New entry"))
  for (let i = 0; i < 40; i++) h.mockInput.pressBackspace()
  await h.mockInput.typeText(name)

  // name -> secret, then switch off generation and type a password
  h.mockInput.pressTab()
  await settle(h)
  h.mockInput.pressKey("g", { ctrl: true })
  await until(h, (f) => !f.includes("length"))
  await h.mockInput.typeText("s3cret-typed")
  await settle(h)

  // secret -> notes
  h.mockInput.pressTab()
  await settle(h)
  await h.mockInput.typeText("username: tester")
  await settle(h)

  h.mockInput.pressKey("s", { ctrl: true })
  await until(h, (f) => f.includes(`Created ${name}`))

  const parsed = parseEntry(await showEntry(name))
  expect(parsed.password).toBe("s3cret-typed")
  expect(parsed.fields.find((f) => f.key === "username")?.value).toBe("tester")
})

test("refuses to create a duplicate", async () => {
  const h = await boot()

  h.mockInput.pressKey("n")
  await until(h, (f) => f.includes("New entry"))
  for (let i = 0; i < 40; i++) h.mockInput.pressBackspace()
  await h.mockInput.typeText("email")

  h.mockInput.pressKey("s", { ctrl: true })
  const frame = await until(h, (f) => f.includes("already exists"))
  console.log(frame)
  expect(frame).toContain("email already exists")
})

test("renames an entry and follows the selection", async () => {
  const h = await boot()
  // Set up a dedicated entry to rename.
  h.mockInput.pressKey("n")
  await until(h, (f) => f.includes("New entry"))
  for (let i = 0; i < 40; i++) h.mockInput.pressBackspace()
  await h.mockInput.typeText("scratch/before")
  h.mockInput.pressKey("s", { ctrl: true })
  await until(h, (f) => f.includes("Created scratch/before"))

  h.mockInput.pressKey("r")
  await until(h, (f) => f.includes("Rename entry"))
  for (let i = 0; i < 60; i++) h.mockInput.pressBackspace()
  await h.mockInput.typeText("scratch/after")
  h.mockInput.pressEnter()

  const frame = await until(h, (f) => f.includes("Renamed to scratch/after"))
  console.log(frame)

  const all = await paths()
  expect(all).toContain("scratch/after")
  expect(all).not.toContain("scratch/before")
})

test("deletes an entry only after confirmation", async () => {
  const h = await boot()
  h.mockInput.pressKey("n")
  await until(h, (f) => f.includes("New entry"))
  for (let i = 0; i < 40; i++) h.mockInput.pressBackspace()
  await h.mockInput.typeText("scratch/doomed")
  h.mockInput.pressKey("s", { ctrl: true })
  await until(h, (f) => f.includes("Created scratch/doomed"))

  // Cancelling leaves it alone.
  h.mockInput.pressKey("d")
  await until(h, (f) => f.includes("Delete entry"))
  h.mockInput.pressEscape()
  await until(h, (f) => !f.includes("Delete entry"))
  expect(await paths()).toContain("scratch/doomed")

  // Confirming removes it.
  h.mockInput.pressKey("d")
  await until(h, (f) => f.includes("Delete entry"))
  h.mockInput.pressEnter()
  const frame = await until(h, (f) => f.includes("Deleted scratch/doomed"))
  console.log(frame)
  expect(await paths()).not.toContain("scratch/doomed")
})

test("edits an entry body in place", async () => {
  const h = await boot()
  h.mockInput.pressKey("n")
  await until(h, (f) => f.includes("New entry"))
  for (let i = 0; i < 40; i++) h.mockInput.pressBackspace()
  await h.mockInput.typeText("scratch/editable")
  h.mockInput.pressTab()
  await settle(h)
  h.mockInput.pressKey("g", { ctrl: true })
  await until(h, (f) => !f.includes("length"))
  await h.mockInput.typeText("original")
  await settle(h)
  h.mockInput.pressKey("s", { ctrl: true })
  await until(h, (f) => f.includes("Created scratch/editable"))
  // `e` needs the entry decrypted, which is debounced behind a `pass show`.
  await until(h, (f) => f.includes("scratch/editable") && f.includes("8 chars"))

  h.mockInput.pressKey("e")
  await until(h, (f) => f.includes("Edit scratch/editable"))
  await h.mockInput.typeText("\nurl: https://edited.example")
  h.mockInput.pressKey("s", { ctrl: true })
  await until(h, (f) => f.includes("Saved scratch/editable"))

  const parsed = parseEntry(await showEntry("scratch/editable"))
  expect(parsed.password).toBe("original")
  expect(parsed.fields.find((f) => f.key === "url")?.value).toBe("https://edited.example")
})
