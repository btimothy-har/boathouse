# Working in this repository

For people and agents alike. `make check` must pass before you push.

Start with [docs/handover.md](docs/handover.md): where the work stands, what is next, and which folders your lane owns.
[docs/plan.md](docs/plan.md) has the phases, the tests that end them, and the design to build towards.

## Where things go

- **A rule** goes in `crates/domain`, as a pure function. Pass in the time, the random bits and the facts.
- **A query or a table** goes in `crates/store`, and only there. A table change is a new numbered migration.
- **A request or response** goes in `crates/protocol`. Use the domain's types for ids and states.
- **Anything that touches the machine** goes in `crates/host`: git, processes and Herdr. It never sees the database.
- **Anything about one engine** goes in `agents/<engine>/`.
- **A screen** goes in `web`.

`crates/store` and `crates/host` never depend on each other. The server joins them.

## Pull requests

- Work on a branch. Nothing is pushed to main directly, and a PR is squash-merged once its check is green.
- One coherent piece per PR, with the tests that cover it.
- Never weaken a test, skip a check or change the branch rules to get one through.
- Releases and packages wait for the owner's yes.
- This repository is public. Keep names of machines, people and private projects out of it.

## Boundaries that `make layout` checks

- Only `agents/omp/` names omp, its flags, file paths or session ids. If the server needs to know something about an
  engine, the seam is missing a word: add the word, not the engine.
- Only `crates/host` names Herdr, and it speaks to Herdr's core alone. Nothing may need the Herdr app.
- Only `crates/store` uses SQLite.
- `crates/domain` builds with no dependency.
- Airport's names stay out of the code. A comment may say what airport did when that explains a choice.

## How we write code here

- Make a wrong state impossible to write down before you write a check for it.
- Callers name an action. They never send the state they believe something is in.
- One write path for each fact, in one transaction, with its change record.
- Refuse in words that say what to do next, and never repeat back text that someone else wrote.
- A bug fix starts with a test that fails.
- No shims for old versions until something has shipped.
- British spelling in prose. Lines up to 120 characters in prose, 100 in Rust.
- TypeScript uses pnpm.

## Glossary

| Word | Meaning | In airport |
| --- | --- | --- |
| Worksite | A repository, or a folder in one, that tickets belong to | place |
| Floor | One run of a Foreman over a worksite. Only the code says it: people read "Foreman" | tower |
| Foreman | The agent that files, orders and hands out tickets | controller |
| Job | One piece of work with its own copy of the repository | flight |
| Operator | The agent in a Job | pilot |
| Plan | An Operator's plan for its Job | flight plan |
| Checker | The agent that checks a Job's work | validator |
| Scratchpad | The notes of a worksite's Foremen, kept from one to the next | scratchpad |
| Human | You, on the wire | human |

Branches that Hopper makes start with `job/`.
