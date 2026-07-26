import { describe, expect, test } from "bun:test"
import { fuzzyFilter, fuzzyMatch } from "../src/fuzzy.ts"
import { parseEntry, validateEntryName } from "../src/pass.ts"
import { maskSecret, meter, passwordStrength, relativeTime, truncate } from "../src/format.ts"

describe("parseEntry", () => {
  test("splits password, fields and notes", () => {
    const parsed = parseEntry("s3cret\nusername: wes\nurl: https://x.test\n\njust a note\nsecond line\n")
    expect(parsed.password).toBe("s3cret")
    expect(parsed.fields.map((f) => f.key)).toEqual(["username", "url"])
    expect(parsed.fields[0]!.value).toBe("wes")
    expect(parsed.notes).toBe("just a note\nsecond line")
  })

  test("records 1-based line numbers for pass -c<n>", () => {
    const parsed = parseEntry("pw\nusername: a\nurl: b\n")
    expect(parsed.fields.map((f) => f.line)).toEqual([2, 3])
  })

  test("flags sensitive keys as secret", () => {
    const parsed = parseEntry("pw\nusername: a\notpauth: otp://x\napi-key: k\n")
    const byKey = Object.fromEntries(parsed.fields.map((f) => [f.key, f.secret]))
    expect(byKey["username"]).toBe(false)
    expect(byKey["otpauth"]).toBe(true)
    expect(byKey["api-key"]).toBe(true)
  })

  test("handles a password-only entry", () => {
    const parsed = parseEntry("only\n")
    expect(parsed.password).toBe("only")
    expect(parsed.fields).toEqual([])
    expect(parsed.notes).toBe("")
  })

  test("treats a colon-free line as a note, not a field", () => {
    const parsed = parseEntry("pw\nthis is prose about the account\n")
    expect(parsed.fields).toEqual([])
    expect(parsed.notes).toBe("this is prose about the account")
  })

  test("keeps colons inside a value", () => {
    const parsed = parseEntry("pw\nurl: https://x.test:8443/path\n")
    expect(parsed.fields[0]!.value).toBe("https://x.test:8443/path")
  })
})

describe("validateEntryName", () => {
  test("accepts ordinary names", () => {
    expect(validateEntryName("github/work")).toBeNull()
    expect(validateEntryName("email")).toBeNull()
  })

  test("rejects traversal and absolute paths", () => {
    expect(validateEntryName("../escape")).not.toBeNull()
    expect(validateEntryName("a/../b")).not.toBeNull()
    expect(validateEntryName("/etc/passwd")).not.toBeNull()
    expect(validateEntryName("~/secrets")).not.toBeNull()
  })

  test("rejects empty and malformed names", () => {
    expect(validateEntryName("")).not.toBeNull()
    expect(validateEntryName("   ")).not.toBeNull()
    expect(validateEntryName("trailing/")).not.toBeNull()
    expect(validateEntryName("double//slash")).not.toBeNull()
  })
})

describe("fuzzyMatch", () => {
  test("matches a subsequence and reports positions", () => {
    const match = fuzzyMatch("github/work", "ghw")
    expect(match).not.toBeNull()
    expect(match!.positions.length).toBe(3)
  })

  test("returns null when characters are missing", () => {
    expect(fuzzyMatch("github/work", "zzz")).toBeNull()
  })

  test("is case insensitive", () => {
    expect(fuzzyMatch("GitHub/Work", "github")).not.toBeNull()
  })

  test("scores a contiguous substring above a scattered match", () => {
    const contiguous = fuzzyMatch("aws/prod", "prod")!
    const scattered = fuzzyMatch("parrot/oxide", "prod")!
    expect(contiguous.score).toBeGreaterThan(scattered.score)
  })

  test("prefers a hit in the leaf over one in the folder", () => {
    const leaf = fuzzyMatch("work/github", "github")!
    const folder = fuzzyMatch("github/work", "github")!
    expect(leaf.score).toBeGreaterThan(folder.score)
  })

  test("an empty query matches everything with no highlights", () => {
    const match = fuzzyMatch("anything", "")!
    expect(match.positions).toEqual([])
  })
})

describe("fuzzyFilter", () => {
  const items = ["aws/prod", "aws/staging", "banking/chase", "github/personal", "github/work"]

  test("ranks the best match first", () => {
    const ranked = fuzzyFilter(items, "ghw", (s) => s)
    expect(ranked[0]!.item).toBe("github/work")
  })

  test("returns everything for an empty query, in order", () => {
    expect(fuzzyFilter(items, "", (s) => s).map((r) => r.item)).toEqual(items)
  })

  test("drops non-matches", () => {
    expect(fuzzyFilter(items, "zzzz", (s) => s)).toEqual([])
  })
})

describe("formatting", () => {
  test("masks to a bounded width", () => {
    expect(maskSecret("abc")).toBe("•••")
    expect(maskSecret("x".repeat(100)).length).toBe(32)
    expect(maskSecret("").length).toBe(1)
  })

  test("truncates with an ellipsis", () => {
    expect(truncate("abcdef", 10)).toBe("abcdef")
    expect(truncate("abcdef", 4)).toBe("abc…")
    expect(truncate("abcdef", 0)).toBe("")
  })

  test("rates a generated secret above a weak one", () => {
    const weak = passwordStrength("hunter2")
    const strong = passwordStrength("J8#kL2$mQ9!zX4vB7@nR5&wT")
    expect(weak.bits).toBeLessThan(strong.bits)
    expect(weak.label).toBe("weak")
  })

  test("discounts repetition", () => {
    expect(passwordStrength("aaaaaaaaaaaaaaaa").bits).toBeLessThan(passwordStrength("aq7Zx2Kp9Lm4Rt6W").bits)
  })

  test("meter fills proportionally", () => {
    expect(meter(0, 10).filled).toBe("")
    expect(meter(1, 10).filled.length).toBe(10)
    expect(meter(0.5, 10).filled.length).toBe(5)
  })

  test("relative time reads sensibly", () => {
    const now = Date.now()
    expect(relativeTime(now, now)).toBe("just now")
    expect(relativeTime(now - 5 * 60_000, now)).toBe("5m ago")
    expect(relativeTime(now - 3 * 3_600_000, now)).toBe("3h ago")
    expect(relativeTime(now - 2 * 86_400_000, now)).toBe("2d ago")
  })
})
