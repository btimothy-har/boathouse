-- Files that people send with a post. The bytes are beside the store and not in it.
CREATE TABLE attachments (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    size INTEGER NOT NULL CHECK (size > 0),
    sent_at INTEGER NOT NULL,
    -- It is sent before its post, and waits for it here.
    post_id INTEGER REFERENCES posts (id),
    -- Which of the files of its post it is.
    position INTEGER,
    used_at INTEGER NOT NULL,
    -- When the bytes were cleared away. The row stays with the post.
    removed_at INTEGER,
    UNIQUE (post_id, position),
    CHECK ((post_id IS NULL) = (position IS NULL)),
    CHECK (removed_at IS NULL OR post_id IS NOT NULL)
) STRICT, WITHOUT ROWID;

-- A post of the person may be nothing but files. This is SQLite's own way to loosen a check without writing every row
-- anew (https://www.sqlite.org/lang_altertable.html): nothing on the disk depends on it.
PRAGMA writable_schema = ON;
UPDATE sqlite_schema
SET sql = replace(sql, 'CHECK (change IS NOT NULL OR text <> '''')',
                       'CHECK (change IS NOT NULL OR text <> '''' OR author_kind = ''human'')')
WHERE type = 'table' AND name = 'posts';
PRAGMA writable_schema = RESET;
