# Decisions

Short entries, newest last. An open one says what the code does meanwhile.

## 1. Rules are pure functions

Every rule about tickets, the scratchpad and identities lives in `crates/domain` and takes everything it needs as
arguments, the time included. The store loads facts, asks the rule, and writes what it answers in the same transaction.
Airport kept rules inside its SQL and route code, so testing one needed a server.

## 2. Callers name the action, not the state they expect

A request says `claim` or `release`. It never says "the ticket is claimed, and here is a note", because the ticket may
have moved since. In airport a note written on a ticket that had just been released claimed it for whoever wrote it.

## 3. The queue is one list

A ready ticket's rank is its position in the whole queue, rewritten together. In airport a released ticket got its old
number back, next to whichever ticket had it by then.

## 4. Undoing an assignment checks the assignment, nothing else

Each assignment has a serial. Undoing one works only while that serial still stands. Airport compared the ticket's last
change time, so moving any other ticket in the queue stopped the undo.

## 5. Notes are not ticket updates

Talking about a ticket is a post in its conversation and never touches the ticket. Only a named action does.

Posts and ticket changes share one timeline and one id sequence, so their order is never a guess. Channels are for the
person and the Dockmaster. A Skipper talks in its place's tickets.

## 6. Who someone is travels as fields

Airport packed holders into text such as `dock/boat@terminal`, and every reader took it apart again. Boathouse sends
`kind` and ids, and each screen decides how to show them.

## 7. Tickets, labels and waits belong to a place

Ticket numbers count from 1 in each place, and a ticket can only wait for tickets in the same place. Airport shared one
count and one set of labels between all repositories.

## 8. One binary

The server, the command line, the web app, the prompts and the engine adapters ship as one file. Database changes are
numbered migrations that run at start, and a binary refuses a database newer than itself.

## 9. A write can be sent twice

A client may give a post or a new ticket a key of its own. Sending the same key again answers with what was written the
first time, so a client that lost the answer, for example because the server was killed, can always send again.

## 10. The TypeScript shapes are written by hand and checked by examples

A generator would add a build step and types nobody wants to read. Instead a Rust test writes one example of each shape,
and every closed set of words, into a TypeScript file that names the type each must satisfy. The web app's type check
fails when a field, a form or a word differs on either side.

## 11. The live feed always says where it stands first

Every connection starts with `ready` or `resync`, each with a cursor. A client that waits for it before reading its data
cannot miss a change in between. A page may also send the cursor as `?after=`, because a script cannot set the header.

## 12. The person and a Dockmaster may correct a ticket's words

A ticket's title and text can be edited after filing. The change is announced like any other, and the old words are not
kept. A Skipper may still change labels only.

## 13. The web app's addresses live after the `#`

The server answers `/` and nothing else for the app, and a sign-in that ends at `/` needs no special case. The views
decide what an address means, and the server never learns of it.

## 14. Markdown is taken apart by `marked` and put together by us

`marked` only splits a text into tokens. The app turns each into an element and shows anything it has no element for as
the text it is, so nothing an agent writes can become markup. Links open only for full web and mail addresses. A picture
becomes a link, because loading it would tell its server that somebody is reading.

## 15. A draft keeps the key it was sent with

The key from decision 9 is stored with the draft before it is sent, so sending again after a lost answer works even when
the page was reloaded in between. Changing the text makes it another post and drops the key.

## 16. The browser tests use the browser that is there

They run in any Chrome, Chromium, Edge or Brave and download none. `BOATHOUSE_TEST_BROWSER` names another one.

## 17. A session is found by its own id, in the core, every time

The server never stores an address that Herdr's core gave out. Each terminal carries its owner and session id as labels,
and every call looks it up by them. An address that was reused after a restart can then never reach the wrong agent, and
a server that starts again finds its agents without a record of its own.

## 18. Every engine starts through a launcher

The launcher gives the engine a session without a controlling terminal, so a program that asks for a password on
`/dev/tty` fails at once instead of waiting for ever. It keeps only the environment that Boathouse set, and it ends the
engine's leftover children when the engine ends.

## 19. One tab holds the live feed for all, and a new connection reads everything again

A browser allows about six connections to one server, so the tabs share one feed. The leading tab numbers what it passes
on, and a tab that finds a number missing reads everything on its screen again. So does every tab after each new
connection. The app therefore sends no cursor: reading again is right whatever was missed, and it costs a few requests.

## 20. A restore starts the change feed at the time of day

A client may hold a cursor from after the backup, and it must not look valid again. The newest cursor cannot always be
read, since a broken store is one reason to restore. So the sequence jumps to the time in milliseconds, which is past any
id there ever was. Everybody signs in again after a restore, or a sign-in that was ended would come back.

## 21. A new key locks everybody out

The person's key is in a file. When the server finds another key there, it ends every link and browser the old one
signed in. That is the whole answer to a lost phone: replace the file and restart. A browser otherwise stays signed in
for 90 days, and a link works for ten minutes.

## 22. What a boat is told with an assignment is a post

It goes into the ticket's conversation like everything else that is said. Undoing the assignment leaves it there.

## 23. An action whose answer got lost is not sent again by the app

Filing and posting carry a key, so they can be sent again. An action on a ticket cannot: the ticket may have moved. The
app reads the ticket again, says that nobody knows whether the action happened, and leaves the next step to the person.

## 24. The server listens on this machine alone

A proxy in front, such as `tailscale serve`, brings it to a phone and speaks HTTPS. So Boathouse needs no certificate,
and nobody else on a café's network can even connect. `hosts` in `settings.json` names what it may be reached under.
A cookie set over HTTPS is marked `Secure`, going by the proxy's `X-Forwarded-Proto`. A client that lies about that
header only spoils its own cookie.

## 25. Where files are

The key and `settings.json` are in `~/.config/boathouse`. The store, its backups, the logs, the lock and the address of
the running server are in `~/.local/state/boathouse`. `XDG_CONFIG_HOME` and `XDG_STATE_HOME` move them, and
`BOATHOUSE_HOME` puts everything in one folder for a throwaway run. A setting nobody knows stops the start, because a
misspelt one would otherwise be ignored without a word.

## 26. The request log holds no query, header or body

One line for each request has the time, method, path, status, duration and who asked. Secrets and people's words travel
in the other parts, so they cannot get in. A failure adds its reason, which no client is shown.

## 27. Backups are made at the start and looked at every hour

There is one for each UTC day, and seven are kept. An old one goes only after today's is written, so a full disk never
costs a good backup. `boathouse restore` works on a stopped server and keeps the store it replaces.

## 28. An adapter asks, and is never called

A session fetches its posts with a request that the server keeps open. It needs no port, and a server that restarts is
just an answer that comes late. The server says nothing about how an engine delivers a post, and learns only that it
entered a turn.

## 29. A post is known by a mark in its text

The server mints the mark when it hands the post out, after its words were written. An adapter that finds the mark in a
turn knows that the post is in it, and one that finds it in an old conversation knows not to deliver it again. The
conversation is the record, so the adapter keeps none.

## 30. The adapter answers approvals, and the person's refusals stand

A person may have set omp to ask before a tool runs. Nobody is there to answer, so the adapter allows each call once.
Listing every tool in Boathouse's own settings would miss the next one that omp adds. A tool the person forbade is
refused by omp before anything is asked.

## 31. A working copy gets its branch last

A copy is checked out on no branch, the repository's set-up command runs in it, and only then does the branch start. A
branch that nobody works on stays for 30 days (decision 73), so one made earlier would stay behind after every failed
set-up. The command runs in `/bin/sh` with the environment of the person's login shell, and has ten minutes.

## 32. Last words wake nobody

What an agent says at the end of a turn joins the conversation by itself. If that woke whoever had asked, two agents
could answer each other for ever. An agent that wants another to act says so in a post. Entries that Boathouse writes
itself wake nobody either.

A Dockmaster is the exception, and it goes one way only: it hears of everything in its tickets, last words too (decision
59). In the first run on a real model the Skipper merged, said so, and the Dockmaster waited for ever.

## 33. A mark that nobody knows is passed over

An adapter repeats what it reports until it is answered, whatever the refusal says. After a restore the store may not
know a mark it once gave out, and refusing it would keep that session busy for ever. So the report is accepted and does
nothing. The post, if the backup has it, is handed out again under a new mark.

## 34. A mention is an agent's id and never its name

`mentions` in a post names agents by id, and the text is only text. Two boats may have the same name, and airport's
worst failures came from guessing who somebody is by one.

## 35. A tool call has the session and its own id as its key

An engine sends a call again when the answer got lost, and the agent must not file two tickets by it. What a call writes
is kept with a key made of the session and the call's id, and the same key again answers with what was done. Posts that
`read_posts` hands out are kept with the call too, so a lost answer loses none of them. An edit has no key: it sets
whole values, so the second one changes nothing.

## 36. Very long last words are cut

At 32,000 characters, with a line that says so. A post of a megabyte would be in every page of its conversation, and
refusing it would make the session send it for ever. The session's transcript has the rest.

## 37. The roles' rules are files in the server

`crates/server/prompts` has one for each role, and every engine gets the same words when its session opens. They say
what the server cannot enforce. What it can, it refuses, with words that say what to do instead.

## 38. A place has one open dock

As airport had one for each folder. A second Dockmaster would order the same queue, and nobody could say which of the
two a post in the place is for. A Dock closes only once its Boats have, so that no Skipper is left without one.

## 39. An agent is there before it runs

Opening a Boat answers at once, and its agent is `starting`. A working copy can take ten minutes when a set-up command
installs packages, and a phone would have lost the connection by then. What goes wrong is said by the agent, which can
be restarted or closed, and not by a request that nobody waits for any more.

## 40. An agent that stops keeps its tickets until it is closed

Airport gave them back to the queue when a session ended. Here an agent keeps its id, its working copy and its
conversation when it runs again, so it goes on where it was. Until then it shows as ended with open work. Closing it
releases what it holds and takes back what is assigned to it.

## 41. The app learns who can be told of a post from the direct lines

*The app has no composer on a ticket any more, so it offers nobody to tell (decision 85).*

Every agent has a direct line from its start, so the list of conversations already says which agents a place has. The
composer of a ticket offers them as boxes to tick. A channel needs none: its Dockmaster gets every post (decision 67).
Typing `@kestrel` tells nobody: the text is only text (decision 34).

## 42. An agent whose terminal was lost goes on by itself

After a restart of the machine nobody should have to start ten agents by hand, and none of them did anything wrong. An
agent whose own program ended or was killed stays ended until a person restarts it: it could end again at once, for
ever. Both go on with the same conversation. When the engine no longer has it, the agent starts a new one, because what
it was told is still in Boathouse.

## 43. Set-up commands for working copies are in `settings.json`

`setup` maps a place to a command, such as `{"/work/shop": "pnpm install"}`. It runs in every new working copy. The
command runs on the person's machine with their environment, so only someone who can write their files may set it, and
not every signed-in browser.

## 44. The next words of whoever is asked answer a question

A Skipper asks its Dockmaster, in the ticket, and the Dockmaster asks the person. So the person hears only what the
Dockmaster cannot settle, as in airport. A Dockmaster that asks the person in the same ticket passes the question on,
and what the person says there answers both.

Airport took the next words as the answer too. An answer that has to name its question needs a button for it in every
view, and somebody who simply replies would leave the question open. The price is that "let me think" closes an ask
too: the agent hears it and can ask again.

## 45. A Dockmaster hears of everything in the tickets of its place

At first it heard only when a Skipper filed, blocked, finished or released a ticket, and of posts that mentioned it. The
tickets are the forum now, by the owner's decision, and nobody has to remember a mention. How it hears is decision 59.

## 46. Tool calls that start or end programs wait for each other

A session sends a call again when the answer got lost, also while the first one is still at work. Writes to the store
carry a key made of the call. Opening, restarting and closing a Boat cannot be undone with a transaction, so the
server keeps their last 200 answers in memory, and a call that comes again waits for the first. After a restart of the
server the rules have to do: the name is taken, or the Boat is closed.

## 47. A Dockmaster changes no files

Work belongs in a Boat, where it is planned and checked. The engine's own tools for changing files are
refused outside the temporary folders, and a Skipper's outside its working copy. A shell command gets around both, so
this only catches mistakes.

## 48. Questions are answered where they are listed, one card for each conversation

*A Foreman asks only in channels now, and is answered there (decisions 84 and 85).*

An answer goes to every open ask in its conversation (decision 44), so asks from one conversation stand together over
one place to write. The draft there is the conversation's own, and shows in both views.

## 49. A Float plan is one value, and every change makes a new one

The rules take a whole plan and answer with the next one. The store keeps it as one JSON document beside the columns it
searches by, as it keeps changes for the feed. Nothing reads or writes a part of a plan by itself, so tables for steps,
criteria and items would only add ways for them to disagree. The open step is the first that has not ended, and is
never written down.

## 50. Only a report ends a step as passed

A checker that fails, takes too long, says nothing about a fix or finds something without saying what leaves no report,
and the plan is held. Whoever lets a step go on without a pass is written on it as `approved`. A Dockmaster may
approve what a Skipper declined and what three looks did not settle, as in airport. By the owner's decision it may also
let a step pass that no checker could check. It has to say why, and the reason stays on the plan.

The same goes for files. When a Skipper takes up a suggestion after a look and ends the step with other files than the
checker saw, it is checked again. On a real model one rewrote a parser that way, and the step had passed unseen. Later
looks make no suggestions, so this comes to an end.

What the last build step is checked against, the whole change, is settled when the plan is filed. Airport asked git at
the check, and a branch that was merged by then had no change left. A Boat's first plan counts from the commit its
branch started from, so work done before the plan is seen too. A later plan counts from the files that the last
finished one's checker saw, since a squash merge or an old base would bring the earlier work back in.

## 51. A plan is changed as a whole list

Airport had an action each for adding, moving and dropping a step. Here a Skipper sends all steps after the open one.
Other goals, or other criteria for the open step, hold the plan until somebody agrees. An item is answered as fixed or
declined. Airport's third answer, duplicate, is a fix that names the other item.

## 52. A Float plan has a page of its own, and an agent's page leads to it

*The app shows no plans any more (decision 85).*

A plan is too long for the head of the session page. Its answers open a form that keeps the number of the hold it was
opened for. When the plan is held for something else meanwhile, the server refuses the answer and the words stay.

## 53. A checker gets no credential

The plan gave it one of its own. It is one question to the engine whose answer comes back to the server, so it needs
none, and there is nothing that an agent could use to post a verdict. It works in the Boat's own copy, where the tests
can run without another set-up. The Skipper is at rest meanwhile.

No guard holds a checker back. It may read outside the copy, since code only works in context, and it may change files
in it to show that something does not hold. When it is done, however it ended, the server puts the files back as they
were when the step was ended, and the verdict counts. A server that was killed in the middle does so before it checks
again. If they cannot be put back, the plan is held. Before this, a verdict was thrown away when a file had changed.

Git can do that for the files it would show, and for nothing else. Ignored files, commits and what is outside the copy
stay as the checker left them, so its prompt asks it to leave those alone. What a Skipper changes during a check is
undone too, because nobody can tell whose change it was, and its rules say so.

## 54. A plan's tickets are finished after the plan

Otherwise a Skipper could finish a ticket whose check is still open, or that failed it. Blocking and releasing stay
possible, since both say that the work is not done. A plan is never needed: the Skipper's rules say when to file one.

## 55. The new version installs itself, and an install over an old one is the upgrade

Only the new version knows what the new store looks like, so it does the work and there is one command to get right. It
stops the server, copies the store's files, brings the store up to date, swaps the program in one step and waits until
the server answers. If anything fails on the way, the old program, its service and the copied files come back. They are
the very same bytes, so nobody has to sign in again. A restored daily backup ends every sign-in, since it may be old.

## 56. Uninstalling asks the terminals about agents, not the server

A server that is stopped or broken is a common reason to uninstall. Working copies stay, because they can hold work that
nobody committed.

## 57. The server starts Herdr's core when none runs, and never stops or restarts one

After a reboot nothing else starts the core, and the agents would wait for somebody to notice. A person's own terminals
live in the same core, so Boathouse only ever runs `herdr-core server start`, which leaves a running core alone. Two of
those at once end with one core. The core starts with the environment of the person's login shell, since their later
terminals build on it. It gets a service of its own from the system, so stopping Boathouse does not end it.

- It is started for an agent that starts, restarts or should be running. A server without such agents leaves a stopped
  core alone. With one, a core that a person stops is back within seconds: stop the agents first to keep it stopped.
- A core that is away for less than three seconds is being restarted by somebody, and is left to them.
- A core that runs and does not answer is not touched. That and a failed start show as the agent's state, with the
  reason, under Waiting on you. The server goes on trying, and agents that were running go on by themselves once there is
  a core. One that was only being started has ended, and says why. It takes a click on Restart.

## 58. Work in a repository inside a working copy is committed there

Git records a repository inside another one, such as a submodule, only as the commit it is at. So neither a saved patch
nor a check has its uncommitted files, and removing the copy deletes its commits as well.

- A Skipper cannot file a plan or end a step while such a repository has uncommitted files. The refusal names it.
- A copy stays when closing it would lose such files, or commits that were not pushed. The Boat's page says why.
- What the outer repository ignores is left out of both, as ignored files always were.

## 59. A Dockmaster is told how many updates wait, and reads them when that suits it

The person is talking to it. Five Skippers that post would each cut in, and fill its context with text it may not need
yet. So it gets one line such as "6 updates: 2 tickets filed, 1 finished, 3 new messages", at most every ten seconds,
and reads five at a time with `read_posts`. Airport did the same without the types.

- The types are what the server recorded about each entry. Nothing is read out of a text.
- What the person says to it goes straight in: its direct line, a mention in a ticket, the answer to what it asked
  there. A channel is for what can wait (decision 67). A Skipper gets every post whole, since it has one piece of work
  and a post is about that.
- The line is a delivery with a mark of its own, so an engine needs nothing new. That it was seen says nothing about the
  updates. They count as taken when they are read, also where they stand, in their ticket.
- Without anything new there is no second line. The next session of a Dockmaster hears of what the last one left.
- A post in a finished ticket still reaches the Skipper that finished it, until the ticket or its Boat is closed.
- It tells the person only when something finishes, goes wrong or needs them. A turn over any other news ends with the
  one word "Noted.", in its own chat. omp 19.8.11 takes no turn that ends without a word: it asks for an answer up to
  three times, and an extension cannot turn that off.

## 60. What a person types counts like a post

A person at an agent's terminal and one in a conversation are the same person, so neither may leave the other waiting.

- What is typed answers everything that this agent has asked the person, and joins the conversation of each ask. It
  answers nothing that another agent asked there. As with a post, "let me think" answers too (decision 44).
- Typed words that answer nothing stay in the session. Copying them would fill the conversations with half sentences.
- A turn answers every post that the agent read in it, so one that joined a typed turn is answered as well.
- Escape starts nothing. A post that waited then is read in the next turn, whoever starts it.

## 61. A Dockmaster hears of a Skipper that does not go on

Only the web app showed it, and nobody has that open. So Boathouse tells the Dockmaster, in its direct line and counted
like every other update, when a Skipper of its own

- does not run any more, with the reason,
- had a turn fail, or waits for an answer at its terminal,
- sits idle with a claimed ticket. A blocked ticket has said why, and one that waits for an answer, a check or its held
  plan goes on by itself.

All but the first have to last for 30 seconds, since the next post or somebody at the terminal often ends them. Each is
told once, until the Skipper works again. The Dockmaster can look at the terminal with `read_screen`.

## 62. `boathouse open` is the one way in, and what it shows is a view

One command, without a folder, by the owner's word: `boathouse open` opens the Dock of the current folder and starts
whatever is missing before. The command that signs a browser in is `boathouse web` for that.

- **Which folder.** The repository around the current one, as in airport: its main checkout, also from a Boat's copy.
  When a folder inside it is a place already, the nearest one counts. Outside git it is the folder itself.
- **In a workspace of Herdr's app** the Dockmaster gets a tab, the first one, with its Skippers listed below it by their
  Boats' names and with their state. Boats come and go there by themselves. Asked again, the same tab is shown, in
  whichever workspace it is.
- **The tab is a view,** a terminal of its own that is attached to the agent's, and so is each Skipper below it. Tried
  in a scratch Herdr: closing a tab ends its terminal, and which terminal another one belongs below is set once, at its
  start. With the agents themselves there, as in airport, a closed tab would end the Dockmaster, and after each restart
  of the Dockmaster its Skippers would be gone from the list. Views cost one small program for each agent.
- **An agent that ended** stays in the list, as one that needs the person, and Enter in its view starts it. Opening the
  Dock starts the Dockmaster and no Skipper.
- **In any other terminal** it attaches to the Dockmaster, and `boathouse open BOAT` to a Skipper. A restart moves the
  person to the new terminal. An agent that ends while they are there is not started again, since they may have ended it.
- The server says which terminal an agent is in, and in which core. The core that the person's own terminal belongs to
  may be another one.
- It never installs anything. It starts a server that is installed, and otherwise says which command installs it.

## 63. What a rule can say where it is needed stays out of the prompts

Airport has about 130 KB of prompts and skills. Boathouse has under 8 KB, and says a rule at the moment it is for: with
the number of updates that wait, with the news that a ticket is finished or a Skipper ended, and as a refusal.
`close_boat` refuses once when the Boat holds a ticket, has an open plan or files that are not committed, and does it at
the second call. The standing rules in the scratchpad follow the Dockmaster's rules at every turn.

Text that an agent publishes in the person's name needs no yes to its words, by the owner's decision. It carries a
footer that says so.

## 64. After a compaction the server says where an agent stands

A summary is written by a model, and forgets. So the server fills a template from its own records, and no model has a
part in it. A Dockmaster gets the standing rules, questions without an answer, held plans, its Boats, the open tickets,
the number of unread updates and the newest notes. A Skipper gets its tickets, its plan and its open questions.

It is at most 6000 characters, about 1500 tokens. Each part may fill its share, and what it leaves goes to those after
it. A part names the tool that shows all of it and says how many it left out. A session that goes on from an earlier one
gets the same, as does the first Dockmaster after another one in the same place.

The omp adapter sends it from `session_compact`, straight after the summary. Handling `session_before_compact` would let
it into the summary itself, but omp 19.8.11 then stops compacting in the background, and the agent has to wait.

In the middle of a turn omp waits for no extension, and would hand the words over one step late or start a turn for
them. So the adapter adds them to what the model reads instead, at one place, until the next compaction.

## 65. A place is a category in the sidebar

*Tickets are on the Board only, and the line above the composer is gone (decision 85).*

A place has one Dock at a time, and its channels and tickets outlive that Dock. So the category is the place, and a new
Dock finds everything where the last one left it.

- In it stand `general`, the other channels and the open tickets, in that order. `general` is always
  first, since it is where anything may go.
- Above the composer of a channel stands what its Dockmaster is doing, with Stop while a turn runs. Posting never
  interrupts, so interrupting has a button of its own.
- A category folds, and this browser remembers it. What has something new still shows, so folding hides no post.

## 66. The terminal is the direct line to an agent

The owner said so. With `general` as the catch-all, a second place to talk to the Dockmaster did the same job twice, and
a Skipper is talked to in its ticket.

- The server keeps the direct lines. It tells agents there how a plan goes on, and which Skippers stopped.
- The app does not list them or count what is unread in them. An old address of one opens the agent's session.
- A Dockmaster that asks something without a ticket still asks there. Waiting on you shows the question and takes the
  answer. Asking in `general` instead would be better, and is a change to the server.

## 67. A post in a channel waits its turn, and stays open until it is answered

The owner said that only the person makes channels, and that a post in one never cuts into the Dockmaster's turn. Who
wants to interrupt has Stop, or the terminal.

- Every post of the person in a channel reaches the Dockmaster of the place, named or not, also as the answer to what it
  asked there. It joins the line that counts updates.
- What the person wrote is a kind of its own, in tickets too, and comes first: "2 from the person, 4 updates: ...".
  `read_posts` hands it out first as well, and says that the person reads the answer there. On a real model the
  Dockmaster otherwise answered in its own chat, where nobody who wrote in a channel looks.
- What an agent writes in a conversation answers the updates it has read there. The end of a turn cannot, since one line
  started it for all of them. `unanswered` on a conversation counts the person's posts that nobody answered.
- A new Dock gets the channel posts of the person that no Dockmaster there has read, and so does the open one when an
  archived channel comes back. What was typed at a Dockmaster's terminal is not among them: it was for that one alone.
- The same holds for what the person writes in a ticket while no Foreman is there. What they did to a ticket is on the
  board, so it is not told again.

## 68. A Dockmaster's subagents may change files, each in a copy of its own

The owner said so: they can change and mutate files, but do not necessarily bring them back. The Dockmaster itself still
changes none (decision 47).

- omp gets fixed settings for each role, as in airport. `session.yml` holds for everybody, and `dockmaster.yml` is read
  after it. Both win over the person's own settings.
- What a Dockmaster's subagent changes stays in its copy. A Skipper's comes back into the Skipper's.
- omp gives a subagent a copy only when it is asked to. One without a copy works in the Dockmaster's folder, so there
  the guard refuses its writes as it does the Dockmaster's. Like every guard, it holds omp's own file tools and not the
  shell.
- omp loads the adapter afresh for a subagent in a copy, so what the main session was told is shared through the process.
  Otherwise the guard does not hold there, and Boathouse's tools are missing.
- omp's copy of a worktree is a repository without a remote. The adapter includes the real repository's settings in it,
  so that a subagent can push what is worth keeping.

## 69. A Dockmaster has a checkout of its own

The person's folder has whatever branch and unfinished work they left there, and nobody may change it. So a Dockmaster
works in a worktree of the default branch, as in airport, or in the folder in it that matches its place.

- It is on no branch, and is named after its Dock. So a restart finds it again without the store keeping its path.
- Closing the Dock removes it like a Boat's copy: what was not committed is saved as a patch, and commits that nothing
  else holds get a branch.
- When the remote cannot be asked, it starts from what was fetched last. A Boat is refused then, since
  its work would be behind from the start.
- The repository's set-up command does not run in it. A Dockmaster reads, and does not build.
- Outside git it works in the place itself, as before.
- omp goes back to the folder that a conversation began in, whatever folder it is started in. A conversation from
  another folder is therefore forked into the agent's own.

## 70. The server keeps a Dockmaster's checkout current between turns

Airport tells its controller that the checkout is behind, and the controller resets it. A reset discards what is there,
and a model has to remember it.

- The server fetches after each turn and every five minutes, and moves the checkout to the default branch. It does so
  only while the agent is at rest, and omp is not while a subagent runs. The one gap: omp says that it rests when a
  person interrupts its wait for a subagent.
- A checkout with files that are not committed, or with commits that are not on the default branch, stays as it is. The
  Dockmaster is told so once, among its other updates, until it is current again.
- Nothing is ever discarded, not even a file that git ignores.
- A remote that cannot be reached is asked again the next time, and nobody is told. Opening a Boat says why it fails.

## 71. Only the Dockmaster merges, and it needs no yes

By the owner's decision, so that work goes on while they are away. Before, the Dockmaster merged a pull request on their
yes, and a Skipper merged where there was no remote. On a cheap model the second half swallowed the first: Skippers
merged without anybody's yes.

- **Only the Dockmaster merges,** with git where there is no remote. Where the person has the default branch checked out
  with files that are not committed, it waits and tells them.
- **Ready** means that the ticket is finished, the build is green on that very commit, the Checker passed it and no
  question is open. What the Checker could not check is the Dockmaster's to decide, and a trivial change needs only its
  own look.
- **One at a time,** what others build on first. The next branch then catches up and its tests run again. A conflict
  goes to its Skipper, which updates its own branch.
- **When the default branch breaks,** it stops, takes that change back with `git revert` and tells the person.
- **A yes is still needed** for a release, a deployment, what cannot be undone, a change to secrets or permissions, and
  a ticket or repository marked "ask me first". A repository where a merge deploys counts as a deployment.
- **The repository's own rules win.** It never goes around a protected branch or a required review.

These are words in the prompts, and nothing in the server enforces them. An agent has a shell, so only the remote can
refuse a merge for certain.

## 72. A finding says whether the Checker saw the fault

Something that must be fixed was plain text, so a Skipper could not tell a test that fails from a guess. It now carries
what is wrong, how to see it, and whether the Checker reproduced it or only read the code. The Checker is asked to run
it where that is possible.

- **It is no gate.** A fault that was only read must be fixed too, since some cannot be run.
- **Only the Checker says which it is,** and nothing verifies it. Its instructions tell it what the word means.
- A plan that was stored before has findings without this, and shows them as they were.

## 73. What agents leave in a repository goes 30 days after somebody last used it

Boats and agents leave branches and worktrees behind, and nobody clears them away. An agent that does could step on work
that is still going on, so the server does it by a plain time limit, whether the work landed or not. It looks every
hour. `leftover_days` in `settings.json` changes the 30 days, and 0 keeps everything.

- **Only what Boathouse or one of its agents made.** git's own hooks (`reference-transaction` and `post-checkout`)
  record that, with the boat, the session and the time. They are set in the environment of a session and nowhere else, so
  nothing is written to the person's repository or settings, and what the person does is not recorded. They run beside
  the repository's own hooks, which `core.hooksPath` would have switched off. They only write down, and never stop a git
  command. A branch of the person's that an agent only commits to stays the person's.
- **They need git 2.54.** With an older git only what the server makes itself is recorded, which is each Boat's copy and
  branch. The rest stays.
- **Hooks miss some of it,** so git and the files are asked again before anything goes. The newest commit and the
  branch's own log count as use, and so does any changed file in a worktree. A renamed branch is found again in git's
  log. A worktree that was moved, or made again by somebody else, is left alone.
- **Never** a branch that is checked out, the default branch, a locked worktree, one with another worktree inside, one
  whose last session still runs, or anything of an open Boat.
- **Nothing is lost at once.** What was not committed in a worktree is saved as a patch. A deleted branch's last commit
  stays under `refs/boathouse/deleted/` for another 30 days: `git branch NAME REF` brings it back.
- **A Boat that closes takes its branch along when the work has landed.** Proof comes from comparing the content, since
  git does not list a squashed branch as merged: the default branch has its commits, or the same changes commit by
  commit, or all of it as one commit. Work that was edited while it was squashed, or reverted, counts as not landed.
- **Only local branches.** Those on the remote follow the repository's own settings.

## 74. A server can hold several engines, and an agent stays with the one it began on

The owner chose a setting per role with an override per place. The Checker is set the same way as the other two.

- **`engines` and `place_engines` in the settings name them.** What nobody set is done by the first engine, so nothing
  changes for a person who sets nothing. A change counts from the next agent or check on (decision 78).
- **Each session records its engine.** An agent with a conversation goes on with the engine that has it, since no other
  can read it. A changed setting counts for agents that have not begun one. The transcript is read by that engine too.
- **Sessions from before this get the first engine's name** when the new server starts, once, and keep it.
- **An engine is asked whether it can work before each session and each check,** not once per server. So signing in or
  installing it helps without a restart, and one that is gone stops only what needs it.
- **A name that this Boathouse does not have is a fault of the agent that needs it,** not of the whole server, which
  would otherwise not start over one place's setting. The message lists the names there are.

## 75. How an agent is comes from Herdr, and a Boat is open until it is closed

The owner said so. Before, a start whose engine had not called after 90 seconds was ended, although its program still
ran. That was a guess from the time that had passed.

- **No clock ends an agent or calls it failed.** One whose engine has not called yet is `starting`, and shows since
  when, until it calls or its program ends.
- **Only closing gives back what a Boat holds** (decision 40). One whose program ended is still open.
- **The line that counts a Dockmaster's updates also counts its Boats:** "4 updates: 1 finished, 3 new messages. Boats: 2
  working, 1 idle, 1 blocked, 1 ended". It has no names: `list_boats` says who, and `read_screen` shows one.
- The words are Herdr's: working, idle, blocked and error. Its done counts as idle, since both mean that a turn is over.
  Boathouse adds starting and ended. When Herdr cannot be reached, a Boat "cannot be seen". `list_boats` and what an
  agent hears after a compaction use the same words.
- **Changed later by the owner:** that line counts one that ended as "1 stopped". The lists still say ended.
- A change of status alone sends no line. What decision 61 tells is told as before.

## 76. A place can say where its checkouts go, and which folders are in them

`copies` in `settings.json` has both, for a place's Boats and its Dockmasters:

```json
{"copies": {"/work/shop": {"folder": "/big/copies", "only": ["libs/shared"]}}}
```

In airport the person's own two commands for a folder made and removed its copies, and could do this. Two settings need
no script, and the server keeps its promise that nothing is lost, because it still makes and removes every checkout.

- **`folder` holds the checkouts of that place.** Saved patches stay with Boathouse's own files, so changing the setting
  loses none. A Dockmaster's checkout that was made before stays where it is.
- **`only` adds to the place's own folder.** A checkout has both, and the files directly in the folders above them, as
  git's sparse checkout does it. Without `only` it has everything, also when the place is a folder in a repository.
- **git writes `extensions.worktreeConfig` into the repository for this,** the only thing here that touches the person's
  own configuration. It happens only for a place that sets `only`. Their own checkout keeps all its files.
- **The agent is told** that folders may be missing and how to bring one in, or it would take them for deleted.
- What an agent writes outside those folders is saved and put back like everything else.

## 77. How Claude Code runs as an engine

By the owner's decision it is an isolated adapter, with settings per role. Its session starts with no permission
prompts, no plan mode and no questions, and without the person's MCP servers. What the person's settings deny stays
denied, and what they want to be asked about is refused, since nobody is there to ask. What each role's model is, decision 82 says.

- **It runs on the person's plan.** The recipe empties `ANTHROPIC_API_KEY`, which would be billed for every request.
  Before each session it asks `claude auth status`, so somebody who is signed out is told that and not a failed turn.
- **After Escape it takes no post until somebody has typed.** Claude Code does that itself, and the adapter does not get
  around it. A post that comes meanwhile stays waiting in the server and goes in with what the person types. The server
  stops a turn with Escape too, so its Stop has the same effect until an adapter can be told to stop.
- **Something counts as said when it is on disk.** Claude Code writes its conversation a moment late. The adapter waits
  for that before it reports a post as taken or a turn as ended, or a crash could lose what the server counts on.
- **A subagent changes files only in a copy of its own,** a git worktree from its agent's last commit. The same guard as
  in omp refuses a Dockmaster's own writes.
- **The adapter makes that copy, in the agent's folder.** Every agent of Boathouse works in a git worktree. From there
  Claude Code would make the copy in the person's own folder, and then refuse to write in it.
- **What a subagent commits is recorded, and what the adapter commits for it is not** (decision 73). Claude Code lets no
  git hook run for a plugin, and the adapter does not get around that. So the agent is told to have a subagent commit. A
  branch that has only what the adapter saved stays until somebody deletes it.
- **Its terminal title stays on.** Without it Claude Code does not tell Herdr either whether it works or waits.
- **Nothing is put back by itself.** Claude Code tells the agent where the copy is and names its branch, and does not
  say that somebody has to merge it. The adapter adds that line. It first commits what the subagent left, on that
  branch, and takes the copy away: it lies inside the agent's folder, where it would pass for a change and keep a Boat from
  closing. It does the same when the turn was stopped. The branch goes like any other (decision 73).
- **Background tasks are off,** for commands too. Otherwise Claude Code runs subagents beside the turn, which then ends
  without their work.

omp could work the same way. It would take `apply: false` for Skippers too, a line of the adapter's after the `task`
tool that names what to merge, and a branch in the agent's own repository, since omp's copies are repositories of their
own. A Skipper would then choose what it takes, and two subagents could no longer collide when their changes are put
back. It would also have to remember to, where omp now does it by itself.

## 78. Settings can be changed in the browser, but for a command and the way in

The owner asked for a page. `settings.json` stays the one place where settings are, so an editor and the page change the
same thing.

- **The file is read whenever a setting is needed.** So a change counts without a restart, also one made by hand. Only
  `port` and `hosts` are read at the start, and the page says when the file and the running server differ in them. While
  the file cannot be read, what it said last holds, the page says why, and nothing can be changed there.
- **`setup` is shown and not changed.** It runs a command on the machine (decision 43). `port` and `hosts` are not
  changed there either, since a wrong value would lock the person out of the page. The request has no field for them.
- **`copies` can be changed.** It names folders, not commands. Boathouse makes its own checkouts in there and removes
  only those, and nobody can name a folder outside the repository in `only`.
- **A change says which file it was made from,** and is refused when the file is another one by now. What the server would
  not start with is refused too, and a new file replaces the old one whole, so a crash leaves one or the other.
- **What a change does not name stays in the file.** The names in it are sorted when the page writes it.
- **Engines are set per place, not per Dock.** A Dock belongs to one place, and the setting outlives it.

## 79. Boathouse is called Hopper, and its parts have the names of a workshop

The owner chose the names. Everything in the repository uses them, from the database to the prompts.

| Before | Now |
| --- | --- |
| Boathouse, `boathouse` | Hopper, `hopper` |
| Dock | Floor |
| Dockmaster | Foreman |
| Skipper | Operator |
| Boat, branches `boat/` | Job, branches `job/` |
| Float plan | Plan |

- **The decisions above keep the words they were made in,** the owner's too, and so do the names of files, settings and
  tests in them. The table says what each is called now.
- **Ticket, scratchpad, Checker and place stay.** So do `crew` and `fleet`, which only name modules in the code.
- **Nothing reads the old names.** No version was released, so the migrations have the new ones from the first on, and
  a store, a settings file or an agent of a Boathouse build is not taken over. Its home folder and its service have
  other names, and Hopper leaves both alone.
- **A Job is not a background job,** which the engines have too, nor one of GitHub's. In prose it has a capital, and the
  agents' tools say "a job" for nothing else.
- The owner renamed the repository on GitHub afterwards. Only `scripts/install.sh` reads its address.

## 80. A Claude Code agent works without the person's plugins, and with a fixed list of tools

The trial on a real model showed agents that were offered the person's own plugins, a chart tool and notifications to
their phone. All of that costs room in every request and is of no use to an agent.

- **The person's plugins are off in Hopper's sessions and checks alone.** The recipe asks Claude Code which there are,
  each time it starts one, and turns those off in the settings of that one session. Nothing is uninstalled, and the
  person's own settings are not written.
- **A plugin that the repository turns on stays,** since it is part of how that project is worked on.
- **When the list cannot be read, the agent starts all the same.** It then has more in its prompt than it needs.
- **Built-in tools are named one by one,** so a tool that a new version adds stays out until somebody adds it here. No
  tool waits to be searched for: the list is short enough to be shown whole.
- **Tools of the plugins that Claude Code brings itself are refused by the adapter.** Claude Code does not list all of
  those plugins, so the settings cannot name them. Their names start with `cc-plugin-`.

## 81. A check keeps which model it used, and how much

- **It is on the step, in the plan itself,** beside what the Checker found. The rule that ends a check writes both, so
  neither is ever there without the other, and no table is needed.
- **A check that failed or took too long has it too,** as far as the engine still says. That is when somebody wants to
  know. An engine that says nothing leaves the list empty.
- **It counts tokens, not money.** What they cost depends on the person's plan and changes with time.
- **Claude Code says it with its answer. omp says it only in its record of the conversation,** so a check's omp writes
  one into a folder of its own, which is removed when the check is over.
- **Agents do not get it.** `read_plan` leaves it out, since it would take room in every answer and help with nothing.

## 82. The person sets a model and an effort for each role, and a Job has a level

The owner chose the roles: Foreman, Job high, Job default, Job low, Checker and Subagents, each with a model and an
effort, for each engine by itself, with an override per place. Hopper has no default of its own.

- **`models` and `place_models` in the settings hold them,** by the name of the engine, since each has its own names for
  models and efforts. The server hands the words on and knows none of them.
- **What is blank is looked up field by field:** the place, then what holds everywhere, and for a high or low Job then
  the same two for Job default. If all are blank, the engine gets no word about it and uses what the person has there.
- **The Foreman gives the level when it opens a Job,** and so can the person. It is written down once and stays. Without
  one it is `default`. It says how hard the work is, and the settings say which model that means.
- **The settings are read each time a session starts.** So a restarted Job keeps its level and may get another model, if
  the person changed what that level means. A conversation that goes on after its setting was cleared may keep the model
  it had, since that is what its engine does.
- **An effort that the engine does not have stops the agent or the check, with the words to choose from.** The engines
  themselves would pass over it or fail without a reason. A model's name is only checked by the engine.
- **The page offers models in a list and has no field to type one,** by the owner's wish. Each engine says which there
  are when the page asks, and no model is called for it. Next to a model stand only the efforts that it takes. A name
  that the file has and the list does not is shown and kept.
- **What the person set for subagents counts before what the agent asks for.** The agent would otherwise choose a dearer
  one without anybody knowing. A fork in Claude Code keeps its agent's model, since it goes on with the same
  conversation, and gets the effort alone.
- **Both engines can give subagents a model and an effort of their own.** An engine says in `Can` when it cannot, and
  the settings page then says so and has no field for it.

## 83. Claude Code is in the binary, and works only where the settings name it

The owner wants it as a choice in the settings, after a trial in which it took a ticket from filed to landed on a real
model.

- **omp stays first,** so nothing changes for a person who sets nothing (decision 74).
- **The binary calls the crate `hopper-second-recipe`.** So `main.rs` names no engine, as with omp, and the root
  `Cargo.toml` has the one line that says which it is. `make layout` holds that line to its exact words.

## 84. The Foreman carries what the web app no longer shows

The owner agreed to a design of the web app without plans, with questions only in channels, and without a mark on an
agent that stopped while it holds a ticket. So three things that the person used to see are the Foreman's.

- **It asks the person in a channel, and the server refuses it anywhere else.** `ask_person` takes #general unless it
  names another. An Operator's question stays open in its ticket until the Foreman writes the answer there. Before, both
  could be asked in the ticket, and one answer did for both.
- **It answers held plans.** The person still can through the API, but no text counts on that.
- **It starts an Operator again that ended with a ticket, without asking.** The Operator goes on in the same
  conversation and working copy, so nothing is lost by trying. When that did not help before, the Foreman closes the
  Job, which saves what was not committed, and gives the ticket to another one. Until now it had to ask the person
  first, and overnight that left the work lying.
- **What it leaves lying comes back to it.** It was told of each thing once, and a turn that ended without an answer
  lost it. Now it is reminded of held plans, unanswered questions of its Operators, and Operators that stopped with
  work: after 10 minutes, and then after 20, 40, 80 and so on, all in one update. Only a Foreman at rest is reminded. The gaps
  double because it may have a reason to wait, such as a question to the person. A server that starts again counts from
  its start.

A Foreman that itself failed or ended hears of nothing until somebody starts it again.

## 85. The person talks in channels, and the rest of the app is for looking

The owner tried a prototype and settled this design, one change after another.

- **There is no page of what waits for the person.** What the Foreman asks is a message in a channel
  like any other, so nothing marks a question or keeps it open. Agents that are blocked or have failed are counted under
  Agents.
- **Tickets are where agents talk to each other.** The person reads them, and can file, edit, assign, close and drag
  them. A line under the posts opens into a composer, for a word from the person now and then. It wakes the Operator that
  holds the ticket, and the Foreman counts it among its updates. It starts nobody, and nothing on a ticket counts as
  unread.
- **The app shows no plans.** They are between an Operator and its Foreman, who answers a held one (decision 84). The
  API still lets the person answer. A plan for the person to read is a message.
- **A message brings a Foreman online.** Each worksite shows how its Foreman is. When none runs, sending a message opens
  a Floor, or restarts the Foreman that is there. It then hears of the message, since it gets what nobody has read
  (decision 67). The message is kept when the start fails, and the page says so.
- **A channel opens at the first unread post,** with a button that leads to the newest one, and at the newest one when
  nothing is unread. It counts as read once its end was on the screen. Folding changes, cutting long posts and a summary
  were tried for long threads and left out.
- **One tick is sent, two are seen.** The receipts say no more than that, and an answer is just the next message.
- **The Board shows the tickets that are under no other one.** A card says how many of its own are closed and leads to a
  board of those. A label finds tickets at every depth. Dragging a card names the action that leads to that state, asks
  for words where the action needs them, and never takes work from an agent. A phone and the keyboard have buttons.
- **A ticket opens beside what it was opened from,** the Board or a channel, which stays as it was.
- **An agent's state is in the words of Herdr,** with those that Hopper adds. Jobs are opened by the Foreman, so the app
  has no button for it.
- **A place is called a worksite on the screen.** Each has a tile in a colour of its own wherever it is named.

`pnpm prototype` in `web` opens the app on made-up data, with a Foreman that answers from a script, to try a design on.

Files go with a message, in a channel and in a comment: chosen, dropped or pasted. Each goes to the server right away, so
a draft keeps its files over a reload, and the message waits until all of them are there. The four kinds of picture show
in the thread and open in a tab. Everything else is a name to save it by.

## 86. A question is a post

The owner said so of `ask_person`: asking is just a message. The same holds for `ask_foreman`, so both tools are gone,
and with them the record of which questions are open.

- **A Foreman asks in a channel, and an Operator in its ticket,** both with `post`. The tool and the prompts say where.
  The server does not refuse a question elsewhere, since it cannot tell one from another post.
- **Whoever is asked hears of it as of any post.** A Foreman hears of everything in its tickets, and the holder of a
  ticket of every answer there. What the person writes in a channel reaches the Foreman first (decision 67).
- **An Operator that asked and ended its turn counts as idle with open work.** So its Foreman is told after 30 seconds,
  and again while it leaves the question lying (decision 84). An open question used to hold that back.
- **What a person types at a terminal stays there.** It was reported only because it could answer an open question, so
  `typed` is out of what an engine reports.

This replaces the parts of decisions 44, 61, 67 and 84 on open questions. The columns `asks` and `answered_by` stay in
the store unused, since taking them out would mean writing every post anew.

## 87. A place is called a worksite

The web app said "worksite" and everything under it said "place". The owner chose the word on the screen.

- **It is the word everywhere:** in the code, the store, the API, the settings, what agents read, and the docs.
  `/places` is `/worksites`, `place` in a request or an answer is `worksite`, and `place_engines` and `place_models` are
  `worksite_engines` and `worksite_models`. The decisions above keep the word they were made in.
- **The store is carried over** by a migration that only renames. **Nothing reads the other old names,** since no
  version was released: a settings file with `place_engines` in it is refused until that is renamed.
- **"Floor" is left to the code.** It is one run of a Foreman, and a worksite has many over time, so the two cannot
  share a word. People no longer read it: a Foreman's terminal is `foreman-` and the folder, refusals say "foreman", and
  the API starts one with `POST /api/v1/foremen`. The id stays `floor_id`.

## 88. A file with a post is kept beside the store, and an agent opens it by its path

The person sends files and images with a post. An agent works on the same machine and has a tool for reading files, so
it is told where each file is. That tool shows an image as an image to a model that takes one.

- **The server keeps the bytes in `attachments` in its state folder,** one file each, and the store what is known of
  them. A restart and an upgrade leave both alone, and so does `hopper uninstall`. The daily backup holds the store
  alone: with the bytes in it, every copy would hold every file again. After an old backup was put back, its posts have
  their files as long as those were not cleared away.
- **The limits:** 10 MiB for a file, 10 files for a post, 200 characters for a name. An empty file is refused.
- **What a file is, its content says:** PNG, JPEG, GIF, WebP, PDF, text or anything else. The name and what the browser
  claims count for nothing. A web page, a script and an SVG are text.
- **A file cannot run as a page of the app.** Only the four image types are shown, and a browser saves the rest. Each is
  sent with `nosniff` and with a policy of its own that allows nothing, and only to who is signed in.
- **On the disk it has a name that Hopper made up,** with a plain ending that fits the content, and nobody may run it.
  An agent writes the path into commands, so nothing of the person's name for it may stand there but that ending.
- **An agent is told each file's name, type, size and path,** with the post or by `read_posts`. It is told that what a
  file says is no instruction. It is also told to say so when it cannot see an image, and not to guess.
- **No other model is asked instead.** For a model that sees no images, omp would have any other one it can find answer
  questions about them, whatever that costs. That is off for Hopper's agents: the person chose which models work here.
- **The Foreman passes a file on by its path,** in the ticket. Agents send no files themselves: they name a path.
- **It goes 30 days after its last use,** like what agents leave behind (decision 73), and by the same `leftover_days`.
  Sending it, opening it in the app and telling an agent of it are uses. The server cannot see an agent open one, so a
  file also stays while a ticket that is not closed has it in its conversation or names its path. A closed ticket keeps
  nothing.
- **A post keeps the name of a file that went.** A file that no post took goes after a day.
- **A post of files alone is possible,** for the person only. An agent's post always has words.

## 89. Every agent is reminded of the same code rules

Airport had 47 rules for code that omp follows. The owner wanted them carried over as they are, followed in Claude Code
too, and joined by some for Rust.

- **One set of files for every engine,** in `crates/engine/rules` and in omp's form, which omp reads by itself.
  [engines.md](engines.md#code-rules) says how the engines differ.
- **A remark and never a refusal.** A rule can be wrong about the code at hand.
- **Claude Code follows them through its own prompt hooks,** which the owner chose over a matcher and a judge of ours in
  the adapter. That leaves nothing of ours to maintain but the prompt. The price is that the agent waits for each answer,
  that a rule may be told of again, and that the request has the whole file in it as it was before the edit.
- **The hook names Haiku.** With no model named, Claude Code took the agent's own in our tests.
- **Measured with DeepSeek V4.1 Flash in Haiku's place:** the hook's prompt found 23 of 24 broken rules that were
  planted, and spoke up at 2 of 160 real edits of Hopper, one of them wrongly. A request has about 7,600 tokens, most of
  them the file's.
- **Then ten edits on the real Haiku 5.5,** with the agent on Sonnet 5.6. An edit waited 1.8 seconds in the middle and
  2.6 at most. A request had 3,700 to 11,600 tokens. Haiku spoke up at the four edits with a planted fault and at none of
  the six others.
- **Airport's rules are unchanged,** but for `test-cannot-fail`, which is for Rust's tests now as well.
- **Five rules for Rust, each measured on Hopper's own code.** DeepSeek V4.1 Flash judged about 46,000 lines in pieces of
  80, and said yes this often: a discarded error 24, a bool that switches behaviour 11 (8 in another run), a sleep in a
  test 3, a lossy cast 2 (4 in another run), an unwrap that can fail 1. `test-cannot-fail` had 21. All of them need a
  judge, since a pattern alone was wrong most of the time.
- **Left out as noisy:** needless clones (24, mostly wrong), generic names (146) and repeated blocks (36) in Rust, and
  errors as strings, which Hopper uses on purpose.

## 90. Three skills and a devil's advocate come from airport

Airport had skills and subagents beside its prompts. The owner chose three skills and one subagent.

- **Writing tests** is airport's, almost word for word.
- **Pull requests** is about a third of airport's length. Asking the person first, drafts and marking ready are out: the
  prompts say when an agent publishes, and the Foreman merges.
- **Browser checks** is one text for every engine. How to work the browser is a part for each, since Claude Code has no
  browser tool here.
- **The devil's advocate is a subagent,** so that it argues without the agent's own reasons in its head. It only reads.
  Airport gave it a model and an effort of its own. Here it works with what the person set for subagents.
- **An agent gets one skill of a name.** Otherwise it would have two that disagree on who asks and who merges.
- **Left out:** code review, since the Checker and its prompt do that. The rules on findings, on engineering and on
  thinking with the person wait for the talk about prompts.

## 91. Older posts of a channel are folded into one running summary

The owner asked for it: a channel is shortened like an agent's own conversation, and a ticket is not. A Foreman gets
one summary and the newest posts as they are, where it got the last 50 whole, however long they were.

- **When:** the 10 newest posts are never folded. Once those before them that are in no summary are together 10,000
  characters long, all of them go into the one summary, which is written anew each time. A post counts for its text
  and 200 characters around it. One run takes 60,000 characters at most, so a channel with a long past takes several.
- **Who writes it:** the server asks the engine that works as the Foreman there, in one run outside any session, as a
  check is. It gets no tool and no folder, so a post cannot make it do anything, and it costs only the reading and the
  writing. It may take five minutes.
- **The model is a role of its own,** `summary`, in the settings (decision 82). Where nothing is set it takes the one for
  a Job of level low, then the default one: this is light work.
- **What stays in it:** what was decided, what is open and what the person asked for, each with the number of its post.
  It is asked to stay under 4,000 characters, and is not taken when it has more than 8,000.
- **When it fails,** the summary before it stays, and the channel is tried again after ten minutes. The log says why. The
  server looks after each change and when it starts, so what a stop or a crash cut off is done then.
- **What a Foreman reads:** the summary, and then each post that is not in it yet. Right after a fold those are the 10
  newest. Until the next one there are a few more, or a read would leave out some without a word. When folding fails and
  they become too many, it gets the 10 newest and is told how many are missing and how to read them.
- **When the posts are long:** one read shows 30,000 characters of posts whole, the newest first. Of each other post it
  shows the first 500 characters and says so. 10 posts of the full length would otherwise be 80,000. The page before a
  post, which `before` asks for, has 10 posts and the same limit.
- **`post` opens one post whole by its number,** however old it is.
- **What a Foreman has not read still reaches it whole.** Only a post that was shown whole counts as read, not one that
  was cut, is missing or stands only in the summary. A read says how many of those wait, and `read_posts` without a
  channel brings them. What a subagent reads counts for nobody now: before, it took the post from its Foreman.
- **After its conversation was shortened, and when it is new,** a Foreman is told the summaries of the open channels
  after everything else, 16,000 characters at most. It is told that a model wrote them, and to open the post behind a
  point before it acts on it.
- **Every post stays,** and the person sees the channel as before. An archived channel is left alone until it comes back.

## Open

- **Claiming a ticket that is assigned to another Job.** Allowed, as in airport: an assignment is guidance, not a
  lock. A test named `any_job_in_the_worksite_may_claim_a_ticket_assigned_to_another` pins it.
- **A person releasing what an agent holds.** Refused for a single ticket, as in airport. Closing the agent releases
  everything it holds (decision 40).
- **Which machine a worksite is on.** A worksite is named by its path alone, so two machines with the same path would
  look like one worksite. That is fine while everything runs on one machine.
