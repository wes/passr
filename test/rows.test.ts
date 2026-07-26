/**
 * Row-building rules for the grouped list. These are pure, so they can cover
 * the awkward store shapes (nested folders, mixed depths) without gpg.
 */
import { describe, expect, test } from "bun:test"
import { buildRows, type Row } from "../src/components/EntryList.tsx"
import { compareEntries, type PassEntry } from "../src/pass.ts"

function entry(path: string): PassEntry {
  const cut = path.lastIndexOf("/")
  return {
    path,
    name: cut === -1 ? path : path.slice(cut + 1),
    folder: cut === -1 ? "" : path.slice(0, cut),
    mtime: 0,
    size: 0,
  }
}

function sorted(paths: string[]): PassEntry[] {
  return paths.map(entry).sort(compareEntries)
}

function rowsFor(paths: string[]): Row[] {
  return buildRows(
    sorted(paths).map((item) => ({ item, positions: [] })),
    true,
  )
}

/** A parent folder holding both entries and subfolders — the shape that broke. */
const NESTED = [
  "finance/cards/amex",
  "finance/cards/el-rey-wes-card",
  "finance/cards/floatr/amex",
  "finance/cards/floatr/debit-card",
  "finance/cards/mercury/joedesigns",
  "finance/cards/paynpoint-card",
  "finance/invoices",
  "etsy",
  "facebook",
  "aws/prod",
]

describe("buildRows", () => {
  test("every row key is unique", () => {
    const keys = rowsFor(NESTED).map((r) => r.key)
    expect(new Set(keys).size).toBe(keys.length)
  })

  test("each folder gets exactly one header", () => {
    const headers = rowsFor(NESTED).flatMap((r) => (r.kind === "header" ? [r.folder] : []))
    expect(new Set(headers).size).toBe(headers.length)
    expect(headers).toContain("finance/cards")
    expect(headers).toContain("finance/cards/floatr")
    expect(headers).toContain("finance/cards/mercury")
  })

  test("a folder's own entries sit contiguously under its header", () => {
    const rows = rowsFor(NESTED)
    const start = rows.findIndex((r) => r.kind === "header" && r.folder === "finance/cards")
    expect(start).toBeGreaterThanOrEqual(0)

    const names: string[] = []
    for (let i = start + 1; i < rows.length; i++) {
      const row = rows[i]!
      if (row.kind !== "entry") break
      names.push(row.entry.name)
    }
    expect(names).toEqual(["amex", "el-rey-wes-card", "paynpoint-card"])
  })

  test("top-level entries never get a header", () => {
    for (const row of rowsFor(NESTED)) {
      if (row.kind === "entry" && row.entry.folder === "") continue
      expect(row.kind === "header" || row.entry.folder !== "").toBe(true)
    }
    const headers = rowsFor(NESTED).flatMap((r) => (r.kind === "header" ? [r.folder] : []))
    expect(headers).not.toContain("")
  })

  test("top-level entries stay interleaved alphabetically with folders", () => {
    const labels = rowsFor(NESTED).map((r) => (r.kind === "header" ? r.folder : r.entry.path))
    // aws … then the loose e/f entries … then the finance tree … in one sequence.
    expect(labels.indexOf("aws")).toBeLessThan(labels.indexOf("etsy"))
    expect(labels.indexOf("etsy")).toBeLessThan(labels.indexOf("facebook"))
    expect(labels.indexOf("facebook")).toBeLessThan(labels.indexOf("finance/cards"))
  })

  test("a ranked query result gets no headers at all", () => {
    const flat = buildRows(
      NESTED.map(entry).map((item) => ({ item, positions: [] })),
      false,
    )
    expect(flat.every((r) => r.kind === "entry")).toBe(true)
    expect(new Set(flat.map((r) => r.key)).size).toBe(flat.length)
  })

  test("survives a store that is entirely top-level", () => {
    const rows = rowsFor(["etsy", "facebook", "fifa"])
    expect(rows.every((r) => r.kind === "entry")).toBe(true)
  })
})

describe("compareEntries", () => {
  test("keeps a parent's entries together, ahead of its subfolders", () => {
    const paths = sorted(NESTED).map((e) => e.path)
    expect(paths.filter((p) => p.startsWith("finance/cards/"))).toEqual([
      "finance/cards/amex",
      "finance/cards/el-rey-wes-card",
      "finance/cards/paynpoint-card",
      "finance/cards/floatr/amex",
      "finance/cards/floatr/debit-card",
      "finance/cards/mercury/joedesigns",
    ])
  })

  test("gives every folder a single contiguous run", () => {
    const runs: string[] = []
    for (const e of sorted(NESTED)) if (runs[runs.length - 1] !== e.folder) runs.push(e.folder)
    expect(new Set(runs).size).toBe(runs.length)
  })
})
