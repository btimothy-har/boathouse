---
description: "Handle an error, hand it on, or say why it does not matter"
question: "Does this code, outside of tests, throw away the error of something that was meant to happen or to be read (with let _ =, .ok(), unwrap_or_default(), or an if let Ok without an else), so that a failure looks like success or like empty data? Answer no for cleaning up, for a Drop, for sending to somebody who may be gone, for a value that is merely optional, for a clock that cannot be before 1970, and where a comment or a name says why it is fine."
condition: '\blet\s+_\s*=|\.ok\(\)\s*;|\.unwrap_or_default\(\)|\bif\s+let\s+Ok\('
scope: "tool:edit(*.rs), tool:write(*.rs)"
interruptMode: never
---

An error that is dropped comes back later as data that is missing for no reason. Return it, log it, or match the one failure that is expected.

## Prefer

```rust
// Bad: a file that cannot be read looks like one that says nothing
let settings = fs::read_to_string(path).unwrap_or_default();

// Good: only a file that is not there counts as empty
let settings = match fs::read_to_string(path) {
    Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
    read => read?,
};
```

## Exceptions

Cleaning up after a failure that is already being reported, and telling somebody who may be gone. Say so in a short comment.
