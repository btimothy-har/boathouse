-- Branches and worktrees that Boathouse or an agent made in a person's repository, for as long as they are there. What
-- is not in here is never cleared away.
CREATE TABLE leftovers (
    -- The main checkout of the repository.
    repository TEXT NOT NULL,
    -- 'kept' is the ref that keeps the last commit of a deleted branch.
    kind TEXT NOT NULL CHECK (kind IN ('branch', 'worktree', 'kept')),
    name TEXT NOT NULL,
    -- Who made or used it last. What Boathouse did itself has no session.
    boat_id TEXT REFERENCES boats (id),
    session_id TEXT REFERENCES sessions (id),
    made_at INTEGER NOT NULL,
    touched_at INTEGER NOT NULL,
    PRIMARY KEY (repository, kind, name)
) STRICT;
