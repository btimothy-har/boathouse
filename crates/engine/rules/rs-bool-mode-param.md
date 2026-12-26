---
description: "Give two behaviours two names, or an enum"
question: "Does this code define a function with a bool parameter that switches it between two different behaviours, rather than one that is a fact the function reasons about?"
condition: '\bfn\s+\w+[^{;]*?\b\w+\s*:\s*bool\b'
scope: "tool:edit(*.rs), tool:write(*.rs)"
interruptMode: never
---

`close(job, true)` says nothing where it is called. Two functions do, and so does an enum.

## Prefer

```rust
// Bad
fn close(job: &Job, force: bool) -> Result<(), Refusal>

// Good
enum Unsaved { Refuse, Discard }
fn close(job: &Job, unsaved: Unsaved) -> Result<(), Refusal>
```

## Exceptions

A bool that is a fact about the input, such as `is_archived`, and one that a trait or a format asks for.
