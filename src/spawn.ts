/**
 * Process helpers built on `node:child_process`.
 *
 * passr ships as a bundle that has to run on plain Node (that's what
 * `npm i -g passr-tui` gives you), so nothing here may reach for a `Bun.*`
 * global — Bun runs these node APIs natively, Node does not run Bun's.
 */
import { spawn } from "node:child_process"
import { accessSync, constants } from "node:fs"
import { stat } from "node:fs/promises"
import { delimiter, join } from "node:path"

export interface SpawnResult {
  stdout: string
  stderr: string
  /** Exit code, or 128+signal when the process was killed. */
  code: number
}

export interface SpawnOptions {
  /** A string is piped in; "inherit" hands over our stdin; omitted closes it. */
  stdin?: string | "inherit"
  env?: NodeJS.ProcessEnv
  /** Discard stderr instead of capturing it. */
  ignoreStderr?: boolean
}

export interface RunningProcess {
  exited: Promise<SpawnResult>
  kill(): void
}

/** Spawn `cmd`, capturing stdout/stderr as text. Never rejects for a non-zero exit. */
export function spawnCapture(cmd: string[], opts: SpawnOptions = {}): RunningProcess {
  const [file, ...args] = cmd
  if (!file) throw new Error("spawnCapture: empty command")

  const child = spawn(file, args, {
    stdio: [opts.stdin === undefined ? "ignore" : opts.stdin === "inherit" ? "inherit" : "pipe", "pipe", opts.ignoreStderr ? "ignore" : "pipe"],
    env: opts.env ?? process.env,
  })

  const out: Buffer[] = []
  const err: Buffer[] = []
  child.stdout?.on("data", (chunk: Buffer) => out.push(chunk))
  child.stderr?.on("data", (chunk: Buffer) => err.push(chunk))

  if (typeof opts.stdin === "string" && child.stdin) {
    // The child may exit before reading everything (`pass` on a bad path, say);
    // an unhandled EPIPE here would take the whole app down.
    child.stdin.on("error", () => {})
    child.stdin.end(opts.stdin)
  }

  const exited = new Promise<SpawnResult>((resolve, reject) => {
    child.on("error", reject)
    child.on("close", (code, signal) => {
      resolve({
        stdout: Buffer.concat(out).toString(),
        stderr: Buffer.concat(err).toString(),
        code: code ?? (signal ? 128 : 1),
      })
    })
  })

  return { exited, kill: () => child.kill() }
}

/** Absolute path of `bin` on PATH, or null. */
export function which(bin: string): string | null {
  for (const dir of (process.env.PATH ?? "").split(delimiter)) {
    if (!dir) continue
    const full = join(dir, bin)
    try {
      accessSync(full, constants.X_OK)
      return full
    } catch {
      // Not here, or not executable — keep looking.
    }
  }
  return null
}

/** True when `path` exists and is a regular file. */
export async function fileExists(path: string): Promise<boolean> {
  try {
    return (await stat(path)).isFile()
  } catch {
    return false
  }
}
