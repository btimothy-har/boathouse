# Working from the terminal

What Boathouse has to change for a person who types to the Dockmaster in a terminal and never opens the web app. The
starting point is what airport does at `0631dae`. **This is a proposal. None of it is built.**

The web app is parked: no more work goes into it, and its code and checks stay.

**Verdicts:** *airport's* means Boathouse changes to do what airport does. *Boathouse's* means it stays, and names the
fault of airport's that it fixes. *Owner* means the question is under "To decide".

## To decide

1. **The way in.** Airport puts the Dockmaster in a tab of the Herdr app, with a key for it. Boathouse may not need that
   app. Proposal: `boathouse dock [FOLDER]` opens the Dock if there is none, starts its agent if it has ended, and puts
   the terminal you are in on it. `boathouse boat NAME` does the same for a Boat. What is lost is the tab, the key and
   Boats nested under the Dockmaster in Herdr's list.
2. **After a reboot.** In airport everything waits, and an ended Skipper starts only on your yes. In Boathouse an agent
   whose terminal was lost goes on by itself (decision 42). Proposal: keep that, and ask for your yes when an agent's
   own program ended or was killed.
3. **The Dockmaster's folder.** Airport gives it a checkout of its own at the default branch. In Boathouse it reads your
   folder, with whatever branch and unfinished work is there. Proposal: airport's, as the last step. The plan has it
   after launch.
4. **Approvals.** Airport keeps your omp approval settings, so an agent can stop and ask at its terminal. Boathouse
   allows everything you did not forbid. Proposal: keep that, since a question asked while you are away holds everything
   up. MCP servers and extensions, which airport loads, stay off as you decided.
5. **What the launch waits for.** The plan's tests for phases 4 and 5 and item 5 of the acceptance checklist need a
   browser. Proposal: the same runs from a terminal replace them, and the web app comes after launch.

## The two questions about the code

**How does a person get to the Dockmaster's terminal?** Boathouse has no command for it, but it works today through
Herdr's core alone: `herdr-core attach <name>`, and Ctrl+\ to leave. This was tried with real omp and a stand-in model,
in the built server and a private core. Typing started turns, and the agent went on after detaching. Three things are
in the way:

- The name is the session's id, such as `run_72fbe1808aee7699`, and `herdr-core ls` shows nothing that says who it is.
- Restarting an agent makes a new terminal with a new name, and whoever was attached is thrown out.
- After `/exit` the agent has ended, and only the web app or the API can open a Dock or restart a Dockmaster.

Attaching from inside a tab of the Herdr app was not tried.

**What assumes that nobody is at the terminal?** The first five are faults as soon as somebody types.

| Where | What happens | Seen |
| --- | --- | --- |
| Adapter, the session's key | omp's own `/restart` keeps the process's environment, where the adapter has blanked the key. The agent looks idle and never takes a post again | Tried |
| Adapter and store, the end of a turn | A post that joins a turn you typed is taken and never answered by it. The next answer to something else is credited to it. A Dockmaster can wait for ever for a Skipper you were talking to | Tried, but for the wait |
| Store, asks | What you type answers no `ask_person`. The ask stays open where only the web app shows it | Tried |
| Adapter, after Escape | When a post had joined the turn, Escape starts another turn for that post at once, although you stopped it to say something | Read |
| Adapter, `giveUp` | When no turn can start, for example with no model chosen, omp is ended. You are thrown out where you could have put it right | Read |
| Adapter, approvals | Every approval is given at once | Read |
| `session.yml`, recipe | No approvals, `ask` tool, plan mode, MCP servers, extensions, session title or guess at your next message | Read |
| Launcher | No controlling terminal, so `sudo` or an SSH password fails at once. That holds for commands you start inside omp too | Read |
| Prompts | "Your terminal is not read by anybody", and "a question anywhere else may not be seen for a long time" | Read |

"Tried" is with real omp 19.8.11 on macOS. "Read" is from the code only. `ask` is off in airport too, and rightly: an
open dialog holds back every later update.

## One working day

| Moment | Airport | Boathouse | Verdict |
| --- | --- | --- | --- |
| Open the Dockmaster | `airport open tower` or a key gives the workspace a tower tab. The conversation goes on | Only the web app or the API opens a Dock | *Owner* (1) |
| Type to it | An omp session like any other. It sends nothing until you type or there is news | The same once attached, apart from the faults above | *Airport's* |
| Its answers | In the chat, written for somebody who has seen nothing of the work | In the chat when you typed. An answer to a post goes to that post's conversation as well | *Airport's* |
| Its questions | Plain text at the end of its turn, one at a time, with a recommendation | `ask_person`, seen only in the web app | *Airport's* |
| Filing and promoting | `new` until the two of you settled it, then promoted without asking about each ticket | The same states. The prompt has one line about it | *Airport's* words, *Boathouse's* rules: a rank or a note cannot go wrong as it could |
| Opening a Boat | A title, a charter and an effort of `lo`, `med` or `hi` | A name | *Airport's* |
| Who a Boat is | Told apart by ids since airport's rebuild, but a terminal's name can still be taken | Ids only. Names are for people | *Boathouse's*: guessing who somebody is caused airport #299, #313 and #377 |
| Assigning | The Skipper gets the ticket's number and a text, and claims it | The same, and undoing it checks that very assignment | *Boathouse's*: a failed delivery did not undo its assignment |
| Work without a ticket | A message to the Skipper, which answers with one | A post needs a ticket or a channel, and Skippers do not post in channels | *Airport's* |
| Dockmaster to Skipper | Handed to the session within 5 seconds or taken back. "It may have arrived" is one answer | A post waits until it is taken, with a receipt, also across a restart | *Boathouse's*: sent did not mean received, airport #26, #324 and #333 |
| Skipper to Dockmaster | A message, read with `flight updates` | A post in a ticket, or an answer that comes back by itself | *Boathouse's* for how it travels, for the same fault. *Airport's* for how it is heard, next line |
| How the Dockmaster hears | One line with the number of unread updates, at most every 10 seconds. It reads them with a tool, five at a time, when it suits your conversation | Each update is a post of its own with its whole text, and starts or joins a turn at once | *Airport's* |
| What it hears of | Tickets filed, blocked, done or let go, messages, held plans. Also Skippers that ended, wait at a dialog, failed or sat idle for 10 minutes with work | The first group. The second only shows in the web app | *Airport's* |
| A held plan | The Dockmaster answers, or brings it to you. You can type `/flightplan resume` or `stop` in the Skipper's session, and look at the plan there | The Dockmaster answers. You can only in the web app, and a step that no Checker saw passes only by your word there | *Airport's* commands, *Boathouse's* rule: a Checker that crashed never counts as a pass |
| A Skipper needs a decision | It tells the Dockmaster, which settles it or brings it to you with a recommendation | `ask_person`, past the Dockmaster and into the web app | *Airport's* |
| Looking at a Skipper | You open it from Herdr's list. The Dockmaster reads its screen, and sends a subagent through its transcript | Attach by hand. The Dockmaster sees neither | *Owner* (1) for you, *airport's* for the Dockmaster |
| Typing to a Skipper | Your word is an instruction. It changes its plan first, then tells the Dockmaster | It works, but the Dockmaster is not told and the prompt does not mention it | *Airport's* |
| Merging | On your yes to that pull request, the Dockmaster merges the commit it checked. The yes counts only once it is in the scratchpad | On your yes, the Skipper merges | *Airport's*. Without a remote, the Skipper still merges |
| Closing a Boat | The Skipper wraps up first. A patch of what was not committed is kept, and the branch stays | The patch and the branch as well, and nested repositories are looked after. No wrapping up | *Airport's* order, *Boathouse's* safety: nested files were lost |
| Going away and coming back | `/tower:away`, `offline`, `back`, `briefing` and `reset` are ready-made prompts | Nothing | *Airport's* |
| The scratchpad | Standing rules stand in the prompt at every turn. You read it all with `/scratchpad` | The Dockmaster has to look them up. You read it in the web app | *Airport's* |
| A new version | Type `/restart` in each session. The footer says when it is due | A new terminal for each agent, started from the web app or the Dockmaster | *Airport's*: no web app needed, and you stay in your terminal |
| Server restarts | Sessions go on | The same. Nothing sent meanwhile is lost | *Boathouse's*: a waiting message was withdrawn |
| Reboot | Everything waits until you open it | Agents go on by themselves, in the same conversations | *Owner* (2) |

**Prompts and skills.** Airport has about 130 KB: the two roles, seven skills and five commands. Boathouse has 7 KB, and
no skills. Verdict: *airport's*, with Boathouse's words for things, and without what the program does itself now. The
plan said to rewrite them because text that disagreed with the program caused faults, so each part comes in with the
step that makes it true. `coordinating-flights` and `thinking-with-the-user` matter most. They hold how it talks to you,
what it settles by itself and how work lands.

## What to build, in order

Sizes: S is a small PR, M is a full one, L is several.

| # | Change | Size | Lane and files |
| --- | --- | --- | --- |
| 1 | The five faults above, each with a test that types | M | 3: `agents/omp/adapter`, `crates/engine/fake`. 1: `crates/store/src/sessions.rs` |
| 2 | `boathouse dock`, `boathouse boat NAME` and a list of Boats, for a person at any terminal. Attaching stays inside `crates/host`. A restart brings you to the new terminal | M | 1: `crates/boathouse`, `crates/server`. 3: `crates/host/src/terminals` |
| 3 | Questions: the Dockmaster asks in its chat. A Skipper's `ask_person` goes to its Dockmaster, whose answer settles it | S | 1: `crates/domain`, `crates/store`, `crates/server/prompts`. 3: `crates/engine/src/tools.rs` |
| 4 | News as a count: one line, a 10-second window, and `read_posts` to read. Receipts stay. A post counts as taken when it is read | M | 1: `crates/domain/src/deliveries.rs`, `crates/store`, `crates/server/src/agents.rs`. 3: `crates/engine`, adapter |
| 5 | News of Skippers that ended, failed, wait at a dialog or sit idle with work | M | 1: `crates/domain`, `crates/server/src/crew.rs` |
| 6 | The Dockmaster's own tools: a Skipper's screen and transcript, a post to a Boat without a ticket, a title and an effort for a Boat | M | 1: `crates/server`, `crates/store`. 3: `crates/engine`, `agents/omp/recipe` |
| 7 | Skills and typed commands as part of the engine contract: `/away`, `/back`, `/briefing`, `/offline`, `/reset`, `/scratchpad` and `/plan`. Standing rules in the prompt at every turn | M | 3: `crates/engine`, `agents/omp`. 1: `crates/server/src/agents.rs` |
| 8 | The prompts and skills from airport, with merging and wrapping up as in airport | L | 1: `crates/server/prompts`. 3: where the skills are kept |
| 9 | One ticket from filed to merged, typed in a terminal, on the cheap real model | S | 1 and 3 |
| 10 | The Dockmaster's own checkout, if decided (3) | L | 3: `crates/host/src/git`. 1: `crates/server/src/crew.rs` |

Steps 1 and 2 make it usable. Steps 3 to 5 make it behave like airport, and 6 to 8 make it as good to talk to. Lane 2
has nothing to do, except to keep its checks green where a tool that its tests play changes its meaning.
