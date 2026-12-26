---
description: "Hand a failure on instead of panicking over it"
question: "Does this code call unwrap(), expect() or panic! where the failure can really happen at run time (input, files, the network, another process)? Answer no for tests and for helpers, stand-ins and fakes that only tests use, for build scripts and examples, for a poisoned lock, and where the lines shown or the expect message say why it cannot fail."
condition: '\.unwrap\(\)|\.expect\(|\bpanic!\('
scope: "tool:edit(*.rs), tool:write(*.rs)"
interruptMode: never
---

A panic takes the whole thread down and tells the person nothing they can act on. Return the error with `?`, or handle it where something useful can be done.

## Prefer

```rust
// Bad: a missing file ends the program
let text = fs::read_to_string(path).unwrap();

// Good
let text = fs::read_to_string(path).map_err(|error| Error::Unreadable(path.into(), error))?;
```

## Exceptions

A state that cannot happen. Use `expect` then, and let its message say why: `.expect("the pattern is a constant")`.
