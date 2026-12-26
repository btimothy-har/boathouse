# Hopper

Hopper runs a crew of coding agents on one repository and gives you one place to steer them. You file tickets, a
Foreman hands them out, and each Operator works alone in its own copy of the repository, called a Job. Agents run
headless. You follow them in the browser and talk to them there or in your terminal.

**There is no release yet.** It runs from a local build, on macOS and Linux, and is being tried before the first one. It
takes the parts of [airport](https://github.com/btimothy-har/airport) that held up and rebuilds the rest.

## What is here

| Folder | What it does |
| --- | --- |
| `crates/domain` | The rules for tickets, posts, agents, Plans and the scratchpad. No IO, no clock, no dependencies |
| `crates/host` | The machine where agents run: git working copies, locks, processes and terminals |
| `crates/engine` | The contract between the server and an engine, the agents' tools, the code rules and skills, and a scripted engine for tests |
| `crates/protocol` | The shapes that cross the wire |
| `crates/store` | SQLite, numbered migrations, the change feed, backup and restore |
| `crates/server` | The HTTP API, sign-in, the live feed and running the agents, with the web app inside |
| `crates/hopper` | The one binary: server, command line, install and upgrade |
| `web` | Channels, tickets, the Board and agents in the browser |
| `agents` | One folder per engine. omp is the first and Claude Code the second, see [agents](agents/README.md) |

## Working on it

You need Rust through `rustup`, which picks up the pinned version by itself, git, Node 22.12 or newer, pnpm, and Chrome
or another browser of its family for the tests.

```sh
make check   # layout, format, lint and tests: what CI runs
make layout  # only the boundaries between the folders
make web     # only the web app
make adapter # only the engines' adapters
make build   # the binary with the web app inside, in target/release/hopper
make release # the release file for this machine, in target/release-files. Uploads nothing
make wire    # after changing crates/protocol: the examples the web app's types are checked against
```

To try it without touching a real store:

```sh
export HOPPER_HOME=$(mktemp -d)
target/release/hopper serve    # in one terminal
target/release/hopper web      # in another with the same HOPPER_HOME: signs your browser in
target/release/hopper open     # there too: talks to this repository's Foreman
```

`hopper help` lists the other commands. To work on the web app, run `pnpm dev` in `web`, which uses the server at
port 7430, and sign in with the link from `hopper link http://localhost:5173`. `pnpm prototype` there shows it on
made-up data.

[docs/plan.md](docs/plan.md) has the phases and the design, and [docs/handover.md](docs/handover.md) says where the work
stands. [AGENTS.md](AGENTS.md) holds the rules of the layout and the glossary, and
[docs/decisions.md](docs/decisions.md) says why things are the way they are.

## Licence

MIT
