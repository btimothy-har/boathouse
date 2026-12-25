# Plan

One launch version of Boathouse, installed as one binary. Nobody uses it before then, so there is nothing to stay
compatible with: no shims and no half-ported old paths. There are no dates. A phase ends when its test passes, and the
next one builds on it. [handover.md](handover.md) says where the work stands.

"Airport" below means [btimothy-har/airport](https://github.com/btimothy-har/airport) at commit `0631dae`. It stays
untouched and in use until the launch.

## Why this is not a straight port

Of 77 failures sorted from airport's history, 43 came from guessing one of three facts:

- **Who an agent is**, read from names, terminal addresses, clocks or the environment (airport #299, #313, #377).
- **Whether a message landed.** Sent did not mean received, and an answer could stay in the agent's own session
  (#26, #324, #333).
- **What an agent's state means.** Too much was concluded from it: finished, ended, failed to start (#287, #389).

So the half that stores things is ported, and the half that agents and people touch is rebuilt. Agents have ids that
the server mints, only the agent's own side can say that a post was taken, and a state never stands for anything else.

## Phases

| Phase | What works at the end | Test that ends it |
| --- | --- | --- |
| 1. Foundation | One `boathouse` binary that serves the web app: sign-in, Board, tickets and channels | File a ticket and post in it from a phone-sized screen. Kill the server in the middle of a write, start it again, and nothing is lost. Restore yesterday's backup |
| 2. Headless agents | The Herdr module, the engine contract, the fake engine and the omp adapter. Start, stop and close from the Agents view, and the terminal screen with its keys | On Linux with only Herdr's core and nothing attached: start five agents at once in one repository, kill one, restart the server and take the rest back, and close one with unsaved work. Then cause, on purpose, every stop under "Where an agent can stop for a person" that Linux can have |
| 3. Conversations and sessions | Ticket conversations, channels and direct lines reach agents, with receipts and captured answers. A session can be read in the browser | Post to an idle agent, a busy one and a restarted one: each post arrives once. Stop ends a long turn, and the next post still lands. A plain answer appears in the ticket. The same tests pass on the fake engine and omp |
| 4. Dockmaster | It opens on a folder, files tickets, sends Skippers and asks the person things. Waiting on you is complete | One ticket goes from filed to merged in a throwaway repository, with a person using only the browser |
| 5. Float plans | Plans with checks run by the server, and the Plan view | A plan with a planted bug is held, and the person answers it from a phone. A checker that crashes or runs too long never counts as a pass |
| 6. Acceptance | Everything but the release is ready, tried from local builds. Installing, upgrading and uninstalling from one are part of it | The acceptance checklist below, which ends with the owner trying a local build |
| 7. Release | A workflow that builds the files for macOS on Apple silicon and Linux, the first release, and installing from it | The release checklist below. It starts with the owner's go-ahead |

The release comes last, by the owner's decision: everything else is ready first.

Three rules hold in every phase:

- **Tests run against the built binary, from phase 1.** Packaging is then never a surprise at the end.
- **Acceptance runs use throwaway repositories and a throwaway store.** From phase 2 they include real omp sessions,
  which cost tokens.
- **The database format can change freely until launch.** The launch format becomes version 1, and every later version
  has to upgrade from it.

Airport's server tests are the best source of acceptance tests: about 470 in 94 files under `server/tests`. They drive
the server over HTTP, so names and routes change and the expected results mostly don't. About 150 belong to phase 1, 30
to phase 2, 35 to phase 3, 60 to phase 4 and 70 to phase 5. The older ones that read the database directly need
rewriting.

## The binary

- **Inside:** the server, the command line, the web app, the prompts and the built omp adapter. The machine needs no
  Node, pnpm or Rust.
- **Outside:** `herdr-core` and omp. They update on their own. Boathouse checks their versions at start and says what is
  wrong.
- **Files an engine must read** (adapter, prompts, settings) are unpacked into a folder per version of them. An upgrade
  never changes files under a running session, and a session keeps its version until it restarts.
- **Install:** one command puts the binary in place, makes Boathouse's own folders and starts it at login, through
  launchd on macOS and systemd on Linux.
- **Upgrade:** back up, swap the binary, upgrade the database, restart, and take the running sessions back. If the
  database upgrade fails, the old binary and the backup are put back.
- **Uninstall:** stops the server and removes everything except the data. It refuses while agents are running, unless
  told otherwise.
- **macOS:** without an Apple developer certificate, a copy downloaded in a browser is blocked at first. Installing from
  the command line avoids that.

It shares a machine with airport, so it takes nothing of airport's: its own port (7430, airport has 7420), state, data
and working-copy folders, person key file, cookie name, login agent label, environment prefix, terminal labels and
branch prefix (`boat/`). One repository belongs to one of the two at a time, since git locks live inside each server.

## The Herdr boundary

Herdr is a module in `crates/host` with five calls: **start, stop, list, watch and type**. Reading the terminal's screen
and pressing keys belong to it too. Nothing else names Herdr, and agents and adapters never know it is there. It speaks
to `herdr-core` alone. Nothing may need the Herdr app: no tabs, spaces, peeks, keys or mods.

| Herdr's core, for every engine | The adapter in the session |
| --- | --- |
| Start a session and keep it alive | Say which conversation this is |
| Report state: working, blocked, done, idle, error, gone | Confirm that a post was picked up |
| Stop a turn, by pressing Escape | Hand over the final answer |
| Show the terminal's screen, and press keys | Offer the tools and enforce the guards |
| Type a short line, as a fallback | Put the rules back after compaction |

Sessions outlive the server. When it restarts, it lists the core's terminals and takes back those with its labels. A
reboot ends them. The server then starts the core if nobody else has, and resumes each conversation in a new session. It
never stops or restarts a core, because a person's own terminals live in it.

State comes from Herdr's feed and nowhere else. There is no route for an agent to report its own state. Five limits:

- **Done means the turn ended, not the work.** An agent that is done and still holds a ticket shows as stopped with open
  work.
- **Subagents can mislead.** From its source, omp keeps saying working while it waits for background subagents, but not
  after that wait is interrupted.
- **State never proves that a post landed.** Only `taken` does.
- **Unknown is a state.** When the feed drops, the web app says so instead of showing the last value.
- **Settings can switch it off:** omp's `terminal.programStatus`, and running inside tmux. Launch settings fix
  the first.

The terminal stays, although engines can run without one. Something has to hold a session while the server restarts,
one mechanism then covers every engine, and a person can still look inside.

## The engine contract

omp is the first engine, a scripted fake engine is the second, and Claude Code can follow after launch.

| Call or event | Where it runs | What it carries |
| --- | --- | --- |
| `command` | Engine recipe in the server | The program, settings and files that start or resume a session. Herdr runs it |
| `run_once` | Engine recipe in the server | A prompt and a JSON schema, for the checker. Answers with a result that fits, or an error |
| `transcript` | Engine recipe in the server | Entries in Boathouse's own format, for the session view |
| `session` | Adapter to server | The session reference, at the start and whenever the conversation changes. The server answers with the role's tools, guards and prompt text |
| `deliver` | Server to adapter | One post, for an idle or a busy agent |
| `taken` | Adapter to server | Which post entered a turn. The only proof that a post landed |
| `typed` | Adapter to server | What a person typed at the terminal, which answers what the agent asked them |
| `turn_ended` | Adapter to server | Which posts the agent read in the turn, and the final answer |
| `compacted` | Adapter to server | The conversation was shortened, so say where the agent stands |
| `can` | Declared once | Delivery while busy, tool guards, telling subagents apart |

- There is no call for state or for stopping a turn: Herdr does both.
- The session reference is opaque. The server stores it and never reads it.
- The contract's tests ask of an engine only what its `can` offers. An engine that lacks something needs a fallback in
  the server, such as a short line typed by Herdr that tells the agent to read its posts. None is built, since omp
  offers everything.
- Tool names, schemas, texts and handlers live once, in the server. An adapter registers that list the native way of its
  engine. MCP stays a spare door for an engine with no extension system, and nobody builds it before one turns up.
- Whatever must hold is enforced in the server. A guard inside a session only catches mistakes early.
- The adapter keeps no state. A restarted session asks the server for everything.
- A check that takes minutes answers at once and arrives later as a post.

Build the contract, the tool list and the fake engine first. The omp adapter follows, as one
TypeScript file that omp loads without a build, and passes the same contract tests. omp takes the server's JSON Schema
as it is. omp itself runs on Bun, so the adapter imports only Node's own modules.

"Engine recipe in the server" and "only `agents/omp/` names omp" have to hold together. The simplest way that does is a
small Rust crate at `agents/omp/recipe` that the binary links, next to the adapter at `agents/omp/adapter`. The server
knows only the trait.

## Where an agent can stop for a person

Nothing may wait at a terminal. All but the last three were caused on purpose with omp 19.8.11 on macOS, and
[headless-proof.md](headless-proof.md) has what happened. The tests in `agents/omp/recipe` repeat those that a command,
a setting, a sign-in or a missing model can cause, on macOS and on Linux.

| Stop | What Boathouse does |
| --- | --- |
| Tool approval | `tools.approvalMode` is `yolo` for the role, and no folder is restricted. The adapter allows, once, what the person's own settings still ask about. What they forbid stays forbidden |
| A question to the person | The `ask` tool is off. The agent posts an ask, answered in the browser |
| Plan approval | Built-in plan mode is off. Approval is in the Plan view |
| A command that wants a password or a yes | omp starts with no controlling terminal, so nothing can ask there. `PI_NO_PTY=1` removes the interactive option, and git and SSH are told never to prompt. The command fails and the agent says why |
| The agent changes an omp setting | Cannot be turned off. `ask.timeout` refuses it after a second |
| Consent to report a tool problem | `dev.autoqa` is off |
| A form from an MCP server | MCP servers are off. No setting limits the wait |
| A dialog from the person's own extensions | Only the adapter is loaded |
| Sign-in expired, or a usage limit | The turn ends as `error`, with the reason, and shows under Waiting on you. Signing in again happens on the machine |
| No model chosen, or no sign-in for it | omp would sit at `idle` with the post unsent. The adapter ends the session and says why, and the post waits for the restart |
| First start | `startup.setupWizard` and the worktree question are off. An offer to import other tools' settings can appear once. It shows as `blocked`, and Escape clears it |
| Resuming when the folder is gone | Resume by the session file's path, never by its id |
| Updates | `startup.checkUpdate` and `update.auto` are off |
| Login shell start-up | Read the shell's environment once, then start agents with no shell |
| macOS pop-ups for folder or keychain access | Only the Mac's screen can answer. Clear them once at set-up |

**Safety net:** an agent's page shows its terminal screen as plain text, with buttons for Enter, Escape and the arrow
keys. Herdr has both calls, and airport's client has only the one that reads.

## What comes from airport

Sizes are lines without tests, rounded.

| Part | Size | What to do | Why |
| --- | --- | --- | --- |
| Sign-in and tokens | 1,100 | Port | No failure sits here |
| Events, backup, request log, base store | 3,900 | Port, with numbered migrations | One ordering bug, fixed with a test (#324) |
| Towers, flights, agents, sessions | 5,100 | Port the newest version | Holds the identity rebuild. Leave out the display session keys |
| Tickets | 3,800 | Port, notes become posts | Sound rules and good tests |
| Scratchpad | 700 | Port | One scope bug, fixed (#83) |
| Working copies and patches | 2,500 | Ported, full copies only | Ordinary bugs, all with tests |
| Herdr connection and event feed | 1,400 | Port as the module above | Core connection only |
| Float plans and server-run checks | 8,200 | Port last | Rebuilt just before the freeze |
| Messages, deliveries, unread counts, channels | 2,300 | Redesign | Five overlapping ways to say something become one |
| Agent state | in the parts above | Port | The feed already supplies it |
| Launch, stop and close | 4,300 | Rework | Keep the order of steps and their tests. Start without a login shell |
| Opening a tower | 3,000 | Redesign, much smaller | The Dockmaster starts like any other agent |
| omp extension | 5,600 | Rework | Tools and logic move to the server. One thin adapter stays |
| Prompts and skills | 1,500 | Rewrite | Several failures were text that disagreed with the program |
| Command line and install | 3,800 | Mostly drop | Keep open, server on or off, and version |
| Herdr keys, layout, folder choosers, `/park`, terminal plan view, problem reporter | 1,700 | Drop | The web app replaces them |
| Extras | separate | Leave out | Airport installs them into omp's shared folder already |
| Compaction checkpoints, the lead agent's own checkout and its watcher, partial copies | 2,000 | After launch | The launch version does not need them |

A file comes with its tests, and its old names go in the same commit.

## The data model

- **Place:** a repository, or a folder in one. It names its store, always `local` for now. When a remote store comes, it
  is the only source of truth and the local server forwards to it. Ticket numbers count per place for that reason.
- **Dock, Boat, agent:** ids the server mints. An agent keeps its id across restarts. A session is one run of it.
- **Ticket:** state, queue rank, holder and assignment. `crates/domain` decides every change.
- **Conversation:** a channel, a ticket's own, or later a direct line to one agent. Everything anybody says is a post in
  one of these, and a ticket's changes are entries in the same timeline.
- **Change:** what the live feed sends. It names what to read again and carries nobody's words.
- **Scratchpad:** private to the Dockmaster. The person can read it from that agent's page.
- **Checker:** has no credential at all. It answers the server, which posts the verdict, and no agent's credential ever
  can.

### One way to talk

- **Who is woken:** the agent holding the ticket, and anyone mentioned. Everyone else sees it as unread.
- **Receipts:** each post shows posted, taken by the session, then answered.
- **Answers come back by themselves:** when a post starts a turn and the agent posts nothing, its final answer is added
  to that conversation.
- **Stop is a button, not a message.** Herdr presses Escape, and the state shows whether the turn ended.
- **Asks:** a post can ask the person something. It stays under Waiting on you until it is answered.

## The web app

| View | Shows | Can do |
| --- | --- | --- |
| Waiting on you | Asks, held plans, blocked or failed agents, and agents that stopped with open work, in every place | Answer, approve, refuse, open the conversation |
| Channels | Places with their channels and tickets, with unread counts | Read, post, mention, open a channel |
| Ticket | Text, state, holder, links and conversation | Edit, post, assign, change state |
| Board | Tickets by state, filtered by place, label or agent | File, move, assign |
| Agents | State, ticket, last post, branch and working copy | Message, stop, restart, close, start one |
| Session | One agent's conversation as it happens, with tool calls folded, and its terminal screen as plain text | Post, stop, press Enter, Escape or arrow keys |
| Plan | Steps, criteria, check results and holds | Continue, approve, refuse, stop |

- On a phone, the same pages in one column with four tabs at the bottom: Waiting, Channels, Board, Agents.
- Airport refuses any address that is not local. Boathouse has a list of allowed host names from phase 1, so that it can
  be reached over a private network such as Tailscale.
- The session view shows whatever the agent saw, secrets included, so only the person's sign-in opens it.

## After launch

A remote store per place, hosts other than Herdr, other engines, partial copies, alerts while the page is closed,
signing an engine in from the browser, cost reports, review records, and compaction checkpoints. A new idea joins this
list and not a phase. A phase changes only when its test cannot pass without the change.

## Acceptance checklist

This ends phase 6. All of it runs on local builds, from `make build` or `make release`.

1. The tests that end phases 1 to 5 pass on macOS and Linux.
2. A full ticket, with a Float plan and a planted bug, finishes on a machine with no Herdr app and nothing ever
   attached.
3. Five agents work overnight in two repositories while the server is restarted several times. No post is lost or
   doubled, and no work is lost.
4. Each kind of guess under "Why this is not a straight port" has tests, or a line saying why it can't happen now.
5. Every view works on a phone over a private network.
6. An upgrade while an agent works keeps all data, a failed one puts the old version back, and uninstalling leaves only
   the data.
7. Boathouse and airport run side by side on one Mac without touching each other's files.
8. `make layout` passes, and the fake engine passes the same contract tests as omp.
9. The README says what Boathouse does now and how to try it.
10. The owner has tried a local build in a throwaway repository and says go.

## Release checklist

This ends phase 7. Nothing in it starts before the acceptance checklist is done and the owner has said yes.

1. A GitHub workflow builds the release files for macOS on Apple silicon and for Linux on x86-64 and arm64.
2. The first release is published from those files.
3. On a clean Mac and a clean x86-64 Linux machine, with only the binary, Herdr's core and omp: install from the release,
   run a ticket, upgrade to a test version while an agent works, lose nothing, then uninstall and leave only the data.
