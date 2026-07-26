import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { useKeyboard, useRenderer, useTerminalDimensions } from "@opentui/react"
import {
  copyToClipboard,
  generateEntry,
  listEntries,
  parseEntry,
  prettyPath,
  removeEntry,
  renameEntry,
  setTerminalLease,
  showEntry,
  storeDir,
  storeInitialised,
  validateEntryName,
  writeEntry,
  type ParsedEntry,
  type PassEntry,
} from "./pass.ts"
import { cancelPendingClear, CLIP_TTL_SECONDS, copyEphemeral } from "./clipboard.ts"
import { fuzzyFilter } from "./fuzzy.ts"
import { c } from "./theme.ts"
import { buildRows, EntryList } from "./components/EntryList.tsx"
import { Detail } from "./components/Detail.tsx"
import { Header, HintBar, SearchBar, type Toast } from "./components/chrome.tsx"
import {
  DeleteDialog,
  EditDialog,
  HelpDialog,
  NewEntryDialog,
  RenameDialog,
  type NewEntryResult,
} from "./components/dialogs.tsx"

type Mode = "browse" | "search" | "new" | "rename" | "delete" | "edit" | "help"

const SCROLL_MARGIN = 2

function errorText(e: unknown): string {
  return e instanceof Error ? e.message : String(e)
}

export function App() {
  const renderer = useRenderer()
  const { width, height } = useTerminalDimensions()

  const [entries, setEntries] = useState<PassEntry[]>([])
  const [listError, setListError] = useState<string | null>(null)
  const [ready, setReady] = useState(false)

  const [query, setQuery] = useState("")
  const [mode, setMode] = useState<Mode>("browse")
  const [selectedPath, setSelectedPath] = useState<string | null>(null)
  const [scrollTop, setScrollTop] = useState(0)

  const [parsed, setParsed] = useState<ParsedEntry | null>(null)
  const [detailLoading, setDetailLoading] = useState(false)
  const [detailError, setDetailError] = useState<string | null>(null)
  const [revealed, setRevealed] = useState(false)
  const [fieldCursor, setFieldCursor] = useState(-1)

  const [busy, setBusy] = useState(false)
  const [modalError, setModalError] = useState<string | null>(null)
  const [toast, setToast] = useState<Toast | null>(null)

  const cache = useRef(new Map<string, ParsedEntry>())
  const [epoch, setEpoch] = useState(0)
  const [locked, setLocked] = useState(false)
  const toastId = useRef(0)

  /* ── layout ────────────────────────────────────────────── */
  const sidebarWidth = Math.max(26, Math.min(46, Math.floor(width * 0.34)))
  const listHeight = Math.max(1, height - 3) // header + search + hint bar

  /* ── toasts ────────────────────────────────────────────── */
  const notify = useCallback((message: string, kind: Toast["kind"] = "info") => {
    const id = ++toastId.current
    setToast({ message, kind, id })
    setTimeout(() => {
      setToast((current) => (current?.id === id ? null : current))
    }, 3500)
  }, [])

  /* ── terminal handover for pinentry ────────────────────── */
  // When gpg-agent has no cached passphrase it launches a pinentry that draws
  // straight onto the terminal. Suspending the renderer gets our alt-screen and
  // raw mode out of the way, then we repaint over whatever pinentry left behind.
  useEffect(() => {
    setTerminalLease(async (fn) => {
      renderer.suspend()
      try {
        return await fn()
      } finally {
        renderer.resume()
      }
    })
  }, [renderer])

  /* ── entry list ────────────────────────────────────────── */
  const reload = useCallback(
    async (keepPath?: string) => {
      try {
        if (!(await storeInitialised())) {
          setListError(
            `No password store at ${prettyPath(storeDir())} — run \`pass init <gpg-id>\` first.`,
          )
          setReady(true)
          return
        }
        const next = await listEntries()
        setEntries(next)
        setListError(null)
        setSelectedPath((current) => {
          const wanted = keepPath ?? current
          if (wanted && next.some((e) => e.path === wanted)) return wanted
          return next[0]?.path ?? null
        })
      } catch (e) {
        setListError(errorText(e))
      } finally {
        setReady(true)
      }
    },
    [],
  )

  useEffect(() => {
    void reload()
  }, [reload])

  /* ── filtering ─────────────────────────────────────────── */
  const results = useMemo(
    () => fuzzyFilter(entries, query, (e) => e.path),
    [entries, query],
  )
  const grouped = query.trim().length === 0
  const rows = useMemo(() => buildRows(results, grouped), [results, grouped])

  const selectedRowIndex = useMemo(
    () => rows.findIndex((r) => r.kind === "entry" && r.entry.path === selectedPath),
    [rows, selectedPath],
  )

  // Selectable paths in display order. Held in a ref as well so that a burst of
  // key repeats arriving inside one frame each move a row, instead of all
  // computing from the same stale render and collapsing into a single step.
  const orderedPaths = useMemo(() => results.map((r) => r.item.path), [results])
  const orderedPathsRef = useRef(orderedPaths)
  orderedPathsRef.current = orderedPaths

  const selectedEntry = useMemo(
    () => entries.find((e) => e.path === selectedPath) ?? null,
    [entries, selectedPath],
  )

  // When filtering drops the selection, fall back to the top hit.
  useEffect(() => {
    if (selectedRowIndex === -1 && results.length > 0) {
      setSelectedPath(results[0]!.item.path)
    }
  }, [selectedRowIndex, results])

  /* ── scrolling ─────────────────────────────────────────── */
  useEffect(() => {
    if (selectedRowIndex === -1) return
    setScrollTop((top) => {
      const maxTop = Math.max(0, rows.length - listHeight)
      let next = top
      if (selectedRowIndex < top + SCROLL_MARGIN) next = selectedRowIndex - SCROLL_MARGIN
      else if (selectedRowIndex > top + listHeight - 1 - SCROLL_MARGIN)
        next = selectedRowIndex - listHeight + 1 + SCROLL_MARGIN
      return Math.max(0, Math.min(next, maxTop))
    })
  }, [selectedRowIndex, rows.length, listHeight])

  /* ── detail decryption ─────────────────────────────────── */
  useEffect(() => {
    setRevealed(false)
    setFieldCursor(-1)
  }, [selectedPath])

  useEffect(() => {
    const path = selectedPath
    // While locked, don't decrypt anything — including on navigation. This is a
    // privacy screen for the session, not a crypto lock: gpg-agent may still
    // hold your passphrase, but nothing plaintext sits in passr or on screen.
    if (!path || locked) {
      setParsed(null)
      setDetailError(null)
      setDetailLoading(false)
      return
    }

    const cached = cache.current.get(path)
    if (cached) {
      setParsed(cached)
      setDetailError(null)
      setDetailLoading(false)
      return
    }

    let cancelled = false
    setParsed(null)
    setDetailError(null)
    setDetailLoading(true)

    // Debounced so holding j/k doesn't spawn a gpg process per row.
    const timer = setTimeout(() => {
      void (async () => {
        try {
          const raw = await showEntry(path)
          if (cancelled) return
          const next = parseEntry(raw)
          cache.current.set(path, next)
          setParsed(next)
        } catch (e) {
          if (cancelled) return
          setDetailError(errorText(e))
        } finally {
          if (!cancelled) setDetailLoading(false)
        }
      })()
    }, 90)

    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [selectedPath, epoch, locked])

  /* ── navigation helpers ────────────────────────────────── */
  const moveSelection = useCallback((delta: number) => {
    setSelectedPath((prev) => {
      const list = orderedPathsRef.current
      if (list.length === 0) return prev
      const current = prev === null ? -1 : list.indexOf(prev)
      const next = Math.max(0, Math.min(list.length - 1, (current === -1 ? 0 : current) + delta))
      return list[next]!
    })
  }, [])

  const jumpTo = useCallback((position: "top" | "bottom") => {
    const list = orderedPathsRef.current
    if (list.length === 0) return
    setSelectedPath(position === "top" ? list[0]! : list[list.length - 1]!)
  }, [])

  /* ── actions ───────────────────────────────────────────── */
  const lock = useCallback(() => {
    cache.current.clear()
    setParsed(null)
    setRevealed(false)
    setLocked(true)
    setEpoch((e) => e + 1)
    notify("Locked — decrypted secrets forgotten", "success")
  }, [notify])

  const copyCurrent = useCallback(() => {
    if (!selectedEntry) return
    const path = selectedEntry.path
    void (async () => {
      try {
        if (fieldCursor === -1) {
          // pass owns the copy and the 45s wipe for the password itself.
          await copyToClipboard(path, 1)
          notify(`Password copied — clears in ${CLIP_TTL_SECONDS}s`, "success")
        } else {
          const field = parsed?.fields[fieldCursor]
          if (!field) return
          await copyEphemeral(field.value)
          notify(`${field.key} copied — clears in ${CLIP_TTL_SECONDS}s`, "success")
        }
      } catch (e) {
        notify(errorText(e), "error")
      }
    })()
  }, [selectedEntry, fieldCursor, parsed, notify])

  const closeModal = useCallback(() => {
    setMode("browse")
    setModalError(null)
    setBusy(false)
  }, [])

  const runAction = useCallback(
    async (fn: () => Promise<string | null>, keepPath?: string) => {
      setBusy(true)
      setModalError(null)
      try {
        const message = await fn()
        await reload(keepPath)
        setMode("browse")
        setBusy(false)
        if (message) notify(message, "success")
      } catch (e) {
        setModalError(errorText(e))
        setBusy(false)
      }
    },
    [reload, notify],
  )

  const doRename = useCallback(
    (next: string) => {
      if (!selectedEntry) return
      const from = selectedEntry.path
      void runAction(async () => {
        await renameEntry(from, next)
        cache.current.delete(from)
        return `Renamed to ${next}`
      }, next)
    },
    [selectedEntry, runAction],
  )

  const doDelete = useCallback(() => {
    if (!selectedEntry) return
    const target = selectedEntry.path
    // Select a neighbour so the cursor doesn't jump back to the top of the store.
    const pos = orderedPaths.indexOf(target)
    const neighbour = orderedPaths[pos + 1] ?? orderedPaths[pos - 1]

    void runAction(async () => {
      await removeEntry(target)
      cache.current.delete(target)
      return `Deleted ${target}`
    }, neighbour)
  }, [selectedEntry, orderedPaths, runAction])

  const doCreate = useCallback(
    (result: NewEntryResult) => {
      const nameError = validateEntryName(result.name)
      if (nameError) {
        setModalError(nameError)
        return
      }
      if (entries.some((e) => e.path === result.name)) {
        setModalError(`${result.name} already exists`)
        return
      }

      void runAction(async () => {
        const extra = result.notes.trim()
        if (result.generate) {
          const password = await generateEntry(result.name, result.length, !result.symbols)
          if (extra) await writeEntry(result.name, `${password}\n${extra}`)
        } else {
          await writeEntry(result.name, extra ? `${result.password}\n${extra}` : result.password)
        }
        cache.current.delete(result.name)
        return `Created ${result.name}`
      }, result.name)
    },
    [entries, runAction],
  )

  const doEdit = useCallback(
    (content: string) => {
      if (!selectedEntry) return
      const target = selectedEntry.path
      void runAction(async () => {
        await writeEntry(target, content)
        cache.current.delete(target)
        setEpoch((e) => e + 1)
        return `Saved ${target}`
      }, target)
    },
    [selectedEntry, runAction],
  )

  const quit = useCallback(() => {
    cancelPendingClear()
    cache.current.clear()
    // destroy() (not stop()) leaves the alternate screen and restores the
    // cursor and raw mode, so the shell prompt comes back intact.
    renderer.destroy()
    process.exit(0)
  }, [renderer])

  /* ── keyboard ──────────────────────────────────────────── */
  useKeyboard((key) => {
    // Modal components own their own keys.
    if (mode !== "browse" && mode !== "search") return

    if (mode === "search") {
      switch (key.name) {
        case "escape":
          if (query) setQuery("")
          setMode("browse")
          return
        case "return":
          setMode("browse")
          return
        case "up":
          moveSelection(-1)
          return
        case "down":
          moveSelection(1)
          return
        default:
          if (key.ctrl && key.name === "p") moveSelection(-1)
          else if (key.ctrl && key.name === "n") moveSelection(1)
          return
      }
    }

    // browse
    if (key.ctrl && key.name === "l") return lock()

    switch (key.name) {
      case "j":
      case "down":
        return moveSelection(1)
      case "k":
      case "up":
        return moveSelection(-1)
      case "pagedown":
        return moveSelection(listHeight - 2)
      case "pageup":
        return moveSelection(-(listHeight - 2))
      case "home":
        return jumpTo("top")
      case "end":
        return jumpTo("bottom")
      case "g":
        return jumpTo(key.shift ? "bottom" : "top")
      case "escape":
        if (query) setQuery("")
        return
      case "return":
        if (locked) return setLocked(false)
        return setRevealed(true)
      case "space":
        if (locked) return setLocked(false)
        return setRevealed((r) => !r)
      case "tab":
        if (!parsed) return
        return setFieldCursor((f) => {
          const max = parsed.fields.length - 1
          if (key.shift) return f <= -1 ? max : f - 1
          return f >= max ? -1 : f + 1
        })
      case "c":
        return copyCurrent()
      case "n":
        setModalError(null)
        return setMode("new")
      case "e":
        if (!parsed) return notify("Entry not decrypted yet", "error")
        setModalError(null)
        return setMode("edit")
      case "r":
        if (!selectedEntry) return
        setModalError(null)
        return setMode("rename")
      case "d":
        if (!selectedEntry) return
        setModalError(null)
        return setMode("delete")
      case "q":
        return quit()
      default:
        break
    }

    if (key.sequence === "/") {
      setMode("search")
    } else if (key.sequence === "?") {
      setMode("help")
    }
  })

  /* ── render ────────────────────────────────────────────── */
  const shownCount = results.length

  return (
    <box style={{ width: "100%", height: "100%", flexDirection: "column", backgroundColor: c.panel }}>
      <Header
        storePath={prettyPath(storeDir())}
        total={entries.length}
        shown={shownCount}
        filtering={!grouped}
        locked={locked}
        width={width}
      />

      <box style={{ flexGrow: 1, flexDirection: "row" }}>
        {/* sidebar */}
        <box
          style={{
            width: sidebarWidth,
            flexDirection: "column",
            backgroundColor: c.panel,
            border: ["right"],
            borderColor: c.border,
          }}
        >
          <SearchBar
            active={mode === "search"}
            query={query}
            onInput={setQuery}
            onSubmit={() => setMode("browse")}
          />
          {listError ? (
            <box style={{ padding: 1 }}>
              <text style={{ wrapMode: "word" }}>
                <span fg={c.red}>{listError}</span>
              </text>
            </box>
          ) : ready && rows.length === 0 ? (
            <box style={{ padding: 1 }}>
              <text style={{ wrapMode: "word" }}>
                <span fg={c.dim}>{query ? `No entry matches “${query}”` : "Store is empty — press n to add one"}</span>
              </text>
            </box>
          ) : (
            <EntryList
              rows={rows}
              selectedKey={selectedPath}
              scrollTop={scrollTop}
              viewportHeight={listHeight}
              width={sidebarWidth}
              grouped={grouped}
              focused={mode !== "search"}
            />
          )}
        </box>

        {/* detail */}
        <box style={{ flexGrow: 1, flexDirection: "column", backgroundColor: c.panel }}>
          <Detail
            entry={selectedEntry}
            parsed={parsed}
            revealed={revealed}
            loading={detailLoading}
            error={detailError}
            width={Math.max(20, width - sidebarWidth - 1)}
            height={height - 2}
            fieldCursor={fieldCursor}
            locked={locked}
          />
        </box>
      </box>

      <HintBar searching={mode === "search"} toast={toast} />

      {mode === "help" ? <HelpDialog onClose={closeModal} /> : null}
      {mode === "rename" && selectedEntry ? (
        <RenameDialog
          current={selectedEntry.path}
          busy={busy}
          error={modalError}
          onSubmit={doRename}
          onCancel={closeModal}
        />
      ) : null}
      {mode === "delete" && selectedEntry ? (
        <DeleteDialog
          target={selectedEntry.path}
          busy={busy}
          error={modalError}
          onConfirm={doDelete}
          onCancel={closeModal}
        />
      ) : null}
      {mode === "new" ? (
        <NewEntryDialog
          initialFolder={selectedEntry?.folder ?? ""}
          busy={busy}
          error={modalError}
          onSubmit={doCreate}
          onCancel={closeModal}
        />
      ) : null}
      {mode === "edit" && selectedEntry && parsed ? (
        <EditDialog
          target={selectedEntry.path}
          initial={parsed.raw}
          busy={busy}
          error={modalError}
          onSubmit={doEdit}
          onCancel={closeModal}
        />
      ) : null}
    </box>
  )
}
