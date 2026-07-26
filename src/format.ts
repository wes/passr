import { c } from "./theme.ts"

/** "3 minutes ago", "2 days ago" — coarse is fine here. */
export function relativeTime(ms: number, now = Date.now()): string {
  const diff = Math.max(0, now - ms)
  const sec = Math.floor(diff / 1000)
  if (sec < 45) return "just now"
  const min = Math.floor(sec / 60)
  if (min < 60) return `${min}m ago`
  const hr = Math.floor(min / 60)
  if (hr < 24) return `${hr}h ago`
  const day = Math.floor(hr / 24)
  if (day < 30) return `${day}d ago`
  const mon = Math.floor(day / 30)
  if (mon < 12) return `${mon}mo ago`
  return `${Math.floor(mon / 12)}y ago`
}

export function maskSecret(value: string): string {
  return "•".repeat(Math.min(Math.max(value.length, 1), 32))
}

/** Truncate to `width` columns, adding an ellipsis when it doesn't fit. */
export function truncate(s: string, width: number): string {
  if (width <= 0) return ""
  if (s.length <= width) return s
  if (width === 1) return "…"
  return s.slice(0, width - 1) + "…"
}

export interface Strength {
  bits: number
  label: string
  color: string
  /** 0..1 */
  ratio: number
}

/**
 * Rough Shannon-style entropy estimate: charset size ^ length.
 * Good enough to tell "hunter2" from a 32-char generated secret.
 */
export function passwordStrength(pw: string): Strength {
  if (!pw) return { bits: 0, label: "empty", color: c.dim, ratio: 0 }

  let charset = 0
  if (/[a-z]/.test(pw)) charset += 26
  if (/[A-Z]/.test(pw)) charset += 26
  if (/[0-9]/.test(pw)) charset += 10
  if (/[^A-Za-z0-9]/.test(pw)) charset += 33

  const unique = new Set(pw).size
  // Repetition discount: "aaaaaaaa" should not read as strong.
  const effectiveLength = pw.length * Math.min(1, (unique / pw.length) * 1.4)
  const bits = Math.round(effectiveLength * Math.log2(Math.max(charset, 2)))

  let label: string
  let color: string
  if (bits < 40) {
    label = "weak"
    color = c.red
  } else if (bits < 60) {
    label = "fair"
    color = c.orange
  } else if (bits < 90) {
    label = "strong"
    color = c.green
  } else {
    label = "excellent"
    color = c.cyan
  }

  return { bits, label, color, ratio: Math.min(1, bits / 128) }
}

/** A block meter like ▰▰▰▰▱▱▱▱ */
export function meter(ratio: number, width: number): { filled: string; empty: string } {
  const filledCount = Math.round(Math.min(1, Math.max(0, ratio)) * width)
  return {
    filled: "▰".repeat(filledCount),
    empty: "▱".repeat(width - filledCount),
  }
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`
  return `${(n / 1024).toFixed(1)} KB`
}
