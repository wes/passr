import { useEffect, useState } from "react"
import { glyph } from "./theme.ts"

/** Braille spinner frame, advancing only while `active`. */
export function useSpinner(active: boolean, intervalMs = 90): string {
  const [frame, setFrame] = useState(0)

  useEffect(() => {
    if (!active) return
    const timer = setInterval(() => setFrame((f) => (f + 1) % glyph.spinner.length), intervalMs)
    return () => clearInterval(timer)
  }, [active, intervalMs])

  return glyph.spinner[frame % glyph.spinner.length]!
}
