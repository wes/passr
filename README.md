# passr

A terminal UI for [`pass`](https://www.passwordstore.org/), the standard unix password manager. Built with TypeScript, [OpenTUI](https://github.com/anomalyco/opentui) and React, running on [Bun](https://bun.sh).  passr is a front-end and nothing more. It stores nothing, caches nothing on disk, and implements no cryptography — every read and every write shells out to `pass`, so your store stays exactly as `pass`, `git`, and every other pass client expect it.


