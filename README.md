# Boathouse

Boathouse runs a crew of coding agents on one repository and gives you one place to steer them. You file tickets, a
Dockmaster hands them out, and each Skipper works alone in its own copy of the repository, called a Boat. Agents run
headless. You follow them in the browser and talk to them there or in your terminal.

**It does not run yet.** This repository is being built in phases towards one launch version that installs as a single
binary. It takes the parts of [airport](https://github.com/btimothy-har/airport) that held up and rebuilds the rest.

## What is here

| Folder | What it does | State |
| --- | --- | --- |
| `crates/domain` | The rules for tickets, the scratchpad and identities. No IO, no clock, no dependencies. | Built |
| `crates/host` | Git working copies, locks, patches and processes on the machine where agents run. | Built, except its Herdr module |
| `crates/protocol` | The shapes that cross the wire. | Tickets, conversations, scratchpad, places and changes |
| `crates/store` | SQLite, numbered migrations, the change feed, backup and restore. | Built for the first phase |
| `crates/server` | The HTTP API, sign-in and the live feed, with the web app inside. | Built for the first phase, and starts agents |
| `crates/boathouse` | The one binary: server and command line. | Built for the first phase |
| `web` | Board, conversations, agents and sessions in the browser. | Sign-in, Board, tickets and channels |
| `agents` | One adapter per engine. | Not built, see [agents](agents/README.md) |

## Working on it

You need Rust through `rustup`, which picks up the pinned version by itself, git, Node 22.12 or newer, pnpm, and Chrome
or another browser of its family for the tests.

```sh
make check   # layout, format, lint and tests: what CI runs
make layout  # only the boundaries between the folders
make web     # only the web app
make adapter # only the engines' adapters
make build   # the binary with the web app inside, in target/release/boathouse
make wire    # after changing crates/protocol: the examples the web app's types are checked against
```

To try it without touching a real store:

```sh
export BOATHOUSE_HOME=$(mktemp -d)
target/release/boathouse serve    # in one terminal
target/release/boathouse open     # in another with the same BOATHOUSE_HOME: signs your browser in
target/release/boathouse dock     # there too: talks to this repository's Dockmaster
```

`boathouse help` lists the other commands.

[docs/plan.md](docs/plan.md) has the phases and the design, and [docs/handover.md](docs/handover.md) says where the work
stands. [AGENTS.md](AGENTS.md) holds the rules of the layout and the glossary, and
[docs/decisions.md](docs/decisions.md) says why things are the way they are.

## Licence

MIT
