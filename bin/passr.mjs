#!/usr/bin/env node
/**
 * Launcher.
 *
 * passr's renderer is OpenTUI, whose native core is reached through Bun's FFI —
 * Node's own `node:ffi` is still experimental, so the app itself has to run
 * under Bun. This shim is the part npm installs a `passr` symlink to: it finds
 * a Bun to run with, preferring one you already have, and falls back to the
 * copy npm installed as a dependency. Nothing else lives here.
 */
import { spawnSync } from "node:child_process"
import { accessSync, constants } from "node:fs"
import { createRequire } from "node:module"
import { delimiter, dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

const here = dirname(fileURLToPath(import.meta.url))
const entry = join(here, "..", "dist", "passr.js")

function executable(path) {
  try {
    accessSync(path, constants.X_OK)
    return path
  } catch {
    return null
  }
}

function onPath(bin) {
  for (const dir of (process.env.PATH ?? "").split(delimiter)) {
    if (!dir) continue
    const found = executable(join(dir, bin))
    if (found) return found
  }
  return null
}

/** The `bun` npm package ships the real binary as bin/bun.exe on every platform. */
function fromDependency() {
  try {
    return executable(createRequire(import.meta.url).resolve("bun/bin/bun.exe"))
  } catch {
    return null
  }
}

const bun =
  (process.env.PASSR_BUN && executable(process.env.PASSR_BUN)) || onPath("bun") || fromDependency()

if (!bun) {
  process.stderr.write(
    "passr: could not find a Bun runtime to run under.\n" +
      "Install Bun (https://bun.sh) — `curl -fsSL https://bun.sh/install | bash` —\n" +
      "or reinstall passr so its bundled copy of Bun comes along.\n",
  )
  process.exit(1)
}

// Let the child own Ctrl+C: it exits on it and restores the terminal. Without
// this the shim would die first and leave the TUI drawing into a dead parent.
process.on("SIGINT", () => {})
process.on("SIGTERM", () => {})

const result = spawnSync(bun, [entry, ...process.argv.slice(2)], { stdio: "inherit" })

if (result.error) {
  process.stderr.write(`passr: failed to start (${result.error.message})\n`)
  process.exit(1)
}
process.exit(result.status ?? 1)
