/**
 * Builds a throwaway GPG home and password store before the suite runs, then
 * points GNUPGHOME / PASSWORD_STORE_DIR at them.
 *
 * The test key deliberately has an empty passphrase so decryption never needs a
 * pinentry — that keeps the suite hermetic and stops it touching the real store
 * or the real gpg-agent.
 *
 * Set PASSR_TEST_USE_EXISTING_STORE=1 to skip all of this and use whatever
 * GNUPGHOME / PASSWORD_STORE_DIR are already in the environment (benchmarks
 * bring their own, much larger, prebuilt store).
 */
import { chmodSync, mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"

const TEST_UID = "passr-test-key"

async function sh(cmd: string[], stdin?: string): Promise<string> {
  const proc = Bun.spawn(cmd, {
    stdin: stdin === undefined ? "ignore" : new TextEncoder().encode(stdin),
    stdout: "pipe",
    stderr: "pipe",
    env: process.env as Record<string, string>,
  })
  const [out, err, code] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
    proc.exited,
  ])
  if (code !== 0) throw new Error(`${cmd.join(" ")} failed (${code}): ${err}`)
  return out
}

if (process.env.PASSR_TEST_USE_EXISTING_STORE !== "1") {
  const root = mkdtempSync(join(tmpdir(), "passr-test-"))
  const gnupgHome = join(root, "gnupg")

  process.env.GNUPGHOME = gnupgHome
  process.env.PASSWORD_STORE_DIR = join(root, "store")
  delete process.env.PASSWORD_STORE_GPG_OPTS

  Bun.spawnSync(["mkdir", "-p", gnupgHome])
  chmodSync(gnupgHome, 0o700)

  await sh([
    "gpg",
    "--batch",
    "--yes",
    "--passphrase",
    "",
    "--quick-generate-key",
    TEST_UID,
    "default",
    "default",
    "never",
  ])

  await sh(["pass", "init", TEST_UID])
  await sh(["pass", "insert", "-m", "-f", "aws/prod"], "letmein-aws\nusername: root\nnote: demo entry\n")
  await sh(["pass", "insert", "-m", "-f", "banking/chase"], "topsecret\nurl: https://bank.example\n")
  await sh(["pass", "insert", "-m", "-f", "email"], "p4ssw0rd\n")
  await sh(["pass", "insert", "-m", "-f", "github/personal"], "hunter2-demo\nurl: https://github.com\nusername: wes\n")
  await sh(["pass", "insert", "-m", "-f", "github/work"], "sw0rdfish\nusername: admin\n")

  process.on("exit", () => {
    // Stop the throwaway agent before deleting its socket directory.
    Bun.spawnSync(["gpgconf", "--homedir", gnupgHome, "--kill", "gpg-agent"])
    rmSync(root, { recursive: true, force: true })
  })
}
