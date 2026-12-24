# Handover

Where the work stands and how to carry on. Update it in the PR that changes it, and delete it at launch. The plan is in
[plan.md](plan.md), reasons are in [decisions.md](decisions.md), and paths marked *airport* are in airport at `0631dae`.

## Done, on main

| Part | Tests |
| --- | --- |
| `crates/domain`: rules for tickets, queue, assignments, labels, scratchpad, conversations and identities | 44, one of them random work on a board in memory |
| `crates/host`: git working copies, locks, patches, process runner | 22, on real git repositories |
| `crates/protocol`: wire shapes for all of the above, places and sign-in | 5 |
| `make check`, and the same check in CI | Violations were planted, and each was caught |

Run on Linux only. Nothing has been built or run on macOS yet, and nothing has been tried with real omp or Herdr.

## Open

- **[PR 2](https://github.com/btimothy-har/boathouse/pull/2), a draft: the store, about a third built.** All phase 1
  tables, migrations, places, docks, boats and the change feed work and have 6 tests. Its description lists what is
  missing.
- **Phase 1 has no server and no web app.** Everything after it is untouched.
- **Setup commands for working copies** did not move with the rest. Phase 2 needs them: airport ran one per repository
  after making a copy.

## Next step

Lane 1's first PR, below. It is small, and lane 2 waits for it.

## Lanes

Three sessions can work at once, each in its own worktree and branch. A lane changes only the folders it owns.

**Lane 2 cannot build its views before lane 1's first PR has landed.** The Rust shapes are on main, but the routes are
not decided and there are no TypeScript types. Until then, lane 2 can do the shell, styles, Markdown and drafts. Lane 3
can start at once.

| Lane | Owns | Needs first |
| --- | --- | --- |
| 1. Storage and server | `crates/domain`, `crates/protocol`, `crates/store`, `crates/server`, `crates/boathouse` | Nothing |
| 2. Web app | `web` | Lane 1's first PR, for the views |
| 3. Headless agents | `crates/host`, `crates/engine`, `agents` | Nothing to start. Lane 1's server before agents can be started from the browser |

`crates/engine` is new: the contract as a Rust trait, the shapes an adapter and the server exchange, and the fake
engine. Keeping them out of `crates/protocol` keeps lanes 1 and 3 apart.

### Lane 1: storage and server

1. **First PR: the API outline.** A `docs/api.md` with the routes, and TypeScript types for the shapes in
   `crates/protocol`. Write them by hand in `web/src/wire.ts`, let a Rust test write one example of each shape to
   `web/tests/wire/`, and have the web app's tests read those. That is the one time this lane writes in `web`. The table
   below is a proposal.
2. Finish the store in PR 2.
3. The server: API, sign-in, live feed, allowed host names, request log, daily backup, restore.
4. The binary with the web app embedded. Until lane 2 has something, embed a page that says so.

**Ends with** phase 1's test against the built binary, together with lane 2.

| Route | Answers with |
| --- | --- |
| `POST /api/v1/sign-in-links`, with the person's key | `LinkResponse` |
| `GET /sign-in?t=…` | Uses the link up, sets the cookie, goes to `/` |
| `GET /api/v1/me`, `POST /api/v1/sign-out`, `GET /api/v1/server` | `Me`, nothing, `ServerInfo` |
| `GET` and `POST /api/v1/places` | `PlacesResponse`, `Place` |
| `GET /api/v1/tickets?place=&state=&label=`, `POST /api/v1/tickets` | `TicketsResponse`, `Ticket` |
| `GET` and `PATCH /api/v1/tickets/{number}?place=` | `TicketDetail` |
| `POST /api/v1/tickets/{number}/act?place=` and `/assign?place=` | `Ticket`, `AssignResponse` |
| `GET /api/v1/labels?place=` | `LabelsResponse` |
| `GET /api/v1/conversations?place=`, `POST /api/v1/channels`, `PATCH /api/v1/channels/{id}` | `ConversationsResponse`, `Conversation` |
| `GET` and `POST /api/v1/conversations/{id}/posts`, `POST /api/v1/conversations/{id}/read` | `PostsResponse`, `Post`, nothing |
| `GET /api/v1/changes`, as server-sent events with `Last-Event-ID` | `Change`, or a `resync` |

### Lane 2: web app

1. **First PR:** the shell in Preact and Vite with pnpm, and what needs no API: layout for desktop and phone, styles,
   safe Markdown, drafts that survive a reload. Add its checks to `make check`, so CI's one job covers it.
2. Sign-in, Board, Ticket and Channels against the types from lane 1.
3. The live feed shared across tabs, with a full reload of data on `resync`.

**Ends with** phase 1's test in a real browser at phone size: file a ticket, post in it, and still see both after the
server was killed and started again.

### Lane 3: headless agents

1. **First PR: proof, before any design.** Start real omp through real `herdr-core` with nothing attached, with the
   settings under "Where an agent can stop for a person" in the plan. Cause each stop on purpose and write down what
   happened. If a question gets through that no setting prevents, that changes the plan, so tell the owner.
2. The Herdr module, tested against a stand-in and once against the real core.
3. `crates/engine` with the fake engine, then the omp adapter on the same contract tests.

**Ends with** phase 2's test. It needs lane 1's server. macOS cannot replace the Linux run, because the phase asks for
Linux with only Herdr's core.

### Shared files

| File | Who changes it |
| --- | --- |
| `crates/protocol`, `docs/api.md` | Lane 1 only. The others open an issue or ask |
| `web/src/wire.ts` | Lane 1, in the same PR as the shape |
| `crates/store/migrations` | Lane 1 only. Until launch, edit `0001` instead of adding numbers |
| Root `Cargo.toml` | Any lane, for its own crate and dependencies only |
| `Cargo.lock`, `pnpm-lock.yaml` | Never merge by hand. Take main's copy and run the tool again |
| `Makefile`, `.github/workflows`, `scripts` | Lane 1. Lane 2 adds the web checks once, in its first PR |
| `README.md`, `AGENTS.md`, `docs` | Any lane, for its own part, in the PR that makes it true |

Merge main into your branch before you ask for a merge. Two green PRs can still break each other.

## Where each remaining part comes from

| Part | In airport |
| --- | --- |
| Ticket queries, updates, labels, waits, links | `server/src/tickets/{store,updates,metadata,links,filters,release}.rs`, tests in `store_tests.rs` |
| Scratchpad and its search | `server/src/scratchpad/store.rs`. Its `fuzzy_matcher_parity` test comes with it |
| Sign-in | `server/src/auth/{routes,store}.rs`, `server/tests/auth.test.ts` |
| Live feed | `server/src/{events,connections,routes}.rs`, `server/tests/events-*.test.ts`. Read from the store, not from memory |
| Backup, request log | `server/src/{backup,log}.rs`, `server/tests/backup.test.ts` |
| Web shell, live feed across tabs, Markdown, drafts | Branch `feat/web-shell-workspace`, commit `294c7f5b`, `web/` and `server/src/web.rs`. Never merged. Copy files, don't merge |
| Asks and archiving | Branch `feat/server-workspace-actions`, commit `0ac158a3`. Copy the rules only |
| Herdr client and types | `crates/machine/src/herdr`. Leave out `crates/machine/src/herdr_app.rs` |
| Herdr's state feed | `server/src/machine/{feed,live}.rs`. Stand-ins: `server/tests/{herdr-standin,herdr-shim}.ts` |
| Launch, stop, close, taking sessions back | `server/src/machine/{new_flight,start_flight,launch,launch_files,close,reconcile}.rs` |
| Setup command for a working copy | `crates/machine/src/copies/mod.rs`, `setup_rollback_tests.rs` |
| omp's flags, settings and transcripts | `crates/machine/src/{launch,transcripts,sessions_format}.rs`, `omp-session/flight/flight.yml`, `omp-session/controller/{controller.sh,controller.yml}` |
| What the omp extension does today | `omp-session/{shared,flight,controller}`. `server-mailbox.ts`, `turns.ts` and `compaction.ts` matter most |
| Docks, Boats, agents, sessions | `server/src/agents` |
| Checker | `server/src/machine/{checker,checker_config,checker_path}.rs`, `omp-session/checker/checker.yml` |
| Float plans | `server/src/plans`, `server/src/machine/plan_*.rs`, `crates/machine/src/plan_format.rs` |

## Traps

- **Three airport ticket bugs were reproduced on its real server.** They are fixed here by design, so don't port
  them back with the queries:
  1. A released ticket took its old rank beside another, so two were first. Write the whole queue that `arrange`
     returns. The database refuses equal ranks too, so move ranks out of the way before writing them.
  2. A note on a "claimed" ticket that had just been released claimed it for the writer. Never turn a state in a request
     into an action.
  3. A failed delivery did not undo its assignment once any other ticket had moved. Compare the assignment's serial,
     never `updated_at`.
- **A restored backup makes old cursors look valid again.** After a restore, set the `changes` sequence past any id a
  client may hold, and `changes_pruned_through` with it. Then every client reads everything again.
- **Notify after the commit, and read the feed from the table.** Airport sent events from memory, and two writes could
  arrive the wrong way round.
- **A timeout has to stop the whole process group.** Airport stopped only the program, so its children went on writing
  into a folder being removed. In a container without an init process, dead children linger and the stop takes its full
  grace period. That is why that test sets a short one.
- **One host test skips part of itself as root,** because root ignores folder permissions. Run it as a normal user too.
- **macOS has never run this.** Its temporary folder is behind a link, so expect paths that git reports to differ from
  the ones a test made.
- **Lock files hold the versions airport used.** A plain `cargo update` moves them all. Update one package at a time.
- **`rustup` downloads the pinned toolchain** the first time a command runs in this folder.
- **Place names are paths,** so a place goes in the query of a URL and not in its path.
