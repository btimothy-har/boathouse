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

- `omp/recipe` is the Rust half, linked into the binary: how to start and resume omp, its settings (`session.yml` for
  every agent, `dockmaster.yml` on top for a Dockmaster, `once.yml` for a question), its transcripts, and one question
  outside a session. The crate is called `boathouse-recipe`, so that the binary that links it does not name the engine
  either.
- `omp/adapter/adapter.ts` runs inside omp, which loads TypeScript as it is. It has no build and imports only Node's own
  modules. Check it with `pnpm install && pnpm check` in its folder.
- The tests run real omp with a stand-in for its model, and are skipped where omp is missing.
  `BOATHOUSE_REQUIRE_OMP=1 cargo test -p boathouse-recipe` makes that a failure.

A second engine follows to prove that the seam holds.
