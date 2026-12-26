---
description: "Wait for the thing itself, not for a while"
question: "Does this test sleep for a fixed time to let something happen, and then assert that it has, instead of waiting for it in a loop with a limit? Answer no for the pause inside such a loop, and for a wait that shows that something does not happen."
condition: '\bsleep\('
scope: "tool:edit(*tests.rs), tool:write(*tests.rs), tool:edit(**/tests/**/*.rs), tool:write(**/tests/**/*.rs)"
interruptMode: never
---

A fixed sleep is too short on a busy machine and too long on every other one.

## Prefer

```rust
// Bad
thread::sleep(Duration::from_secs(1));
assert!(done.exists());

// Good: a short pause in a loop with a limit
wait_until(Duration::from_secs(10), || done.exists());
```

## Exceptions

Showing that something does not happen, which takes a while by its nature.
