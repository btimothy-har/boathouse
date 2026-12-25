-- Everything Boathouse starts with. Times are milliseconds since the epoch.

CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

-- A repository, or a folder in one. `store` says who holds its tickets and is always this file for now.
CREATE TABLE places (
    key TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    store TEXT NOT NULL DEFAULT 'local' CHECK (store = 'local'),
    last_ticket INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL
) STRICT;

CREATE TABLE docks (
    id TEXT PRIMARY KEY,
    place TEXT NOT NULL REFERENCES places (key),
    created_at INTEGER NOT NULL,
    ended_at INTEGER
) STRICT;
CREATE INDEX docks_by_place ON docks (place);

CREATE TABLE boats (
    id TEXT PRIMARY KEY,
    dock_id TEXT NOT NULL REFERENCES docks (id),
    name TEXT NOT NULL,
    -- Its own checkout, once there is one.
    copy_path TEXT,
    copy_branch TEXT,
    copy_base TEXT,
    copy_subfolder TEXT,
    created_at INTEGER NOT NULL,
    closed_at INTEGER,
    CHECK ((copy_path IS NULL) = (copy_branch IS NULL)),
    CHECK ((copy_path IS NULL) = (copy_base IS NULL)),
    CHECK (copy_subfolder IS NULL OR copy_path IS NOT NULL)
) STRICT;
CREATE INDEX boats_by_dock ON boats (dock_id);

-- An agent keeps its row across restarts. A dock has one dockmaster and a boat one skipper.
CREATE TABLE agents (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('dockmaster', 'skipper')),
    dock_id TEXT NOT NULL REFERENCES docks (id),
    boat_id TEXT UNIQUE REFERENCES boats (id),
    created_at INTEGER NOT NULL,
    -- Why it does not run, in words for the person. Without it and without a session it is being started.
    ended_why TEXT,
    ended_at INTEGER,
    -- What became of its working copy.
    closed_note TEXT,
    -- What its dockmaster was told last that keeps it from going on, until it goes on.
    told_of TEXT,
    CHECK ((ended_why IS NULL) = (ended_at IS NULL)),
    CHECK ((kind = 'skipper') = (boat_id IS NOT NULL)),
    CHECK (told_of IS NULL OR kind = 'skipper')
) STRICT;
CREATE UNIQUE INDEX one_dockmaster_per_dock ON agents (dock_id) WHERE kind = 'dockmaster';

CREATE TABLE tickets (
    id INTEGER PRIMARY KEY,
    place TEXT NOT NULL REFERENCES places (key),
    number INTEGER NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('new', 'ready', 'claimed', 'blocked', 'done', 'closed')),
    rank INTEGER,
    -- The rank it had when it last left the queue.
    last_rank INTEGER,
    holder_kind TEXT CHECK (holder_kind IN ('human', 'agent')),
    holder_agent TEXT REFERENCES agents (id),
    held_since INTEGER,
    assigned_boat TEXT REFERENCES boats (id),
    assignment_serial INTEGER,
    assignments_made INTEGER NOT NULL DEFAULT 0,
    closed_as TEXT CHECK (closed_as IN ('merged', 'completed', 'dropped')),
    parent INTEGER REFERENCES tickets (id),
    author_kind TEXT NOT NULL CHECK (author_kind IN ('human', 'agent')),
    author_agent TEXT REFERENCES agents (id),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (place, number),
    CHECK ((state = 'ready') = (rank IS NOT NULL)),
    CHECK ((state IN ('claimed', 'blocked')) = (holder_kind IS NOT NULL)),
    CHECK ((holder_kind IS NULL) = (held_since IS NULL)),
    CHECK ((holder_kind IS 'agent') = (holder_agent IS NOT NULL)),
    CHECK ((author_kind = 'agent') = (author_agent IS NOT NULL)),
    CHECK ((assigned_boat IS NULL) = (assignment_serial IS NULL)),
    CHECK ((state = 'closed') = (closed_as IS NOT NULL)),
    CHECK (parent IS NOT id)
) STRICT;
-- Two tickets in one queue can never have the same rank.
CREATE UNIQUE INDEX tickets_in_queue ON tickets (place, rank) WHERE rank IS NOT NULL;
CREATE INDEX tickets_by_parent ON tickets (parent) WHERE parent IS NOT NULL;
CREATE INDEX tickets_by_holder ON tickets (holder_agent) WHERE holder_agent IS NOT NULL;

CREATE TABLE ticket_waits (
    ticket_id INTEGER NOT NULL REFERENCES tickets (id),
    waits_for INTEGER NOT NULL REFERENCES tickets (id),
    PRIMARY KEY (ticket_id, waits_for),
    CHECK (ticket_id <> waits_for)
) STRICT, WITHOUT ROWID;

CREATE TABLE labels (
    place TEXT NOT NULL REFERENCES places (key),
    name TEXT NOT NULL,
    colour TEXT NOT NULL,
    PRIMARY KEY (place, name)
) STRICT, WITHOUT ROWID;

CREATE TABLE ticket_labels (
    ticket_id INTEGER NOT NULL REFERENCES tickets (id),
    name TEXT NOT NULL,
    PRIMARY KEY (ticket_id, name)
) STRICT, WITHOUT ROWID;
CREATE INDEX ticket_labels_by_name ON ticket_labels (name);

-- A boat whose assignment was taken back may not claim the ticket until it is assigned again.
CREATE TABLE ticket_withdrawals (
    ticket_id INTEGER NOT NULL REFERENCES tickets (id),
    boat_id TEXT NOT NULL REFERENCES boats (id),
    at INTEGER NOT NULL,
    PRIMARY KEY (ticket_id, boat_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE ticket_links (
    id INTEGER PRIMARY KEY,
    ticket_id INTEGER NOT NULL REFERENCES tickets (id),
    kind TEXT NOT NULL CHECK (kind IN ('branch', 'pull')),
    value TEXT NOT NULL,
    author_kind TEXT NOT NULL CHECK (author_kind IN ('human', 'agent')),
    author_agent TEXT REFERENCES agents (id),
    at INTEGER NOT NULL,
    UNIQUE (ticket_id, kind, value)
) STRICT;

-- Everything anybody says goes into one conversation: a channel, a ticket's own, or the direct line to one agent.
CREATE TABLE conversations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    place TEXT NOT NULL REFERENCES places (key),
    channel TEXT,
    ticket_id INTEGER UNIQUE REFERENCES tickets (id),
    agent_id TEXT UNIQUE REFERENCES agents (id),
    created_at INTEGER NOT NULL,
    archived_at INTEGER,
    -- The newest post the person has read.
    read_through INTEGER NOT NULL DEFAULT 0,
    UNIQUE (place, channel),
    CHECK ((channel IS NOT NULL) + (ticket_id IS NOT NULL) + (agent_id IS NOT NULL) = 1)
) STRICT;

-- `change` names what the entry did to its ticket. It is empty when somebody was only talking.
CREATE TABLE posts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    conversation_id INTEGER NOT NULL REFERENCES conversations (id),
    author_kind TEXT NOT NULL CHECK (author_kind IN ('human', 'program', 'agent')),
    author_agent TEXT REFERENCES agents (id),
    at INTEGER NOT NULL,
    text TEXT NOT NULL,
    change TEXT,
    -- Chosen by the client, so that sending the same thing twice writes it once.
    key TEXT UNIQUE,
    -- An agent asks the person something with it, and what the person said next.
    asks INTEGER NOT NULL DEFAULT 0 CHECK (asks IN (0, 1)),
    answered_by INTEGER REFERENCES posts (id),
    CHECK ((author_kind = 'agent') = (author_agent IS NOT NULL)),
    CHECK (change IS NOT NULL OR text <> ''),
    CHECK (asks = 0 OR author_kind = 'agent'),
    CHECK (answered_by IS NULL OR asks = 1)
) STRICT;
CREATE INDEX posts_by_conversation ON posts (conversation_id, id);
CREATE INDEX answers ON posts (answered_by) WHERE answered_by IS NOT NULL;
CREATE INDEX open_asks ON posts (conversation_id) WHERE asks = 1 AND answered_by IS NULL;

-- One run of an agent's program. `reference` is the engine's own name for the conversation, and only the engine reads it.
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    reference TEXT,
    started_at INTEGER NOT NULL,
    -- When its adapter called for the first time.
    opened_at INTEGER,
    ended_at INTEGER
) STRICT;
CREATE INDEX sessions_by_agent ON sessions (agent_id, started_at);
CREATE UNIQUE INDEX one_session_at_a_time ON sessions (agent_id) WHERE ended_at IS NULL;

-- A post that is for an agent. It is handed out until a session says that it was taken.
CREATE TABLE deliveries (
    post_id INTEGER NOT NULL REFERENCES posts (id),
    agent_id TEXT NOT NULL REFERENCES agents (id),
    -- Minted when it is first handed out, and so newer than the words of the post.
    mark TEXT UNIQUE,
    -- What it is about, when the agent is only told how many of these wait. Without it, the agent gets the whole post.
    news TEXT,
    taken_at INTEGER,
    taken_by TEXT REFERENCES sessions (id),
    -- The newest post there was when it was taken. What the agent wrote later may answer it.
    taken_after INTEGER,
    -- The tool call that read it, when it was not handed out.
    taken_call TEXT,
    answer INTEGER REFERENCES posts (id),
    PRIMARY KEY (post_id, agent_id),
    CHECK ((taken_at IS NULL) = (taken_by IS NULL)),
    CHECK ((taken_at IS NULL) = (taken_after IS NULL)),
    CHECK (answer IS NULL OR taken_at IS NOT NULL),
    CHECK (news IS NULL OR mark IS NULL)
) STRICT, WITHOUT ROWID;
CREATE INDEX deliveries_waiting ON deliveries (agent_id, post_id) WHERE taken_at IS NULL;

-- A line that told a session how many posts wait for its agent.
CREATE TABLE counts (
    id INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions (id),
    mark TEXT NOT NULL UNIQUE,
    at INTEGER NOT NULL,
    -- The newest post that it counted.
    through INTEGER NOT NULL REFERENCES posts (id),
    -- When the line entered a turn. The posts are taken when they are read.
    taken_at INTEGER
) STRICT;
CREATE INDEX counts_by_session ON counts (session_id, id);

-- `body` is the whole plan as the rules know it, and `stage` its stage again, to search by.
CREATE TABLE plans (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    boat_id TEXT NOT NULL REFERENCES boats (id),
    stage TEXT NOT NULL CHECK (stage IN ('working', 'checking', 'held', 'finished', 'stopped')),
    body TEXT NOT NULL,
    -- What the whole change is measured from, as a git commit or tree. Kept, as a branch may be merged before the end.
    start_tree TEXT NOT NULL,
    -- The files of the working copy when the open step began, as a git tree.
    step_tree TEXT NOT NULL,
    -- The files when the open step was last sent to be checked.
    end_tree TEXT,
    -- The files that the last check with a result was about.
    seen_tree TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (body ->> 'stage' = stage)
) STRICT;
CREATE INDEX plans_by_boat ON plans (boat_id, id);
CREATE UNIQUE INDEX one_plan_at_a_time ON plans (boat_id) WHERE stage IN ('working', 'checking', 'held');

CREATE TABLE scratchpad_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    place TEXT NOT NULL REFERENCES places (key),
    dock_id TEXT NOT NULL REFERENCES docks (id),
    text TEXT NOT NULL,
    evidence TEXT,
    standing_rule INTEGER NOT NULL CHECK (standing_rule IN (0, 1)),
    at INTEGER NOT NULL,
    struck_at INTEGER,
    struck_reason TEXT,
    key TEXT UNIQUE,
    CHECK ((struck_at IS NULL) = (struck_reason IS NULL))
) STRICT;
CREATE INDEX scratchpad_entries_by_place ON scratchpad_entries (place, id);

-- What changed, for the live feed. It names things and holds nobody's words.
CREATE TABLE changes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL,
    place TEXT NOT NULL,
    body TEXT NOT NULL
) STRICT;

-- Only a hash of each secret is kept.
CREATE TABLE tokens (
    id TEXT PRIMARY KEY,
    hash TEXT NOT NULL UNIQUE,
    -- `key`: the person's own, from a file. `link`: signs one browser in, once. `browser`: a signed-in browser.
    -- `session`: one run of an agent.
    kind TEXT NOT NULL CHECK (kind IN ('key', 'link', 'browser', 'session')),
    session_id TEXT REFERENCES sessions (id),
    created_at INTEGER NOT NULL,
    expires_at INTEGER,
    ended_at INTEGER,
    CHECK ((kind = 'session') = (session_id IS NOT NULL))
) STRICT;
