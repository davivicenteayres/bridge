# AGENTS.md

The rules of this repository, for people and agents. CI checks most of them, and review checks the rest.

## Code

- **No comments.** Context goes in the commit and the pull request. Two exceptions: inside a `catch`, to say why the error is ignored, and the `// SAFETY:` of an `unsafe` block.
- **Swift:** Swift 6 with strict concurrency. Not allowed: `Any`, `try!`, `as!`, `@unchecked Sendable`, `nonisolated(unsafe)`, `@preconcurrency`, or anything that silences a tool. It passes `swift format lint --strict`. JSON becomes a `struct`.
- **Rust:** `unsafe` only in `tauri/win-sys`, one operation per block, with a `// SAFETY:` and a test. Outside tests, no `unwrap`, `expect`, `panic!`, `todo!` or `dbg!`. No `#[allow]`, `#[expect]` or `#[rustfmt::skip]`.
- **TypeScript:** `strict`, no `any`, no `!` to drop a `null`, and no directives that silence a tool. What comes from the core arrives as `unknown` and is checked.
- **Text from outside is checked** before it goes into a command or a path. What protects people is in [`SECURITY.md`](SECURITY.md), and a change that touches it updates that file in the same pull request.
- **Screens:** colors, corners and sizes live only in `tauri/src/design/tokens.css`. The Mac and Windows apps look the same and say the same; the shared examples are in `Tests/shared`.
- **Screen text lives in Portuguese today; English is coming.** Keep it short and plain.
- **One `.setup` only** in the Windows app: a second one replaces the first.
- **Window permissions:** `capabilities/default.json` stays empty. A new permission, plugin or address updates `SECURITY.md` in the same pull request.

## Tests

- No network and no windows. Processes, the other computer, Touch ID and Windows Hello come in as fakes.
- The stand-in accounts server (`tauri/fake-accounts`) never ships in the app: CI refuses it. The same goes for the open relay (`tauri/host/examples/open_relay.rs`).
- **Two houses** (`.github/workflows/two-houses.yml`) opens a real Windows program and a real Linux one in two separate networks and joins them. It runs when the engine, or anything it is built from, changes, and only on a CI machine. It stays out of `ci-ok`, because it installs a Linux from the internet. **When it runs, the reviewer waits for it to be green on the final commit:** `merge-pr.sh` does not.
- **Mac and Linux** (`.github/workflows/mac-and-linux.yml`) does the same with a real Mac program and a real Linux one. "Direct" is counted on the wire: 3 MB of code must cross the direct road, and at most 100 KB may go by the relay, because the start of each connection also goes there. Run it by hand with `breaks` set to `direct`, `relay` or `open` after changing how it measures: each must fail. The router and the internet are imitated, and both programs share one machine. Only the Linux is behind the router; the Mac has a firewall. The same rule holds: outside `ci-ok`, green on the final commit.
- Every change comes with its check. A bug is fixed with a test that failed before.
- **A spec never waits for a test on the owner's own computers.** What virtual machines and clean machines prove is enough, once someone has read the log and seen the proof reach its end. Write down what was imitated. An error found in real use comes back as a bug.
- **A screen change on Windows** is approved by someone who looked at the `tauri / smoke` picture of that exact commit.
- **Weight on Windows:** memory and size stay within `scripts/regua-windows.json`. Whoever changes the baseline says why in the pull request.

## Dependencies

Versions are fixed, with `--locked` and `--frozen-lockfile`. A new dependency is explained in the pull request. `cargo deny` refuses RustSec advisories and licenses outside the list; an exception carries its reason.

## Branches, commits and merging

- One branch, one pull request, from a recent `main`. If `main` moved, merge it into the branch.
- Not allowed: force-push, rebase, `--no-verify`, `[skip ci]`, or merging with `ci-ok` red.
- Merge with `scripts/merge-pr.sh <PR> <full sha>`, which checks the reviewed commit. `main` only takes squash merges.
- Actions are pinned by SHA.
- **CI uses no secrets and never talks to anyone's computer:** no `ssh`, no `KIWIBRIDGE_LIVE`.
- **Authorship:** a commit made by an agent ends with `Agent: {model} on behalf of {handle}`, and CI checks it. A pull request's description starts with the same line.

## This repository is public

- No personal or work data in code, tests, pictures, commits or pull requests: names, e-mails, IPs, paths to credentials, companies or projects. Use generic names, like `/Users/dev` and `side-project`.
- No credentials in the repository.

## Someone else's machine

Anything that changes the machine, or reaches outside this folder, asks its owner first.

If there is an `AGENTS.local.md` in this folder, read it too. It never goes into git.
