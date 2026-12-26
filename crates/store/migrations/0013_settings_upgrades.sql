-- What has to be done once to the person's settings, because a new version reads them differently. The settings are in a
-- file of the person's, so the server does it and notes it here. A store that was made after that has no row.
CREATE TABLE settings_upgrades (
    what TEXT NOT NULL PRIMARY KEY CHECK (what IN ('job_levels')),
    state TEXT NOT NULL CHECK (state IN ('due', 'done'))
) STRICT, WITHOUT ROWID;

-- A job of level high or low no longer takes what is set for the default one, so that is copied to them.
INSERT INTO settings_upgrades (what, state) VALUES ('job_levels', 'due');
