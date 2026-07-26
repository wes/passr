/**
 * Thin adapter over the `pass` CLI.
 *
 * Every read and every mutation shells out to `pass` — passr never touches gpg
 * directly and never writes into the store itself. The one exception is
 * enumerating entry names, which walks the store directory for `*.gpg` files
 * (exactly what `pass ls` does internally, minus the ASCII tree we'd have to
 * parse back out).
 */
import { readdir, stat } from "node:fs/promises"
import { homedir } from "node:os"
import { join, relative, sep } from "node:path"
import { fileExists, spawnCapture, which } from "./spawn.ts"

export interface PassEntry {
  /** Store-relative name, e.g. "github/personal" — the id `pass` uses. */
  path: string
  /** Last path segment, e.g. "personal". */
  name: string
  /** Parent folder, e.g. "github". "" for top-level entries. */
  folder: string
  mtime: number
  size: number
}

export interface PassField {
  key: string
  value: string
  /** Fields whose value should be masked until revealed. */
  secret: boolean
  /** 1-based line in the decrypted entry, as `pass show -c<n>` counts them. */
  line: number
}

export interface ParsedEntry {
  password: string
  fields: PassField[]
  notes: string
  raw: string
}

export class PassError extends Error {
  constructor(
    message: string,
    readonly stderr: string = "",
    readonly code: number | null = null,
  ) {
    super(message)
    this.name = "PassError"
  }
}

/** Where the store lives, honouring PASSWORD_STORE_DIR like pass does. */
export function storeDir(): string {
  const fromEnv = process.env.PASSWORD_STORE_DIR
  if (fromEnv && fromEnv.trim()) return fromEnv.replace(/\/+$/, "")
  return join(homedir(), ".password-store")
}

/** Collapse $HOME to `~` for display. */
export function prettyPath(p: string): string {
  const home = homedir()
  return p.startsWith(home) ? "~" + p.slice(home.length) : p
}

const DEFAULT_TIMEOUT_MS = 30_000

interface RunResult {
  stdout: string
  stderr: string
  code: number
}

/**
 * Run `pass` with the given args. `stdin` is piped in when provided.
 *
 * `gpgOpts` is appended to PASSWORD_STORE_GPG_OPTS, which pass forwards to gpg.
 * We use it to probe non-interactively before ever letting a pinentry appear.
 */
async function run(
  args: string[],
  stdin?: string,
  timeoutMs = DEFAULT_TIMEOUT_MS,
  gpgOpts?: string,
): Promise<RunResult> {
  const existingOpts = process.env.PASSWORD_STORE_GPG_OPTS ?? ""
  const proc = spawnCapture(["pass", ...args], {
    stdin,
    env: {
      ...process.env,
      PASSWORD_STORE_DIR: storeDir(),
      ...(gpgOpts ? { PASSWORD_STORE_GPG_OPTS: `${existingOpts} ${gpgOpts}`.trim() } : {}),
    },
  })

  let timedOut = false
  // A non-finite timeout means "wait as long as it takes" (the user is typing
  // a passphrase); setTimeout would otherwise round Infinity down to 1ms.
  const timer = Number.isFinite(timeoutMs)
    ? setTimeout(() => {
        timedOut = true
        proc.kill()
      }, timeoutMs)
    : null

  try {
    const { stdout, stderr, code } = await proc.exited
    if (timedOut) {
      throw new PassError(
        `\`pass ${args[0]}\` timed out after ${Math.round(timeoutMs / 1000)}s — is gpg-agent waiting on a passphrase prompt?`,
        stderr,
        code,
      )
    }
    return { stdout, stderr, code }
  } finally {
    if (timer) clearTimeout(timer)
  }
}

async function runOrThrow(args: string[], stdin?: string, timeoutMs?: number): Promise<string> {
  const { stdout, stderr, code } = await run(args, stdin, timeoutMs)
  if (code !== 0) {
    const detail = stderr.trim() || stdout.trim() || `exit code ${code}`
    throw new PassError(firstLine(detail), stderr, code)
  }
  return stdout
}

function firstLine(s: string): string {
  const line = s.split("\n").find((l) => l.trim().length > 0)
  return (line ?? s).trim()
}

/** True if the `pass` binary is on PATH. */
export async function passAvailable(): Promise<boolean> {
  return which("pass") !== null
}

/** Recursively collect every entry in the store. */
export async function listEntries(): Promise<PassEntry[]> {
  const root = storeDir()
  const out: PassEntry[] = []

  async function walk(dir: string): Promise<void> {
    let items
    try {
      items = await readdir(dir, { withFileTypes: true })
    } catch {
      return
    }
    for (const item of items) {
      if (item.name.startsWith(".")) continue
      const full = join(dir, item.name)
      if (item.isDirectory()) {
        await walk(full)
      } else if (item.isFile() && item.name.endsWith(".gpg")) {
        const rel = relative(root, full).slice(0, -4).split(sep).join("/")
        const lastSlash = rel.lastIndexOf("/")
        let info
        try {
          info = await stat(full)
        } catch {
          continue
        }
        out.push({
          path: rel,
          name: lastSlash === -1 ? rel : rel.slice(lastSlash + 1),
          folder: lastSlash === -1 ? "" : rel.slice(0, lastSlash),
          mtime: info.mtimeMs,
          size: info.size,
        })
      }
    }
  }

  await walk(root)
  out.sort(compareEntries)
  return out
}

/** The name a top-level entry or a whole folder tree sorts under. */
function topSegment(e: PassEntry): string {
  if (e.folder === "") return e.name
  const slash = e.folder.indexOf("/")
  return slash === -1 ? e.folder : e.folder.slice(0, slash)
}

/**
 * Order entries for the grouped list.
 *
 * Sorting on the whole path looks equivalent but isn't: it interleaves a
 * subfolder's entries with its parent's, because "cards/floatr/amex" sorts
 * between "cards/el-rey" and "cards/paynpoint". That splits a folder into
 * several runs, and the list would then emit its header more than once — which
 * collides React keys and garbles the render.
 *
 * So: order by top-level name first, which keeps loose entries interleaved
 * alphabetically with folders the way `pass ls` shows them; then by full folder,
 * which puts a folder's own entries ahead of its subfolders and — the point of
 * all this — guarantees every folder occupies exactly one contiguous run.
 */
export function compareEntries(a: PassEntry, b: PassEntry): number {
  return (
    topSegment(a).localeCompare(topSegment(b)) ||
    a.folder.localeCompare(b.folder) ||
    a.name.localeCompare(b.name)
  )
}

/** True when the store directory exists and is initialised (.gpg-id present). */
export async function storeInitialised(): Promise<boolean> {
  return await fileExists(join(storeDir(), ".gpg-id"))
}

/**
 * Wraps an operation that may need to hand the terminal to a pinentry.
 * The app installs one that suspends and resumes the renderer; without it
 * (tests, non-TTY) the operation just runs.
 */
type TerminalLease = <T>(fn: () => Promise<T>) => Promise<T>

let lease: TerminalLease = (fn) => fn()

export function setTerminalLease(fn: TerminalLease): void {
  lease = fn
}

/** gpg couldn't get a passphrase because no pinentry could be shown. */
function needsPassphrasePrompt(stderr: string): boolean {
  return /no pinentry|inappropriate ioctl|no such file or directory|no secret key|cancell?ed|timeout/i.test(stderr)
}

/**
 * Decrypt an entry.
 *
 * Fast path: probe with `--pinentry-mode error`, which succeeds outright when
 * gpg-agent already has the passphrase cached — the common case, and it never
 * disturbs the screen. If gpg says it needs to prompt, we borrow the terminal
 * (the app suspends the TUI), run for real so pinentry can draw, and restore.
 * The secret still comes back over a pipe, so it never lands on the terminal.
 */
export async function showEntry(path: string): Promise<string> {
  const probe = await run(["show", path], undefined, DEFAULT_TIMEOUT_MS, "--pinentry-mode error")
  if (probe.code === 0) return probe.stdout

  if (!needsPassphrasePrompt(probe.stderr)) {
    throw new PassError(firstLine(probe.stderr.trim() || `exit code ${probe.code}`), probe.stderr, probe.code)
  }

  // Passphrase required — give gpg the terminal. No timeout here: the user is
  // typing, and cutting them off mid-passphrase would be worse than waiting.
  return await lease(async () => {
    const { stdout, stderr, code } = await run(["show", path], undefined, Number.POSITIVE_INFINITY)
    if (code !== 0) {
      const detail = stderr.trim() || `exit code ${code}`
      throw new PassError(
        /no pinentry|inappropriate ioctl|no such file or directory/i.test(detail)
          ? "gpg could not open a passphrase prompt. Set GPG_TTY, or install pinentry-mac and add `pinentry-program /opt/homebrew/bin/pinentry-mac` to ~/.gnupg/gpg-agent.conf"
          : firstLine(detail),
        stderr,
        code,
      )
    }
    return stdout
  })
}

/**
 * Split a decrypted entry into password / fields / notes.
 *
 * Follows the de-facto pass convention: line 1 is the password, subsequent
 * `key: value` lines are fields, anything else is free-form notes.
 */
export function parseEntry(raw: string): ParsedEntry {
  const withoutTrailing = raw.replace(/\n+$/, "")
  const lines = withoutTrailing.split("\n")
  const password = lines[0] ?? ""
  const fields: PassField[] = []
  const noteLines: string[] = []

  for (let i = 1; i < lines.length; i++) {
    const line = lines[i]!
    const match = /^([A-Za-z0-9 _\-.]{1,32}?)\s*:\s*(.*)$/.exec(line)
    if (match && match[2] !== undefined) {
      const key = match[1]!.trim()
      fields.push({ key, value: match[2], secret: isSecretKey(key), line: i + 1 })
    } else if (line.trim().length > 0 || noteLines.length > 0) {
      noteLines.push(line)
    }
  }

  return {
    password,
    fields,
    notes: noteLines.join("\n").replace(/\n+$/, ""),
    raw: withoutTrailing,
  }
}

const SECRET_KEYS = /^(otp|otpauth|secret|token|pin|api[_ -]?key|private[_ -]?key|passphrase|password|recovery)/i

function isSecretKey(key: string): boolean {
  return SECRET_KEYS.test(key.trim())
}

/** Create or overwrite an entry with multi-line content. */
export async function writeEntry(path: string, content: string): Promise<void> {
  const body = content.endsWith("\n") ? content : content + "\n"
  await runOrThrow(["insert", "-m", "-f", path], body)
}

/** Generate a password in place. Returns the generated value. */
export async function generateEntry(path: string, length: number, noSymbols: boolean): Promise<string> {
  const args = ["generate", "-f"]
  if (noSymbols) args.push("-n")
  args.push(path, String(length))
  const out = await runOrThrow(args)
  // `pass generate` echoes the password with ANSI colour; take the last
  // non-empty line and strip escapes.
  const lines = stripAnsi(out)
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
  return lines[lines.length - 1] ?? ""
}

const ANSI_RE = new RegExp("\\u001b\\[[0-9;]*[A-Za-z]", "g")

export function stripAnsi(s: string): string {
  return s.replace(ANSI_RE, "")
}

export async function removeEntry(path: string): Promise<void> {
  await runOrThrow(["rm", "-f", path])
}

export async function renameEntry(from: string, to: string): Promise<void> {
  await runOrThrow(["mv", "-f", from, to])
}

export async function copyEntry(from: string, to: string): Promise<void> {
  await runOrThrow(["cp", "-f", from, to])
}

/**
 * Copy a secret to the clipboard via `pass -c`, which also schedules the
 * 45-second clipboard wipe that pass is careful about.
 * `line` is 1-based: 1 is the password, 2 the first metadata line, etc.
 */
export async function copyToClipboard(path: string, line = 1): Promise<void> {
  await runOrThrow(["show", `-c${line}`, path])
}

/** True when the store is a git repo, so we can surface that in the UI. */
export async function isGitStore(): Promise<boolean> {
  return await fileExists(join(storeDir(), ".git", "HEAD"))
}

/** Validate a name the user typed for a new/renamed entry. Returns an error string or null. */
export function validateEntryName(name: string): string | null {
  const trimmed = name.trim()
  if (!trimmed) return "Name cannot be empty"
  if (trimmed.startsWith("/") || trimmed.startsWith("~")) return "Name must be relative to the store"
  if (trimmed.endsWith("/")) return "Name cannot end with /"
  if (trimmed.includes("//")) return "Name cannot contain //"
  if (/(^|\/)\.\.?(\/|$)/.test(trimmed)) return "Name cannot contain . or .. segments"
  if (/[\x00-\x1f]/.test(trimmed)) return "Name contains control characters"
  return null
}
