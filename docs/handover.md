# Handover

Where the work stands and how to carry on. Update it in the PR that changes it, and delete it at launch. The plan is in
[plan.md](plan.md), reasons are in [decisions.md](decisions.md), and paths marked *airport* are in airport at `0631dae`.

## Done, on main

| Part | Tests |
| --- | --- |
| `crates/domain`: rules for tickets, queue, assignments, labels, scratchpad, conversations, deliveries, identities and Float plans | 69, two of them random work: on a board in memory, and on a plan |
| `crates/host`: finding a place's repository, git working copies, their set-up commands, locks, patches, process runner | 30, on real git repositories |
| `crates/host`: the person's shell environment (`shell`), and an engine's files on disk (`unpack`) | 7 |
| `crates/host`: agent sessions in Herdr's core (`terminals`), and the launcher that starts an engine (`hold`) | 20 against a stand-in core and real processes, and 3 in a real core |
| Install, upgrade and uninstall: `crates/boathouse/src/install.rs`, and `crates/host` (`service`) for launchd and systemd | 2 with the system's own login service, 3 on its files and 1 on downloads. CI skips the first 2 where its user has no such service |
| `crates/engine`: the engine contract, what a session and the server exchange, and the agents' tools. [engines.md](engines.md) | 8 |
| `crates/engine/fake`: a scripted engine, a stand-in for the server, and the tests every engine must pass | 20, on the fake engine in a terminal |
| `agents/omp`: the omp engine, in two halves. [agents/README.md](../agents/README.md) | The same 20 and more of its own on real omp with a stand-in model, 10 in the built server and a real core, and 6 on the recipe. CI skips those that need omp |
| `crates/host/rig`: the built server in a real core with nobody attached, the tests of phases 2 and 3, an upgrade, a core that has to be started again, a person at the terminal and in a workspace, and what each role may write | 7, with the fake engine. omp runs the same ones |
| `crates/protocol`: wire shapes for all of the above, places and sign-in | 6 |
| `crates/store`: everything phase 1 keeps, plus the scratchpad, credentials, backup, restore, sessions, receipts, the life of an agent and Float plans | 63. One runs random work on the store and on the rules side by side, one makes every write fail at every table it touches |
| `crates/server` and `crates/boathouse`: the API, sign-in, live feed, host names, request log, daily backup, restore, running the agents, checking plans, and the web app inside | 24, fifteen of them on the crew with a machine in memory, and 47 that run the built binary. One kills it three times while eight clients write, ten are about agents and five about Float plans, on the fake engine or on what a session sends |
| [api.md](api.md): the routes. `web/src/wire.ts`: the shapes in TypeScript | Checked against examples that Rust writes |
| `web`: sign-in, Board, Ticket, Channels and the live feed shared across tabs, for desktop and phone | 91, and 31 in a real browser at both sizes, against a stand-in server |
| Phase 1's test: `web/tests/real`, the built binary in a real browser at both sizes. The server is killed during five posts, and a backup is put back | 5 |
| `make check`, and the same check in CI | Violations were planted, and each was caught |

`make check` passes on Linux and on macOS (Apple silicon). Real omp runs under the real core
with nobody attached on both. [headless-proof.md](headless-proof.md) is how that was tried first, on macOS.

## Open

**The web app is built out again,** in the style of Slack, by the owner's word on 25 December 2026. What they settled:

- **Each Dock is a category in the sidebar,** with one fixed `general` channel as the catch-all.
- **Only the person creates channels.**
- **A post in a channel never cuts into the Dockmaster's turn.** It joins the line that counts ticket updates, the
  person's first, and stays open until the Dockmaster answered it (decision 67). The app shows which are,
  on the post and beside the channel.

Stop stays a button. **The terminal is the direct line to an agent,** so the app has none (decision 66).

**Working in a terminal stays,** and follows airport. [terminal.md](terminal.md) compares the two, lists what has to
change, and starts with six questions for the owner. Steps 1 to 6 of its list are done: lane 3 did steps 1 and 2
(decisions 60 and 62), and lane 1 step 3, how a Dockmaster hears of its tickets (decision 59), and steps 4 (decisions 44
and 50), 5 (decision 61) and 6 (decision 63).
Who merges, and when, is decision 71. It was tried on DeepSeek in throwaway repositories without GitHub, so with no real
pull request, build or protected branch. What an agent hears after a compaction is decision 64. Step 7 went through on Sonnet 5.6 at medium effort on
25 December 2026, on macOS and without a remote: a question, a held plan and two changes typed to the Skipper. Step 8,
the Dockmaster's own checkout, waits for the owner.

Their latest answers:

- **A command attaches to an agent's terminal,** since Herdr's window does not show it.
- **Few instructions.** Airport's long prompts and skills are not taken over.
- **Tickets are the forum** in which the Dockmaster and the Skippers work things out.
- **MCP servers and omp extensions are not loaded** for Boathouse's agents, for now. They are meant to be allowed
  later, and how is still open: both can open a dialog that waits for ever, and no setting limits it. Skills, rules,
  sign-ins and models stay the person's.
- **Runs on a real model use DeepSeek through OpenRouter,** and no dearer model without asking.
- **Publishing or releasing anything needs a separate yes.**

## Next step

Phase 6, acceptance: the checklist in [plan.md](plan.md), on local builds. It ends with the owner trying one. The release
is phase 7 and comes last: the workflow, the first release, and installing from it. Install and upgrade are built already.

Lane 1: runs on a real model. Three tickets went through, the last one typed in a terminal.
Lane 2: the web app in the style of Slack. The sidebar, Stop in a channel, open posts and
leaving direct lines out are done (decisions 65 to 67). Next: what the owner finds when they use it.
Lane 3: step 8 of [terminal.md](terminal.md). Done: settings for each role (decision 68), and the Dockmaster's own
checkout (decision 69), kept current (decision 70). Next, what the prompt says about subagents.

Open on the checklist: a planted bug on a real model (2), the night (3), the guesses (4), a real phone (5), the same Mac
as airport (7), the README (9) and the owner's try (10). Item 6 passes with trial versions.

## Lanes

Three sessions can work at once, each in its own worktree and branch. A lane changes only the folders it owns.

All three can start. The routes are in [api.md](api.md) and their shapes in `web/src/wire.ts`.

| Lane | Owns | Needs first |
| --- | --- | --- |
| 1. Storage and server | `crates/domain`, `crates/protocol`, `crates/store`, `crates/server`, `crates/boathouse` | Nothing |
| 2. Web app | `web` | Nothing to start. Lane 1's server for a real run |
| 3. Headless agents | `crates/host`, `crates/engine`, `agents` | Nothing to start. Lane 1's server before agents can be started from the browser |

`crates/engine` holds the contract as a Rust trait, the shapes an adapter and the server exchange, and the fake
engine. Keeping them out of `crates/protocol` keeps lanes 1 and 3 apart.

### Lane 1: storage and server

1. The API outline: **done**, in [api.md](api.md). After changing a shape, run `make wire` and make
   `web/src/wire.ts` match.
2. The store: **done**.
3. The server: **done**.
4. The binary with the web app embedded: **done**. Built without the web app, it shows a page that says so.
5. **Taken: the server side of phase 3.** Done: sessions, posts with their receipts, answers that come back by
   themselves, direct lines, the `/agent/v1/` routes in [engines.md](engines.md) and the tools. Reading a session too.
6. **Taken: the server side of phase 2,** since phase 3 needs running agents and no lane had it. Routes to start, stop
   and close an agent, taking sessions back after a restart, the terminal's screen and keys, and the binary's subcommand
   for the launcher, `boathouse_host::hold`: **done**, in `crates/server/src/{crew,machine}.rs`. The calls into Herdr
   and the engines stay with lane 3. Tried by hand in a real core: with the fake engine through a killed server, lost
   terminals and no core at all, and with real omp for starting, restarting and closing. For a test of that,
   `crates/boathouse/examples/fake-boathouse.rs` is the whole binary with the fake engine in it.
7. In `scripts/check-layout.sh`, the lines for the engines: **done**. The fake engine never ships.
8. In `Makefile` and CI, the adapter's own checks: **done**, as `make adapter`.
9. The omp engine for the binary is `boathouse_recipe::Recipe`. `Recipe::from_env` takes the environment of
   the person's login shell and finds omp on its `PATH`.
10. **Taken: the server side of phase 4.** Done: asks and `GET /api/v1/waiting`, the Dockmaster's tools
    for Boats, assignments, mentions and its scratchpad, and guards for the folders that agents write in. Phase 4's
    test in the browser is lane 2's, with the fake engine. On macOS two small tickets went from filed to merged and
    closed on a real model, DeepSeek V4.1 Flash, with real omp and a Float plan each. The first showed that a
    Dockmaster never heard what its Skipper answered (decision 32). The second ran with that mended.
11. **Taken: the server side of phase 5,** the Float plans. Done: the rules (`crates/domain/src/plans.rs`), the store,
    the checks (`crates/server/src/checks.rs`), the tools, the routes and held plans in `GET /api/v1/waiting`. On
    DeepSeek V4.1 Flash with real omp, a Checker found a planted bug and had it repaired, a plan was held for the
    person and went on after the answer, a Skipper worked on through compactions (with a lowered threshold), and a
    Boat was merged and pushed to a bare remote. That showed faults, now mended: files changed after a look passed
    unseen (decision 50), a Dockmaster heard nothing after a compaction, a Skipper asked in a post what its held plan
    asked already, and a Checker named a finding with its text, so that its verdict was lost. A Checker has no guards,
    by the owner's decision: it may read anywhere and try things out in the files, which the server puts back afterwards
    (decision 53). A Checker and a set-up command end with their server, also when it is killed.
    A large change from airport's history was then done the same way, from its behaviour alone and by two Boats. It
    passed the tests that airport had written for it. In the second half the Checker found two changes of state that
    told nobody, and both were mended. The first half had no plan, so nobody checked it: a claim now reminds a Skipper.

Items 5 and 6 are tested with the fake engine. Their routes and shapes are in [api.md](api.md) and `web/src/wire.ts`
already, so that lane 2 can build the Agents and Session views against its stand-in.

**Ends with** phase 1's test against the built binary, together with lane 2.

### Lane 2: web app

1. The shell: **done**. New checks go under a `check:` name in `web/package.json`, and `make check` runs them.
2. Sign-in and the live feed: **done**. The browser tests run against `web/tests/browser/stand-in.ts`, a small server
   that answers as [api.md](api.md) says. It is no proof about the real one.
3. Board, Ticket and Channels: **done**. The Board filters by agent in the browser, on the tickets that the server sent.
4. Phase 1's test against the built binary: **done**, as `check:real`. It builds a debug binary with the web app inside.
   `BOATHOUSE_BINARY=… pnpm exec playwright test -c playwright.real.config.ts` tries any other one.
5. The browser side of phases 2 and 3: **done**. Receipts, direct lines, mentions, assigning a ticket, and the Agents
   and Session views with the terminal screen and its keys. `web/tests/real/agents.spec.ts` tries them on the built
   binary with the fake engine. The test in which agents really run skips itself without a core, and CI is such a place.
   Run it with `BOATHOUSE_TEST_CORE=$(which herdr-core) pnpm check:real` in `web`. It starts a core of its own.
6. **Taken: the browser side of phase 4.** **Done:** Waiting on you, the Dockmaster's notes on its page, and
   `web/tests/real/phase-4.spec.ts`. That takes one ticket from filed to merged in the browser, in a core of its own as
   above. The fake engine has no shell, so the test commits and merges with git in the Skipper's place. Only a run with
   a real model shows that part.
7. The browser side of phase 5: **done**. The Plan view, held plans under Waiting on you, and
   `web/tests/real/phase-5.spec.ts` with the fake engine, in a core of its own as above. A Skipper's planted bug is held
   and the person has it fixed, and a Checker that crashes or runs too long never counts as a pass.

To work on it, `pnpm dev` in `web` uses the server at port 7430. Sign in there with the link from
`boathouse link http://localhost:5173`.

**Ends with** phase 1's test in a real browser at phone size: file a ticket, post in it, and still see both after the
server was killed and started again.

### Lane 3: headless agents

1. Done: the proof, in [headless-proof.md](headless-proof.md).
2. Done: the Herdr module and the launcher. Lane 1's binary needs a subcommand that calls `boathouse_host::hold::hold`,
   and hands `Terminals::new` the command that runs it.
3. Done: `crates/engine` with the fake engine. Lane 1 can build the `/agent/v1/` routes in [engines.md](engines.md) and
   test them with the fake.
4. Done: `agents/omp`, on the same contract tests.
5. Done: set-up commands for working copies. Lane 1 keeps one per repository and hands it to `make_copy` as `Setup`,
   with the environment of the person's login shell. `shell::environment` reads that once at the server's start, and
   `unpack::unpack` puts the engine's files where a session can read them.
6. Phase 2's test: **passes on macOS and on Linux** (arm64, in a container), with the fake engine and with real omp on a
   stand-in model. It is in `crates/host/rig` and `agents/omp/recipe/tests/sessions/server.rs`. CI has neither omp nor
   the core, so repeat it by hand with `BOATHOUSE_REQUIRE_CORE=1 BOATHOUSE_REQUIRE_OMP=1 make test`.
7. Phase 3's test: **passes on both** in the same way, as `boathouse_rig::phase_3`. That ends the adapter and session
   side of phase 3.
8. Install and upgrade, without publishing. Done: `boathouse install`, `upgrade`, `uninstall`, `on` and `off`. `make release` builds
   the file for the machine it runs on into `target/release-files`. The test is `boathouse_rig::upgrade`: a ticket is
   worked on while its server is upgraded. **It passes on a clean Linux machine** (arm64, a container with systemd) from
   release files, from 0.1.0 to a trial 0.1.1, with real omp on a stand-in model. There the server also came back after
   a reboot. On macOS it passes from the release file, but on a Mac that was not clean.
   To repeat it, put the test program of `boathouse-recipe` on such a machine, and set `BOATHOUSE_TEST_BINARY` and
   `BOATHOUSE_TEST_UPGRADE` to the two programs.
9. **Left for phase 7:** a clean Mac, x86-64 Linux, and a workflow that builds the files. Until there is a release,
   `upgrade` finds nothing to download.
10. Done: the server starts Herdr's core when none runs, and never stops or restarts one (decision 57). The test is
    `boathouse_rig::comes_back`, with a core of its own.
11. Done: `boathouse open` and `boathouse boats` (decision 62). The tests are `boathouse_rig::by_hand`, which runs the
    binary in a terminal and types, and `boathouse_rig::in_a_workspace`, with a stand-in for Herdr's app. Both pass with
    the fake engine and with real omp, on macOS only. The app itself was tried by hand, in a window of its own.

**Ends with** the acceptance checklist.

### Shared files

| File | Who changes it |
| --- | --- |
| `crates/protocol`, `docs/api.md` | Lane 1 only. The others open an issue or ask |
| `web/src/wire.ts`, `web/tests/wire` | Lane 1, in the same PR as the shape |
| `crates/store/migrations` | Lane 1 only. Until launch, edit `0001` instead of adding numbers |
| Root `Cargo.toml` | Any lane, for its own crate and dependencies only |
| `Cargo.lock`, `pnpm-lock.yaml` | Never merge by hand. Take main's copy and run the tool again |
| `Makefile`, `.github/workflows`, `scripts` | Lane 1 |
| `README.md`, `AGENTS.md`, `docs` | Any lane, for its own part, in the PR that makes it true |

Merge main into your branch before you ask for a merge. Two green PRs can still break each other.

## Where each remaining part comes from

| Part | In airport |
| --- | --- |
| Sign-in | `server/src/auth/{routes,store}.rs`, `server/tests/auth.test.ts` |
| Live feed | `server/src/{events,connections,routes}.rs`, `server/tests/events-*.test.ts`. Read from the store, not from memory |
| Daily backup, request log | `server/src/{backup,log}.rs`, `server/tests/{backup,request-log}.test.ts`. The copying itself is in the store |
| Web shell, live feed across tabs, Markdown, drafts | Branch `feat/web-shell-workspace`, commit `294c7f5b`, `web/` and `server/src/web.rs`. Never merged. Copy files, don't merge |
| Asks and archiving | Branch `feat/server-workspace-actions`, commit `0ac158a3`. Copy the rules only |
| Herdr client and types | `crates/machine/src/herdr`. Leave out `crates/machine/src/herdr_app.rs` |
| Herdr's state feed | `server/src/machine/{feed,live}.rs`. Stand-ins: `server/tests/{herdr-standin,herdr-shim}.ts` |
| Launch, stop, close, taking sessions back | `server/src/machine/{new_flight,start_flight,launch,launch_files,close,reconcile}.rs` |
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
- **A restored backup makes old cursors look valid again.** `restore` sets the `changes` sequence to the time in
  milliseconds, which is past any id a client may hold, so change ids can jump far ahead.
- **Notify after the commit, and read the feed from the table.** Airport sent events from memory, and two writes could
  arrive the wrong way round.
- **A timeout has to stop the whole process group.** Airport stopped only the program, so its children went on writing
  into a folder being removed. In a container without an init process, dead children linger and the stop takes its full
  grace period. That is why that test sets a short one.
- **One host test skips part of itself as root,** because root ignores folder permissions. Run it as a normal user too.
- **macOS's temporary folder is behind a link,** so paths that git reports can differ from the ones a test made. It is
  also long, and a socket's path may have 103 bytes.
- **Lock files hold the versions airport used.** A plain `cargo update` moves them all. Update one package at a time.
- **`rustup` downloads the pinned toolchain** the first time a command runs in this folder.
- **`make check` needs Node 22.12 or newer, pnpm and a browser** of the Chromium family.
- **Listen in `useLayoutEffect`, not in `useEffect`.** The second one starts after the first paint, and an address that
  changed before it was missed.
- **The app may be open over plain HTTP from another machine.** `crypto.randomUUID` and `navigator.locks` do not exist
  there, although they do on `localhost`.
- **The tests in a real core skip themselves where `herdr-core` is missing,** and CI is such a place. Run them with
  `BOATHOUSE_REQUIRE_CORE=1 cargo test -p boathouse-host --test real_core`, which fails instead of skipping. They start
  a core of their own and leave a running one alone.
- **An omp session takes about 0.7 GB.** On a machine that runs out, omp stands still and looks like a deadlock. With
  8 GB, run the tests of `boathouse-recipe` with `-- --test-threads=2`.
- **The install tests skip themselves without a login service.** `BOATHOUSE_REQUIRE_SERVICE=1` fails instead. On Linux
  they need `XDG_RUNTIME_DIR` and a systemd that runs for the user. They install into a throwaway `BOATHOUSE_HOME`.
- **The omp tests skip themselves where omp is missing.** `BOATHOUSE_REQUIRE_OMP=1 cargo test -p boathouse-recipe` fails
  instead. They use a home of their own and never call a real model.
- **Cargo builds examples only when all of a crate's tests are asked for,** so the binary's tests build the fake engine
  themselves.
- **Escape makes omp write waiting posts into the conversation without a turn to read them in.** They count for the
  next turn, whoever starts it.
- **Deleting a variable inside omp does not hide it from omp's shell,** which starts from the environment omp was given.
  Setting it to nothing does.
- **The text in a program's state report is base64.** Herdr's core drops the whole report when it is anything else.
- **A browser may send a write again by itself** when a kept connection turns out dead before the first byte of an
  answer. Without a key, the second one meets what the first one did, so a refusal can follow a success.
- **Place names are paths,** so a place goes in the query of a URL and not in its path.
