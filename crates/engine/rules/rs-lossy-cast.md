---
description: "Convert numbers with From or TryFrom where `as` could change the value"
question: "Does this code cast a number with `as` to a type that may not hold it (narrower, or of the other sign), where the lines shown do not keep the value in range?"
condition: '\bas\s+(?:[ui](?:8|16|32|64|128|size)|f32)\b'
scope: "tool:edit(*.rs), tool:write(*.rs)"
interruptMode: never
---

`as` cuts a value that does not fit and says nothing.

## Prefer

```rust
// Bad: 70,000 becomes 4,464
let port = number as u16;

// Good
let port = u16::try_from(number).map_err(|_| Error::NoSuchPort(number))?;
```

Use `u64::from(small)` where the value always fits, so that a later change of type does not go unnoticed.

## Exceptions

A cast that is meant to cut, such as the low byte of a hash, and a value that was checked just before.
