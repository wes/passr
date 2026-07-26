/**
 * Clipboard for non-password field values.
 *
 * The password itself always goes through `pass show -c`, which owns the
 * copy *and* the 45-second wipe. Metadata values can't use that path because
 * `pass -c<n>` copies the whole `key: value` line, so we copy the bare value
 * here and reproduce the same auto-clear behaviour.
 */
import { spawnCapture } from "./spawn.ts"

export const CLIP_TTL_SECONDS = 45

interface ClipTool {
  copy: string[]
  paste: string[] | null
}

function tool(): ClipTool | null {
  if (process.platform === "darwin") {
    return { copy: ["pbcopy"], paste: ["pbpaste"] }
  }
  if (process.env.WAYLAND_DISPLAY) {
    return { copy: ["wl-copy"], paste: ["wl-paste", "-n"] }
  }
  if (process.env.DISPLAY) {
    return { copy: ["xclip", "-selection", "clipboard"], paste: ["xclip", "-selection", "clipboard", "-o"] }
  }
  return null
}

async function write(text: string): Promise<void> {
  const t = tool()
  if (!t) throw new Error("no clipboard tool available (need pbcopy, wl-copy or xclip)")
  const { stderr, code } = await spawnCapture(t.copy, { stdin: text }).exited
  if (code !== 0) {
    throw new Error(stderr.trim() || `${t.copy[0]} exited ${code}`)
  }
}

async function read(): Promise<string | null> {
  const t = tool()
  if (!t?.paste) return null
  try {
    const { stdout, code } = await spawnCapture(t.paste, { ignoreStderr: true }).exited
    return code === 0 ? stdout : null
  } catch {
    return null
  }
}

let pendingClear: ReturnType<typeof setTimeout> | null = null

/**
 * Copy `text`, then clear the clipboard after CLIP_TTL_SECONDS — but only if
 * the clipboard still holds what we put there, so we never clobber something
 * the user copied in the meantime.
 */
export async function copyEphemeral(text: string): Promise<void> {
  await write(text)

  if (pendingClear) clearTimeout(pendingClear)
  pendingClear = setTimeout(() => {
    pendingClear = null
    void (async () => {
      const current = await read()
      if (current === null || current === text) {
        try {
          await write("")
        } catch {
          /* the terminal may be gone by now; nothing useful to do */
        }
      }
    })()
  }, CLIP_TTL_SECONDS * 1000)
  // Don't hold the process open just for the wipe timer.
  pendingClear.unref?.()
}

/** Cancel a pending wipe (used on quit so we don't linger). */
export function cancelPendingClear(): void {
  if (pendingClear) {
    clearTimeout(pendingClear)
    pendingClear = null
  }
}
