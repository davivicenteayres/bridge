# Bridge

**All your agents, on all your computers.**

In development. Not released yet.

Bridge shows the coding agents (Claude Code background sessions) running on each of your computers, starts and stops agents there, and moves an agent from one computer to another with its conversation and its code changes.

- **Agents:** who is running on each computer, on what, and whether it is working, resting or needs you.
- **Bridge:** bring an agent to this computer or send it to another one. It picks up where it stopped.
- **Presets:** the roles you use, with their model, effort, tools and permissions.
- **Requests:** a build an agent asks for only runs after you confirm it.

[Kiwi Channels](https://channels.kiwiinit.com) is optional. Without it, Bridge works and just doesn't show each agent's channel.

## What is here

| Folder | What it is |
|---|---|
| `Sources`, `Tests`, `Packages` | Bridge for Mac, in Swift |
| `tauri` | Bridge for Windows, in Rust and TypeScript |
| `tauri/host` | `bridge-host`, which connects your computers to each other, on Linux too |
| `tauri/fake-accounts` | A stand-in accounts server, for the tests only |

The accounts server is not in this repository. An app built from here opens without sign-in; to connect it to a server, set its address in `KIWIBRIDGE_ACCOUNTS` when you build.

## Build and test

**On a Mac:** macOS 26, Xcode 26 or newer, and Rust from [`rustup`](https://rustup.rs).

```sh
swift build
swift test
scripts/build-app.sh
open "build/app.noindex/Bridge.app"
```

**On Windows:** Rust from `rustup`, and [`bun`](https://bun.sh).

```sh
cd tauri
bun install --frozen-lockfile
bun run check
cargo test --workspace --locked
bun run tauri build
```

The tests don't talk to any other computer.

## Look around without touching anything

With `--demo`, Bridge opens with made-up data and touches no computer:

```sh
open "build/app.noindex/Bridge.app" --args --demo
```

`--section agents|bridge|presets|requests|history|settings` opens a given tab.

## More

- What protects you, and where the limits are: [`SECURITY.md`](SECURITY.md).
- The rules for changing the code, for people and agents: [`AGENTS.md`](AGENTS.md).

## License

No license yet: you can read the code, but not reuse it.
