# Agents

One folder per engine. An engine's folder is the only place that may name it, its flags, its files or its session ids,
and `make layout` fails when anything else does.

The contract between the server and an engine is in [docs/engines.md](../docs/engines.md). In short:

- An engine is started headless. Nobody has to attach to its terminal, and nothing waits for an answer there.
- Tool definitions and their handlers live once, in the server. An adapter only exposes them the way its engine likes.
- The server learns whether an agent is working or idle from the host, never from a call the adapter makes.
- The adapter keeps what only it can do: the agent's identity, picking up messages, handing in the final answer,
  exposing tools, and guarding what the agent may touch.
- A fake engine stands in for a real one in tests, so the seam is tested without any engine installed.

## omp

- `omp/recipe/driving.md` is how to work omp's browser, and `devils-advocate-head.md` the front of Hopper's subagent.
  The rest of both is in `crates/engine`, for every engine.
- `omp/recipe` is the Rust half, linked into the binary: how to start and resume omp, its settings (`session.yml` for
  every agent, `foreman.yml` on top for a Foreman, `once.yml` for a question), its transcripts, and one question
  outside a session. `subagent-effort.yml` is added when the person set an effort for subagents. The crate is called `hopper-recipe`, so that the binary that links it does not name the engine
  either.
- `omp/adapter/adapter.ts` runs inside omp, which loads TypeScript as it is. It has no build and imports only Node's own
  modules. Check it with `pnpm install && pnpm check` in its folder.
- The tests run real omp with a stand-in for its model, and are skipped where omp is missing.
  [docs/handover.md](../docs/handover.md) says how to run them all the same.

## Claude Code

The second engine in the binary: it works where the settings name it, and omp does the rest. The binary calls its crate
`hopper-second-recipe`, so as not to name it. Its tests have the whole binary with it alone in `recipe/examples`.

- `claude-code/recipe` is the Rust half: how to start and resume Claude Code, its settings and tools, its
  transcripts, and one question outside a session.
- `driving.md` and `devils-advocate-head.md` beside it are for the same as omp's.
- `claude-code/adapter` is a plugin that Claude Code loads as it is, with one module, `hooks/adapter.ts`. It has no
  build and imports nothing. Check it with `pnpm install && pnpm check` in its folder, and with
  `claude plugin validate .` where Claude Code is installed.
- The tests run real Claude Code with a stand-in for its model, and are skipped where it is missing. It passes the
  contract but for two tests of what a post does after Escape, and has its own for those (decision 77).
