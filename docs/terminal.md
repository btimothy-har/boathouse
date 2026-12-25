# Working from the terminal

What Boathouse has to change for a person who types to the Dockmaster in a terminal and never opens the web app. The
starting point is what airport does at `0631dae`. Lane 3 has taken steps 1 and 2 of the list at the end, and lane 1 has
taken steps 3 to 6. Steps 1 and 2 are done. Steps 7 and 8 wait.

The owner has settled these things:

- **The web app was parked** while this was written. It is built out again since, see [handover.md](handover.md).
- **A command attaches,** unless Herdr's window does it by itself. It does not, see below.
- **Few instructions.** Airport's long prompts and skills stay behind. A rule goes into the server or a tool's answer
  where it can, and into a prompt as one line where it can't.
- **Tickets are the forum.** The Dockmaster and the Skippers work things out in them. Airport kept a ticket as a record
  and sent messages beside it. Boathouse does not.
- **The Dockmaster is told of all ticket updates,** in one line that counts them by type. The types come from what the
  server recorded. What the person types does not queue.
- **The Dockmaster decides about a step that no Checker could check,** without the person's yes. Its reason is kept on
  the plan.
- **Text published in the person's name needs no yes to its exact words.** It goes out with the footer "[posted by
  <Name>'s AI agent, without human review]". It still waits for the person when it commits them to something, disagrees
  with a reviewer or may hold private data.
- **Otherwise as airport:** the Dockmaster merges on the person's yes, and a Skipper's question goes to it first.

## To decide

1. **How the Dockmaster hears of posts.** Airport shows it one line with a count, and it reads when that suits your
   conversation. Boathouse puts every post straight into its turn. **Settled:** the count for the Dockmaster, and
   straight into the turn for Skippers. See "The forum".
2. **After a reboot.** In airport everything waits, and an ended Skipper starts only on your yes. In Boathouse an agent
   whose terminal was lost goes on by itself (decision 42). Proposal: keep that, and ask for your yes when an agent's
   own program ended or was killed.
3. **Approvals.** Airport keeps your omp approval settings, so an agent can stop and ask at its terminal. Boathouse
   allows everything you did not forbid. Proposal: keep that, since a question asked while you are away holds
   everything up. MCP servers and extensions stay off, as you decided.
4. **A step that no Checker could check.** Only you may let it pass, and only the web app can say so. **Settled:** the
   Dockmaster decides, and its reason is kept on the plan.
5. **The Dockmaster's folder.** Airport gives it a checkout of its own at the default branch. In Boathouse it reads your
   folder, with whatever branch and unfinished work is there. **Settled:** a copy of its own. Its subagents may change
   files, each in another copy (decision 68).
6. **What the launch waits for.** The plan's tests for phases 4 and 5 and item 5 of the acceptance checklist need a
   browser. Proposal: the same runs from a terminal replace them, and the web app comes after launch.

## Getting to the terminal

**Herdr's window does not show the agent.** In a scratch Herdr with a core of its own, omp was started the way Boathouse
starts it. The window showed no space, tab or agent, also after a space was open. Herdr's own guide says the same: a
terminal without a pane or a label for a space stays hidden. Such a label needs ids that only the app knows, and
Boathouse does not need the app.

**Attaching works,** with `herdr-core attach <name>`, and Ctrl+\ to leave. In a tab of the Herdr app, what was typed
arrived in omp, and the tab then showed omp and its state like any other. In a plain terminal, typing started turns,
and the agent went on after detaching.

So there is one command, **`boathouse open`**, which starts whatever is missing (decision 62). In a workspace of the
Herdr app it opens a tab for the Dockmaster, with its Skippers listed below it, as airport does. In any other terminal it
attaches, and `boathouse open BOAT` attaches to a Skipper. `boathouse boats` is a short list of Boats. Tried in a scratch
Herdr app with the fake engine: the list follows the Boats, and closing the tab or the app ends no agent.

**Terminals have readable names:** `dock-<folder>` and `boat-<name>`. A second one of the same name, for example for
another folder called the same, has the end of its session's id behind it.

## What assumes that nobody is there

The first five are faults as soon as somebody types. They are fixed, and described as they were.

| Where | What happens | Seen |
| --- | --- | --- |
| Adapter, the session's key | omp's own `/restart` keeps the process's environment, where the adapter has blanked the key. The agent looks idle and never takes a post again | Tried |
| Adapter and store, the end of a turn | A post that joins a turn you typed is taken and never answered by it. The next answer to something else is credited to it. A Dockmaster can wait for ever for a Skipper you were talking to | Tried, but for the wait |
| Store, asks | What you type answers no `ask_person`. The ask stays open where only the web app shows it | Tried |
| Adapter, after Escape | When a post had joined the turn, Escape starts another turn for that post at once, although you stopped it to say something | Tried |
| Adapter, `giveUp` | When no turn can start, for example with no model chosen, omp is ended. You are thrown out where you could have put it right | Tried |
| Adapter, approvals | Every approval is given at once | Read |
| `session.yml`, recipe | No approvals, `ask` tool, plan mode, MCP servers, extensions, session title or guess at your next message | Read |
| Launcher | No controlling terminal, so `sudo` or an SSH password fails at once. That holds for commands you start inside omp too | Read |
| Prompts | "Your terminal is not read by anybody", and "a question anywhere else may not be seen for a long time" | Read |

"Tried" is with real omp 19.8.11 on macOS and a stand-in model. "Read" is from the code only. `ask` is off in airport
too, and rightly: an open dialog holds back every later update.

## The forum

| | Airport | Boathouse today | Proposal |
| --- | --- | --- | --- |
| The Dockmaster hears of | Tickets filed, blocked, done or let go, and messages. Not of notes | The same ticket changes, posts that mention it, and answers to what it asked | Every entry in a ticket that is not its own. Nobody has to remember a mention |
| How | One line with the number of unread updates, at most every 10 seconds, also inside a turn. A tool shows them, five at a time | Each post with its whole text, at the next step of a turn, or as a turn of its own | Airport's line and window, with the count broken down by type, and `read_posts` to read. The line also says that you come first |
| Why | You are talking to it. Five Skippers posting would each cut in, and fill its context with text it may not need yet | | With a count, a talkative forum costs one line |
| A Skipper hears of | Messages, handed in at its next step. A note reaches it only when it looks | Posts in the tickets it holds, posts that mention it, and assignments, handed in at its next step | Boathouse's. It has one piece of work, and a post there is about it |
| After the ticket is finished | A message still reaches the Skipper | It no longer holds the ticket, so a post there reaches no Skipper without a mention | Posts go on reaching whoever finished it, until it is closed |
| Whether it landed | Taken back after 5 seconds, or "it may have arrived" | A receipt, also across restarts | Boathouse's, for airport #26, #324 and #333. For the Dockmaster, taken means read with the tool |

Last words still wake nobody but the Dockmaster that asked (decision 32), so two agents cannot answer each other for
ever.

## One working day

*Airport's* means Boathouse changes to do what airport does. *Boathouse's* means it stays, and names airport's fault that
it fixes. *Settled* follows from the owner's words above. *Owner* is a question under "To decide".

| Moment | Airport | Boathouse | Verdict |
| --- | --- | --- | --- |
| Open the Dockmaster | A key or `airport open tower` gives a tab, and the conversation goes on | `boathouse open` | *Settled*, and done |
| Type to it, and its answers | A session like any other | The same once attached, apart from the faults | *Airport's* |
| Its questions | Plain text at the end of its turn, one at a time, with a recommendation | `ask_person`, seen only in the web app | *Airport's* |
| Filing and promoting | `new` until the two of you settled it, then promoted without asking about each | The same | *Boathouse's* rules: two tickets could be first, and a late note could claim one |
| Opening a Boat, assigning | A title, a charter, an effort, then the ticket and a text | A name, then the ticket and a text | *Settled*: the ticket says what is wanted. Undoing an assignment also works, which it did not always |
| Who somebody is | Ids since its rebuild, but a terminal's name can be taken | Ids only | *Boathouse's*: airport #299, #313 and #377 |
| Work without a ticket | A message | Not possible | *Settled*: everything has a ticket |
| Posts, both ways | Messages beside the ticket | In the ticket | *Settled*, and *Owner* (1) for how they are heard |
| A Skipper that ended, failed, waits at a dialog or sits idle with work | The Dockmaster is told | Only the web app shows it | *Airport's* |
| A Skipper needs a decision | It tells the Dockmaster, which settles it or brings it to you | `ask_person`, past the Dockmaster | *Airport's*, in the ticket |
| A held plan | The Dockmaster answers or brings it to you. You can type `/flightplan` in the Skipper's session | The Dockmaster answers. You can only in the web app | *Airport's* way through the Dockmaster, without the command. *Owner* (4) for one case |
| Looking at a Skipper | You open it from Herdr's list. The Dockmaster reads its screen | From Herdr's list too, or `boathouse open BOAT`. The Dockmaster can't | *Settled* for you. *Airport's* for the Dockmaster |
| Typing to a Skipper | Your word counts. It changes its plan, then tells the Dockmaster | It works, and nobody is told | *Airport's* |
| Merging | On your yes to that pull request, the Dockmaster merges the commit it checked | On your yes, the Skipper merges | *Airport's*. Without a remote the Skipper still merges |
| Closing a Boat | The Skipper wraps up first. A patch and the branch are kept | The same without wrapping up. Files in nested repositories are looked after | *Airport's* order, *Boathouse's* safety: nested files were lost |
| Going away and coming back | Five ready-made prompts | Nothing | *Settled*: you say it, and one line tells it what that means |
| The scratchpad | Standing rules are in the prompt at every turn. `/scratchpad` shows it to you | It has to look them up. You read it in the web app | *Airport's* for the rules. You ask the Dockmaster for the rest |
| A new version | `/restart` in each session | A new terminal for each agent | *Boathouse's*, with the command going along: `/restart` would keep the old version's files |
| Server restarts | Sessions go on. A waiting message is taken back | Sessions go on, and nothing is lost | *Boathouse's*, for the same faults as receipts |
| Reboot | Everything waits | Agents go on by themselves | *Owner* (2) |

## The few rules worth taking over

Airport has about 130 KB of prompts and skills, Boathouse 8 KB. These are the rules whose absence would show in a day.

**In the server or in a tool's answer:**

| Rule | Where |
| --- | --- |
| Finish with the person first. News can wait | The line with the count |
| Look at the change itself, not only at the report | The news that a ticket is finished, when it is read |
| Ask the person before starting an ended Skipper again | The news that it ended, and `restart_boat` |
| The Skipper commits and says where it stands before its Boat is closed | `close_boat` refuses once when work is open or not committed, and says so |
| Standing rules hold at every turn | The server puts them after the role's rules |
| A question goes to the Dockmaster, in the ticket | A Skipper has `ask_dockmaster` and nothing else |

**In the Dockmaster's prompt, a line each:**

- Ask in this chat, in plain words, one question at the end of your turn, with what you would do.
- Say what changed, what it does in use, and what you checked yourself and what you were only told.
- A remark is not a decision. File what comes up beside the subject, name it in a line, and go back to the subject.
- A yes to merge is for one pull request at the commit you looked at. Write it down, then merge that commit.
- When the person goes away, carry on with what is settled, merge nothing, and keep a list for their return.
- Nothing tells you when a build of a pull request ends. Set yourself a timer in the background and end your turn.

**In the Skipper's prompt, one line:** what the person types here is their word. Change the plan first, then post in the
ticket what changed.

The lines that say nobody reads the terminal go. Together the prompts stay at about their present length.

## What to build, in order

Sizes: S is a small PR, M is a full one, L is several.

| # | Change | Size | Lane and files |
| --- | --- | --- | --- |
| 1 | The faults above, each with a test that types | M | 3: `agents/omp/adapter`, `crates/engine/fake`. 1: `crates/store/src/sessions.rs` |
| 2 | `boathouse open`, and a list of Boats | M | 1: `crates/boathouse`, `crates/server`. 3: `crates/host/src/terminals` |
| 3 | The forum: who hears of a post, the count and its window, `read_posts` as the receipt | M | 1: `crates/domain/src/deliveries.rs`, `crates/store`, `crates/server/src/agents.rs`. 3: `crates/engine`, adapter |
| 4 | A Skipper's question goes to its Dockmaster, whose answer settles it. Also (4) under "To decide" | S | 1: `crates/domain`, `crates/store`. 3: `crates/engine/src/tools.rs` |
| 5 | News of Skippers that ended, failed, wait or sit idle, and a tool that shows a Skipper's screen | M | 1: `crates/domain`, `crates/server/src/crew.rs`. 3: `crates/engine/src/tools.rs` |
| 6 | The rules above, in the server, the tools and the prompts | S | 1: `crates/server`. 3: `crates/engine/src/tools.rs` |
| 7 | One ticket from filed to merged, typed in a terminal, on the cheap real model | S | 1 and 3 |
| 8 | The Dockmaster's own checkout (5). Done: the checkout, and its subagents' copies. Left: keeping it current | L | 3: `crates/host/src/git`. 1: `crates/server/src/crew.rs` |

Steps 1 and 2 make it usable, and 3 to 6 make it work as described. Lane 2 has nothing to do, except to keep its checks
green where a tool that its tests play changes its meaning.
