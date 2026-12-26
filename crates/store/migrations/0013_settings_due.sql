-- What is still to be done once to the person's settings, because a new version reads them differently. The settings are
-- in a file of the person's, so the server does it and then takes the row away. A new store has nothing to do.
CREATE TABLE settings_due (
    what TEXT NOT NULL PRIMARY KEY CHECK (what IN ('job_levels'))
) STRICT, WITHOUT ROWID;

-- A job of level high or low no longer takes what is set for the default one, so that is copied to them.
INSERT INTO settings_due (what) VALUES ('job_levels');
