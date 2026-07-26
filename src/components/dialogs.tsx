import { TextAttributes, type InputRenderable, type TextareaRenderable } from "@opentui/core"
import { useEffect, useRef, useState } from "react"
import { useKeyboard } from "@opentui/react"
import { c, glyph } from "../theme.ts"
import { validateEntryName } from "../pass.ts"
import { ErrorLine, FieldLabel, Modal } from "./Modal.tsx"

const INPUT_STYLE = {
  backgroundColor: c.bg,
  focusedBackgroundColor: c.raised,
  textColor: c.fgBright,
  placeholderColor: c.faint,
  cursorColor: c.accent,
} as const

/* ────────────────────────────── rename ────────────────────────────── */

export function RenameDialog({
  current,
  busy,
  error,
  onSubmit,
  onCancel,
}: {
  current: string
  busy: boolean
  error: string | null
  onSubmit: (next: string) => void
  onCancel: () => void
}) {
  const [value, setValue] = useState(current)
  const inputRef = useRef<InputRenderable>(null)
  const localError = value === current ? null : validateEntryName(value)

  function submit() {
    const next = (inputRef.current?.plainText ?? value).trim()
    if (!validateEntryName(next) && next !== current) onSubmit(next)
  }

  useKeyboard((key) => {
    if (busy) return
    if (key.name === "escape") onCancel()
  })

  return (
    <Modal title="Rename entry" accent={c.yellow} width={62} hint="enter  rename      esc  cancel">
      <box style={{ height: 1 }}>
        <text>
          <span fg={c.dim}>from </span>
          <span fg={c.muted}>{current}</span>
        </text>
      </box>
      <box style={{ marginTop: 1 }}>
        <FieldLabel active>NEW NAME</FieldLabel>
      </box>
      <box style={{ height: 1, marginTop: 0 }}>
        <input
          ref={inputRef}
          focused={!busy}
          value={current}
          placeholder="folder/name"
          style={INPUT_STYLE}
          onInput={setValue}
          onSubmit={submit}
        />
      </box>
      <ErrorLine message={error ?? localError} />
    </Modal>
  )
}

/* ────────────────────────────── delete ────────────────────────────── */

export function DeleteDialog({
  target,
  busy,
  error,
  onConfirm,
  onCancel,
}: {
  target: string
  busy: boolean
  error: string | null
  onConfirm: () => void
  onCancel: () => void
}) {
  useKeyboard((key) => {
    if (busy) return
    if (key.name === "escape" || key.name === "n") onCancel()
    else if (key.name === "return" || key.name === "y") onConfirm()
  })

  return (
    <Modal title="Delete entry" accent={c.red} width={58} hint="enter / y  delete      esc / n  cancel">
      <box style={{ height: 1 }}>
        <text>
          <span fg={c.fg}>This permanently removes</span>
        </text>
      </box>
      <box style={{ height: 1, marginTop: 1, marginLeft: 2 }}>
        <text>
          <span fg={c.red} attributes={TextAttributes.BOLD}>
            {target}
          </span>
        </text>
      </box>
      <box style={{ height: 1, marginTop: 1 }}>
        <text>
          <span fg={c.dim}>from the password store. This cannot be undone.</span>
        </text>
      </box>
      <ErrorLine message={error} />
    </Modal>
  )
}

/* ────────────────────────────── create ────────────────────────────── */

export interface NewEntryResult {
  name: string
  generate: boolean
  password: string
  length: number
  symbols: boolean
  notes: string
}

export function NewEntryDialog({
  initialFolder,
  busy,
  error,
  onSubmit,
  onCancel,
}: {
  initialFolder: string
  busy: boolean
  error: string | null
  onSubmit: (result: NewEntryResult) => void
  onCancel: () => void
}) {
  const [name, setName] = useState(initialFolder ? `${initialFolder}/` : "")
  const [generate, setGenerate] = useState(true)
  const [password, setPassword] = useState("")
  const [length, setLength] = useState(24)
  const [symbols, setSymbols] = useState(true)
  const [focus, setFocus] = useState(0)
  const nameRef = useRef<InputRenderable>(null)
  const passwordRef = useRef<InputRenderable>(null)
  const notesRef = useRef<TextareaRenderable>(null)

  // Field 0 = name, 1 = secret (generate toggle or password), 2 = notes.
  const FIELD_COUNT = 3
  const nameError = validateEntryName(name)

  function submit() {
    // Read straight off the renderables: state may lag by a frame if the user
    // hits ctrl+s in the same tick as their last keystroke.
    const currentName = (nameRef.current?.plainText ?? name).trim()
    const currentPassword = passwordRef.current?.plainText ?? password

    if (validateEntryName(currentName)) {
      setFocus(0)
      return
    }
    if (!generate && currentPassword.length === 0) {
      setFocus(1)
      return
    }
    onSubmit({
      name: currentName,
      generate,
      password: currentPassword,
      length,
      symbols,
      notes: notesRef.current?.plainText ?? "",
    })
  }

  useKeyboard((key) => {
    if (busy) return
    if (key.name === "escape") {
      onCancel()
      return
    }
    if (key.name === "tab") {
      setFocus((f) => (key.shift ? (f - 1 + FIELD_COUNT) % FIELD_COUNT : (f + 1) % FIELD_COUNT))
      return
    }
    if (key.ctrl && key.name === "s") {
      submit()
      return
    }
    // Dialog-wide so it works no matter which field has focus.
    if (key.ctrl && key.name === "g") {
      setGenerate((g) => !g)
      setFocus(1)
      return
    }
    if (focus === 1) {
      if (!generate) return
      if (key.name === "left") setLength((l) => Math.max(8, l - 1))
      else if (key.name === "right") setLength((l) => Math.min(128, l + 1))
      else if (key.name === "space") setSymbols((s) => !s)
      else if (key.name === "return") submit()
    }
  })

  return (
    <Modal
      title="New entry"
      accent={c.green}
      width={70}
      hint="tab  next field      ctrl+s  create      esc  cancel"
    >
      <FieldLabel active={focus === 0}>NAME</FieldLabel>
      <box style={{ height: 1 }}>
        <input
          ref={nameRef}
          focused={focus === 0 && !busy}
          value={name}
          placeholder="folder/name"
          style={INPUT_STYLE}
          onInput={setName}
          onSubmit={() => setFocus(1)}
        />
      </box>
      <ErrorLine message={name.length > 0 ? nameError : null} />

      <box style={{ marginTop: 1 }}>
        <FieldLabel active={focus === 1}>SECRET</FieldLabel>
      </box>
      <box style={{ height: 1, flexDirection: "row" }}>
        <text>
          <span fg={generate ? c.green : c.faint}>{generate ? "◉" : "○"}</span>
          <span fg={generate ? c.fg : c.dim}> generate </span>
          <span fg={c.faint}>{glyph.dot} </span>
          <span fg={!generate ? c.green : c.faint}>{!generate ? "◉" : "○"}</span>
          <span fg={!generate ? c.fg : c.dim}> type it </span>
          <span fg={c.faint}>{focus === 1 ? "  (ctrl+g switches)" : ""}</span>
        </text>
      </box>

      {generate ? (
        <box style={{ height: 1, flexDirection: "row" }}>
          <text>
            <span fg={c.muted}>length </span>
            <span fg={c.accent} attributes={TextAttributes.BOLD}>
              {String(length).padEnd(4)}
            </span>
            <span fg={c.faint}>{focus === 1 ? "←/→   " : "      "}</span>
            <span fg={c.muted}>symbols </span>
            <span fg={symbols ? c.green : c.dim}>{symbols ? "on " : "off"}</span>
            <span fg={c.faint}>{focus === 1 ? "  space" : ""}</span>
          </text>
        </box>
      ) : (
        <box style={{ height: 1 }}>
          <input
            ref={passwordRef}
            focused={focus === 1 && !busy}
            placeholder="password"
            style={INPUT_STYLE}
            onInput={setPassword}
            onSubmit={() => setFocus(2)}
          />
        </box>
      )}

      <box style={{ marginTop: 1 }}>
        <FieldLabel active={focus === 2}>EXTRA LINES</FieldLabel>
      </box>
      <box
        style={{
          height: 5,
          border: true,
          borderStyle: "rounded",
          borderColor: focus === 2 ? c.borderActive : c.border,
          paddingLeft: 1,
        }}
      >
        <textarea
          ref={notesRef}
          focused={focus === 2 && !busy}
          placeholder={"username: you@example.com\nurl: https://…"}
          style={INPUT_STYLE}
        />
      </box>
      <ErrorLine message={error} />
    </Modal>
  )
}

/* ────────────────────────────── edit ────────────────────────────── */

export function EditDialog({
  target,
  initial,
  busy,
  error,
  onSubmit,
  onCancel,
}: {
  target: string
  initial: string
  busy: boolean
  error: string | null
  onSubmit: (content: string) => void
  onCancel: () => void
}) {
  const ref = useRef<TextareaRenderable>(null)

  // Open with the caret after the existing text, the way any editor would —
  // otherwise the first thing typed lands in front of the password.
  useEffect(() => {
    const textarea = ref.current
    if (textarea) textarea.cursorOffset = initial.length
  }, [initial])

  useKeyboard((key) => {
    if (busy) return
    if (key.name === "escape") onCancel()
    else if (key.ctrl && key.name === "s") onSubmit(ref.current?.plainText ?? initial)
  })

  return (
    <Modal
      title={`Edit ${target}`}
      accent={c.accent2}
      width={74}
      hint="ctrl+s  save      esc  discard      first line is the password"
    >
      <box
        style={{
          height: 12,
          border: true,
          borderStyle: "rounded",
          borderColor: c.borderActive,
          paddingLeft: 1,
        }}
      >
        <textarea ref={ref} focused={!busy} initialValue={initial} style={INPUT_STYLE} />
      </box>
      <ErrorLine message={error} />
    </Modal>
  )
}

/* ────────────────────────────── help ────────────────────────────── */

const KEYS: [string, string][] = [
  ["↑ ↓  j k", "move selection"],
  ["g / G", "jump to top / bottom"],
  ["/", "search entries"],
  ["esc", "clear search / close"],
  ["enter", "reveal password"],
  ["space", "toggle reveal"],
  ["tab", "move field cursor"],
  ["c", "copy selected field to clipboard"],
  ["n", "new entry"],
  ["e", "edit entry contents"],
  ["r", "rename entry"],
  ["d", "delete entry"],
  ["ctrl+l", "lock — forget decrypted secrets"],
  ["?", "toggle this help"],
  ["q  ctrl+c", "quit"],
]

export function HelpDialog({ onClose }: { onClose: () => void }) {
  useKeyboard((key) => {
    if (key.name === "escape" || key.name === "q" || key.sequence === "?") onClose()
  })

  return (
    <Modal title="Keys" accent={c.accent} width={58} hint="esc  close">
      <box style={{ flexDirection: "column" }}>
        {KEYS.map(([keys, desc]) => (
          <box key={keys} style={{ height: 1, flexDirection: "row" }}>
            <text>
              <span fg={c.accent} attributes={TextAttributes.BOLD}>
                {keys.padEnd(12)}
              </span>
              <span fg={c.muted}>{desc}</span>
            </text>
          </box>
        ))}
      </box>
    </Modal>
  )
}
