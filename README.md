# Hopper

Hopper is an autonomous software factory for your own machine. It takes work from a conversation to a merged pull
request, with a crew of coding agents that plan, build and check each change.

- **One conversation.** Give it work and follow along in the browser or the terminal.
- **Parallel by default.** Agents work side by side, each in its own copy of the repository.
- **Verification engineering first.** Every plan settles how the work will be proven before it is built, then a fresh
  pair of eyes proves it.
- **Headless.** It runs omp or Claude Code with the models you choose, and keeps going when you close the browser.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/btimothy-har/hopper/main/scripts/install.sh | sh
```

On macOS with Apple silicon and on Linux, this checks the download, puts `hopper` in `~/.local/bin` and starts its server,
now and at every login. `hopper upgrade` brings it up to date. It needs git, Herdr's core, and omp or Claude Code signed
in.

### From source

Building needs Rust (`rustup`), Node 22.12 or newer and pnpm.

```sh
git clone https://github.com/btimothy-har/hopper
cd hopper
make build
export PATH="$PWD/target/release:$PATH"
hopper serve
```

## Quick start

From the repository to work on, after a build from source in a second terminal with the same `PATH`:

```sh
hopper web     # opens the web app, signed in
hopper open    # or work with it in the terminal
```

## Documentation

- [Plan](docs/plan.md): the design, and what is left to do
- [Decisions](docs/decisions.md): why it works the way it does
- [Working on Hopper](AGENTS.md): layout, checks and glossary

## Licence

MIT
