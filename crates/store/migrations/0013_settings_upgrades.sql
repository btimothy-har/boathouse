-- What still has to be done once to the person's settings, because a new version reads them differently. The settings are
-- in a file of the person's, so the server does it. A store that was made after that has no row.
CREATE TABLE settings_upgrades (
    what TEXT NOT NULL PRIMARY KEY CHECK (what IN ('job_levels')),
    -- When the older version last wrote something in this store.
    last_used INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- A job of level high or low no longer takes what is set for the default one, so that is copied to them.
INSERT INTO settings_upgrades (what, last_used)
SELECT 'job_levels', coalesce(max(at), 0) FROM (SELECT at FROM changes UNION ALL SELECT created_at FROM tokens);
