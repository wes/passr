import { TextAttributes } from "@opentui/core"
import type { ParsedEntry, PassEntry } from "../pass.ts"
import { c, glyph } from "../theme.ts"
import { formatBytes, maskSecret, meter, passwordStrength, relativeTime, truncate } from "../format.ts"
import { useSpinner } from "../hooks.ts"

interface DetailProps {
  entry: PassEntry | null
  parsed: ParsedEntry | null
  revealed: boolean
  loading: boolean
  error: string | null
  width: number
  height: number
  /** Index into the "copyable" list, for the field cursor. -1 = password row. */
  fieldCursor: number
  locked: boolean
}

function Decrypting() {
  const spinner = useSpinner(true)
  return (
    <box style={{ flexDirection: "column", marginTop: 1 }}>
      <text>
        <span fg={c.accent}>{`${spinner} decrypting…`}</span>
      </text>
    </box>
  )
}

function SectionLabel({ children }: { children: string }) {
  return (
    <text>
      <span fg={c.dim} attributes={TextAttributes.BOLD}>
        {children}
      </span>
    </text>
  )
}

export function Detail({
  entry,
  parsed,
  revealed,
  loading,
  error,
  width,
  height,
  fieldCursor,
  locked,
}: DetailProps) {
  const inner = Math.max(10, width - 4)

  if (!entry) {
    return (
      <box style={{ flexGrow: 1, alignItems: "center", justifyContent: "center", flexDirection: "column" }}>
        <text>
          <span fg={c.faint}>{glyph.key}  no entry selected</span>
        </text>
      </box>
    )
  }

  const leafName = truncate(entry.name, inner)
  const folderPrefix = entry.folder
    ? truncate(entry.folder + "/", Math.max(0, inner - leafName.length))
    : ""

  return (
    <box style={{ flexDirection: "column", flexGrow: 1, paddingLeft: 2, paddingRight: 2 }}>
      {/* ── title ─────────────────────────────────────────── */}
      <box style={{ flexDirection: "column", height: 2, marginTop: 1 }}>
        <text style={{ wrapMode: "none" }}>
          {/* Give the leaf name the space it needs first, then whatever is
              left to the folder prefix — a deep folder must not push the name
              onto a second line. */}
          {folderPrefix ? <span fg={c.dim}>{folderPrefix}</span> : null}
          <span fg={c.fgBright} attributes={TextAttributes.BOLD}>
            {leafName}
          </span>
        </text>
        <text>
          <span fg={c.faint}>{"─".repeat(inner)}</span>
        </text>
      </box>

      {locked ? (
        <box style={{ flexDirection: "column", marginTop: 1 }}>
          <text>
            <span fg={c.orange}>{`${glyph.key} locked`}</span>
          </text>
          <text>
            <span fg={c.dim}>Nothing decrypted is being held. Press enter to unlock.</span>
          </text>
        </box>
      ) : loading ? (
        <Decrypting />
      ) : error ? (
        <box
          style={{
            flexDirection: "column",
            marginTop: 1,
            border: true,
            borderStyle: "rounded",
            borderColor: c.red,
            padding: 1,
          }}
          title=" gpg "
          titleColor={c.red}
        >
          <text style={{ wrapMode: "word" }}>
            <span fg={c.red}>{error}</span>
          </text>
        </box>
      ) : parsed ? (
        <PasswordAndFields
          parsed={parsed}
          revealed={revealed}
          inner={inner}
          fieldCursor={fieldCursor}
          height={height}
        />
      ) : null}

      <box style={{ flexGrow: 1 }} />

      {/* ── footer ────────────────────────────────────────── */}
      {/* Single pre-truncated line: if this wraps it overflows the 2-row box
          and gets composited on top of the rule above it. */}
      <box style={{ height: 2, flexDirection: "column" }}>
        <text>
          <span fg={c.faint}>{"─".repeat(inner)}</span>
        </text>
        <text style={{ wrapMode: "none" }}>
          <span fg={c.dim}>
            {truncate(
              [`modified ${relativeTime(entry.mtime)}`, formatBytes(entry.size), entry.path].join(
                `  ${glyph.dot}  `,
              ),
              inner,
            )}
          </span>
        </text>
      </box>
    </box>
  )
}

function PasswordAndFields({
  parsed,
  revealed,
  inner,
  fieldCursor,
  height,
}: {
  parsed: ParsedEntry
  revealed: boolean
  inner: number
  fieldCursor: number
  height: number
}) {
  const strength = passwordStrength(parsed.password)
  const bar = meter(strength.ratio, 16)
  const shown = revealed ? parsed.password : maskSecret(parsed.password)
  const pwSelected = fieldCursor === -1

  const keyWidth = Math.min(
    16,
    Math.max(8, ...parsed.fields.map((f) => f.key.length + 1)),
  )

  // Leave room for title(3) + password block(6) + footer(2) + notes header.
  const notesBudget = Math.max(0, height - 14 - parsed.fields.length)
  const noteLines = parsed.notes ? parsed.notes.split("\n") : []
  const shownNotes = noteLines.slice(0, notesBudget)

  return (
    <box style={{ flexDirection: "column" }}>
      {/* password card */}
      <box
        style={{
          flexDirection: "column",
          marginTop: 1,
          backgroundColor: pwSelected ? c.raised : c.panelAlt,
          border: true,
          borderStyle: "rounded",
          borderColor: pwSelected ? c.borderActive : c.border,
          paddingLeft: 1,
          paddingRight: 1,
        }}
      >
        <box style={{ flexDirection: "row", height: 1 }}>
          <text>
            <span fg={pwSelected ? c.accent : c.dim} attributes={TextAttributes.BOLD}>
              PASSWORD
            </span>
            <span fg={c.faint}>{"  "}</span>
            <span fg={revealed ? c.yellow : c.faint}>{revealed ? "visible" : "hidden"}</span>
          </text>
        </box>
        <box style={{ height: 1 }}>
          <text>
            <span fg={revealed ? c.green : c.fg} attributes={TextAttributes.BOLD}>
              {truncate(shown, inner - 4)}
            </span>
          </text>
        </box>
        <box style={{ height: 1, flexDirection: "row" }}>
          <text>
            <span fg={strength.color}>{bar.filled}</span>
            <span fg={c.faint}>{bar.empty}</span>
            <span fg={c.faint}>{"  "}</span>
            <span fg={strength.color}>{strength.label}</span>
            <span fg={c.faint}>{`  ${glyph.dot}  ~${strength.bits} bits  ${glyph.dot}  ${parsed.password.length} chars`}</span>
          </text>
        </box>
      </box>

      {/* fields */}
      {parsed.fields.length > 0 ? (
        <box style={{ flexDirection: "column", marginTop: 1 }}>
          <SectionLabel>FIELDS</SectionLabel>
          {parsed.fields.map((field, i) => {
            const selected = fieldCursor === i
            const value = field.secret && !revealed ? maskSecret(field.value) : field.value
            const isUrl = /^https?:\/\//i.test(field.value)
            return (
              <box
                key={`${field.key}:${i}`}
                style={{
                  height: 1,
                  flexDirection: "row",
                  backgroundColor: selected ? c.selection : c.panel,
                }}
              >
                <text>
                  <span fg={c.accent}>{selected ? glyph.bar : " "}</span>
                  <span fg={selected ? c.accent2 : c.muted}>
                    {field.key.padEnd(keyWidth).slice(0, keyWidth)}
                  </span>
                  <span fg={field.secret ? c.orange : isUrl ? c.cyan : c.fg}>
                    {truncate(value, inner - keyWidth - 2)}
                  </span>
                </text>
              </box>
            )
          })}
        </box>
      ) : null}

      {/* notes */}
      {shownNotes.length > 0 ? (
        <box style={{ flexDirection: "column", marginTop: 1 }}>
          <SectionLabel>NOTES</SectionLabel>
          {shownNotes.map((line, i) => (
            <box key={i} style={{ height: 1 }}>
              <text>
                <span fg={c.muted}>{truncate(line, inner)}</span>
              </text>
            </box>
          ))}
          {noteLines.length > shownNotes.length ? (
            <text>
              <span fg={c.faint}>{`${glyph.ellipsis} ${noteLines.length - shownNotes.length} more lines`}</span>
            </text>
          ) : null}
        </box>
      ) : null}
    </box>
  )
}
