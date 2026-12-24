# Agents

One folder per engine. An engine's folder is the only place that may name it, its flags, its files or its session ids,
and `make layout` fails when anything else does.

Nothing is built here yet. The contract between the server and an engine is in [docs/plan.md](../docs/plan.md). In short:

- An engine is started headless. Nobody has to attach to its terminal, and nothing waits for an answer there.
- Tool definitions and their handlers live once, in the server. An adapter only exposes them the way its engine likes.
- The server learns whether an agent is working or idle from the host, never from a call the adapter makes.
- The adapter keeps what only it can do: the agent's identity, picking up messages, handing in the final answer,
  exposing tools, and guarding what the agent may touch.
- A fake engine stands in for a real one in tests, so the seam is tested without any engine installed.

`omp/` comes first. A second engine follows to prove that the seam holds.
