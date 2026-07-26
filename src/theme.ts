/**
 * A single place for every colour and glyph passr draws.
 * Tuned for dark terminals; every colour is true-colour hex.
 */
export const c = {
  // surfaces, deepest to most raised
  bg: "#16161e",
  panel: "#1a1b26",
  panelAlt: "#1f2335",
  raised: "#242b42",
  selection: "#33395a",

  border: "#2a2f45",
  borderActive: "#3d5a8a",

  // text
  fg: "#c0caf5",
  fgBright: "#e8edff",
  muted: "#7a83ad",
  dim: "#565f89",
  faint: "#3b4261",

  // accents
  accent: "#7aa2f7",
  accent2: "#bb9af7",
  cyan: "#2ac3de",
  green: "#9ece6a",
  yellow: "#e0af68",
  orange: "#ff9e64",
  red: "#f7768e",
} as const

export const glyph = {
  chevron: "›",
  bullet: "•",
  dot: "·",
  bar: "▌",
  key: "⚿",
  check: "✓",
  cross: "✕",
  arrow: "→",
  ellipsis: "…",
  spinner: ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
} as const

/** Colour a folder segment gets, derived from its name so it stays stable. */
const folderPalette = [c.accent, c.accent2, c.cyan, c.green, c.yellow, c.orange] as const

export function folderColor(name: string): string {
  let h = 0
  for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) >>> 0
  return folderPalette[h % folderPalette.length]!
}
