-- The running summary of a channel, for its foremen. The posts that it stands for all stay.
CREATE TABLE summaries (
    conversation_id INTEGER PRIMARY KEY REFERENCES conversations (id),
    -- The newest post that is in it. So is every one before that.
    through INTEGER NOT NULL REFERENCES posts (id),
    text TEXT NOT NULL CHECK (text <> ''),
    written_at INTEGER NOT NULL
) STRICT;
