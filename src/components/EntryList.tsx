import { TextAttributes } from "@opentui/core"
import type { PassEntry } from "../pass.ts"
import { c, folderColor, glyph } from "../theme.ts"
import { truncate } from "../format.ts"

export type Row =
  | { kind: "header"; folder: string; key: string }
  | { kind: "entry"; entry: PassEntry; positions: number[]; key: string }

interface Chunk {
  text: string
  fg: string
  bold?: boolean
}

/**
 * Build the row list. Without a query entries are grouped under folder
 * headers; with a query they stay in rank order so the best hit is on top.
 */
export function buildRows(
  results: readonly { item: PassEntry; positions: number[] }[],
  grouped: boolean,
): Row[] {
  if (!grouped) {
    return results.map((r) => ({
      kind: "entry" as const,
      entry: r.item,
      positions: r.positions,
      key: r.item.path,
    }))
  }

  const rows: Row[] = []
  let currentFolder: string | null = null
  // Entry paths are unique, but a folder could in principle be split across two
  // runs (see compareEntries). Duplicate React keys corrupt the rendered list
  // rather than failing loudly, so make headers unique by construction.
  const headerCounts = new Map<string, number>()

  for (const r of results) {
    const folder = r.item.folder
    if (folder !== currentFolder) {
      if (folder !== "") {
        const seen = headerCounts.get(folder) ?? 0
        headerCounts.set(folder, seen + 1)
        rows.push({ kind: "header", folder, key: seen === 0 ? `h:${folder}` : `h:${folder}#${seen}` })
      }
      currentFolder = folder
    }
    rows.push({ kind: "entry", entry: r.item, positions: r.positions, key: r.item.path })
  }
  return rows
}

/** Clip a chunk list to `width` columns, appending an ellipsis if it overflows. */
function clampChunks(chunks: Chunk[], width: number): Chunk[] {
  let total = 0
  for (const chunk of chunks) total += chunk.text.length
  if (total <= width) return chunks

  const out: Chunk[] = []
  let remaining = Math.max(0, width - 1)
  for (const chunk of chunks) {
    if (remaining <= 0) break
    if (chunk.text.length <= remaining) {
      out.push(chunk)
      remaining -= chunk.text.length
    } else {
      out.push({ ...chunk, text: chunk.text.slice(0, remaining) })
      remaining = 0
    }
  }
  out.push({ text: glyph.ellipsis, fg: c.dim })
  return out
}

/** Split a string into highlighted / plain chunks based on matched indices. */
function highlight(text: string, positions: readonly number[], base: string, hit: string): Chunk[] {
  if (positions.length === 0) return [{ text, fg: base }]
  const set = new Set(positions)
  const chunks: Chunk[] = []
  let buf = ""
  let bufHit = set.has(0)
  for (let i = 0; i < text.length; i++) {
    const isHit = set.has(i)
    if (isHit !== bufHit && buf) {
      chunks.push({ text: buf, fg: bufHit ? hit : base, bold: bufHit })
      buf = ""
    }
    bufHit = isHit
    buf += text[i]
  }
  if (buf) chunks.push({ text: buf, fg: bufHit ? hit : base, bold: bufHit })
  return chunks
}

function entryChunks(row: Extract<Row, { kind: "entry" }>, grouped: boolean, selected: boolean): Chunk[] {
  const leafFg = selected ? c.fgBright : c.fg
  const dirFg = selected ? c.muted : c.dim
  const hitFg = selected ? c.yellow : c.accent

  if (grouped) {
    // Folder is already implied by the header above.
    return highlight(row.entry.name, [], leafFg, hitFg)
  }

  const path = row.entry.path
  const cut = path.lastIndexOf("/") + 1
  const dirPart = path.slice(0, cut)
  const leafPart = path.slice(cut)

  const chunks: Chunk[] = []
  if (dirPart) {
    const dirPositions = row.positions.filter((p) => p < cut)
    chunks.push(...highlight(dirPart, dirPositions, dirFg, hitFg))
  }
  const leafPositions = row.positions.filter((p) => p >= cut).map((p) => p - cut)
  chunks.push(...highlight(leafPart, leafPositions, leafFg, hitFg))
  return chunks
}

interface EntryListProps {
  rows: readonly Row[]
  selectedKey: string | null
  scrollTop: number
  viewportHeight: number
  width: number
  grouped: boolean
  focused: boolean
}

export function EntryList({
  rows,
  selectedKey,
  scrollTop,
  viewportHeight,
  width,
  grouped,
  focused,
}: EntryListProps) {
  const visible = rows.slice(scrollTop, scrollTop + viewportHeight)
  const overflowing = rows.length > viewportHeight
  // Reserve the last column for the scrollbar only when there's more to see.
  const innerWidth = Math.max(4, width - (overflowing ? 3 : 2))

  return (
    <box style={{ flexDirection: "row", width: "100%", height: viewportHeight }}>
      <box style={{ flexDirection: "column", flexGrow: 1, height: viewportHeight }}>
      {visible.map((row) => {
        if (row.kind === "header") {
          const fg = folderColor(row.folder)
          return (
            <box key={row.key} style={{ height: 1, flexDirection: "row", paddingLeft: 1 }}>
              <text>
                <span fg={fg} attributes={TextAttributes.BOLD}>
                  {truncate(row.folder, innerWidth - 2)}
                </span>
                <span fg={c.faint}>{" " + "─".repeat(Math.max(0, innerWidth - row.folder.length - 3))}</span>
              </text>
            </box>
          )
        }

        const selected = row.key === selectedKey
        // Only entries that sit under a folder header get indented. Top-level
        // entries stay flush with the headers, so they don't read as belonging
        // to whichever folder happens to precede them.
        const indent = grouped && row.entry.folder !== "" ? 2 : 0
        const chunks = clampChunks(entryChunks(row, grouped, selected), innerWidth - 1 - indent)
        const rowBg = selected ? (focused ? c.selection : c.panelAlt) : c.panel

        return (
          <box
            key={row.key}
            style={{
              height: 1,
              flexDirection: "row",
              backgroundColor: rowBg,
            }}
          >
            <text>
              <span fg={focused ? c.accent : c.dim}>{selected ? glyph.bar : " "}</span>
              <span fg={c.dim}>{" ".repeat(indent)}</span>
              {chunks.map((chunk, i) => (
                <span key={i} fg={chunk.fg} attributes={chunk.bold ? TextAttributes.BOLD : undefined}>
                  {chunk.text}
                </span>
              ))}
            </text>
          </box>
        )
      })}
      </box>
      {overflowing ? (
        <Scrollbar total={rows.length} viewport={viewportHeight} top={scrollTop} focused={focused} />
      ) : null}
    </box>
  )
}

/** A one-column proportional scroll indicator. */
function Scrollbar({
  total,
  viewport,
  top,
  focused,
}: {
  total: number
  viewport: number
  top: number
  focused: boolean
}) {
  const thumbSize = Math.max(1, Math.round((viewport / total) * viewport))
  const maxTop = Math.max(1, total - viewport)
  const thumbTop = Math.min(viewport - thumbSize, Math.round((top / maxTop) * (viewport - thumbSize)))

  return (
    <box style={{ width: 1, height: viewport, flexDirection: "column" }}>
      {Array.from({ length: viewport }, (_, i) => {
        const onThumb = i >= thumbTop && i < thumbTop + thumbSize
        return (
          <box key={i} style={{ height: 1 }}>
            <text>
              <span fg={onThumb ? (focused ? c.accent : c.dim) : c.faint}>{onThumb ? "┃" : " "}</span>
            </text>
          </box>
        )
      })}
    </box>
  )
}
