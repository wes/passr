import { TextAttributes } from "@opentui/core"
import { c, glyph } from "../theme.ts"
import { truncate } from "../format.ts"

export interface Toast {
  message: string
  kind: "info" | "success" | "error"
  id: number
}

export function Header({
  storePath,
  total,
  shown,
  filtering,
  locked,
  width,
}: {
  storePath: string
  total: number
  shown: number
  filtering: boolean
  locked: boolean
  width: number
}) {
  const count = filtering ? `${shown}/${total}` : `${total}`
  return (
    <box
      style={{
        height: 1,
        flexDirection: "row",
        backgroundColor: c.panelAlt,
        paddingLeft: 1,
        paddingRight: 1,
        alignItems: "center",
      }}
    >
      <text>
        <span fg={c.accent} attributes={TextAttributes.BOLD}>
          {glyph.key} passr
        </span>
        <span fg={c.faint}>{`  ${glyph.dot}  `}</span>
        <span fg={c.muted}>{truncate(storePath, Math.max(10, width - 34))}</span>
      </text>
      <box style={{ flexGrow: 1 }} />
      <text>
        {locked ? (
          <span fg={c.orange}>{`locked  ${glyph.dot}  `}</span>
        ) : null}
        <span fg={c.fg} attributes={TextAttributes.BOLD}>
          {count}
        </span>
        <span fg={c.dim}> entries</span>
      </text>
    </box>
  )
}

interface Hint {
  key: string
  label: string
}

const BROWSE_HINTS: Hint[] = [
  { key: "/", label: "search" },
  { key: "↵", label: "reveal" },
  { key: "c", label: "copy" },
  { key: "n", label: "new" },
  { key: "e", label: "edit" },
  { key: "r", label: "rename" },
  { key: "d", label: "delete" },
  { key: "?", label: "keys" },
  { key: "q", label: "quit" },
]

const SEARCH_HINTS: Hint[] = [
  { key: "↑↓", label: "move" },
  { key: "↵", label: "select" },
  { key: "esc", label: "clear" },
]

export function HintBar({ searching, toast }: { searching: boolean; toast: Toast | null }) {
  if (toast) {
    const fg = toast.kind === "error" ? c.red : toast.kind === "success" ? c.green : c.accent
    const mark = toast.kind === "error" ? glyph.cross : toast.kind === "success" ? glyph.check : glyph.bullet
    return (
      <box style={{ height: 1, backgroundColor: c.panelAlt, paddingLeft: 1, flexDirection: "row" }}>
        <text>
          <span fg={fg} attributes={TextAttributes.BOLD}>{`${mark} `}</span>
          <span fg={fg}>{toast.message}</span>
        </text>
      </box>
    )
  }

  const hints = searching ? SEARCH_HINTS : BROWSE_HINTS
  return (
    <box style={{ height: 1, backgroundColor: c.panelAlt, paddingLeft: 1, flexDirection: "row" }}>
      <text>
        {hints.map((hint, i) => (
          <span key={hint.key}>
            <span fg={c.accent} attributes={TextAttributes.BOLD}>
              {hint.key}
            </span>
            <span fg={c.dim}>{` ${hint.label}`}</span>
            <span fg={c.faint}>{i < hints.length - 1 ? `   ` : ""}</span>
          </span>
        ))}
      </text>
    </box>
  )
}

/** The search field that sits above the entry list. */
export function SearchBar({
  active,
  query,
  onInput,
  onSubmit,
}: {
  active: boolean
  query: string
  onInput: (v: string) => void
  onSubmit: () => void
}) {
  return (
    <box
      style={{
        height: 1,
        flexDirection: "row",
        backgroundColor: active ? c.raised : c.panel,
        paddingLeft: 1,
        paddingRight: 1,
      }}
    >
      <text>
        <span fg={active ? c.accent : c.faint}>{"⌕ "}</span>
      </text>
      {active ? (
        <box style={{ flexGrow: 1, height: 1 }}>
          <input
            focused
            value={query}
            placeholder="type to filter…"
            style={{
              backgroundColor: c.raised,
              focusedBackgroundColor: c.raised,
              textColor: c.fgBright,
              placeholderColor: c.faint,
              cursorColor: c.accent,
            }}
            onInput={onInput}
            onSubmit={onSubmit}
          />
        </box>
      ) : (
        <text>
          <span fg={query ? c.fg : c.faint}>{query || "press / to search"}</span>
        </text>
      )}
    </box>
  )
}
