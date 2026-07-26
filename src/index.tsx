import { createCliRenderer } from "@opentui/core"
import { createRoot } from "@opentui/react"
import { App } from "./app.tsx"
import { c } from "./theme.ts"
import { passAvailable, prettyPath, storeDir } from "./pass.ts"
import { spawnCapture } from "./spawn.ts"

if (!(await passAvailable())) {
  process.stderr.write(
    "passr: `pass` was not found on your PATH.\n" +
      "passr is a front-end for the standard unix password manager — install it first:\n" +
      "  brew install pass      # macOS\n" +
      "  apt install pass       # Debian/Ubuntu\n",
  )
  process.exit(1)
}

if (process.argv.includes("--help") || process.argv.includes("-h")) {
  process.stdout.write(
    `passr — a TUI for pass\n\n` +
      `usage: passr\n\n` +
      `Reads the store at ${prettyPath(storeDir())}\n` +
      `(override with PASSWORD_STORE_DIR).\n\n` +
      `Every read and write goes through the \`pass\` CLI.\n` +
      `Press ? inside the app for keybindings.\n`,
  )
  process.exit(0)
}

// pinentry needs to know which terminal to draw on. Most shells set this in
// their rc file; if yours doesn't, work it out before we take over the screen.
if (!process.env.GPG_TTY && process.stdout.isTTY) {
  try {
    const { stdout, code } = await spawnCapture(["tty"], { stdin: "inherit", ignoreStderr: true }).exited
    if (code === 0 && stdout.trim().startsWith("/dev/")) process.env.GPG_TTY = stdout.trim()
  } catch {
    // Not fatal — gpg may still find a pinentry on its own.
  }
}

const renderer = await createCliRenderer({
  exitOnCtrlC: true,
  targetFps: 30,
  backgroundColor: c.panel,
})

createRoot(renderer).render(<App />)
