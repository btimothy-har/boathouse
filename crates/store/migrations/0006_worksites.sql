-- What was called a place is a worksite. Nothing but the names changes.
ALTER TABLE places RENAME TO worksites;
ALTER TABLE floors RENAME COLUMN place TO worksite;
ALTER TABLE tickets RENAME COLUMN place TO worksite;
ALTER TABLE labels RENAME COLUMN place TO worksite;
ALTER TABLE conversations RENAME COLUMN place TO worksite;
ALTER TABLE scratchpad_entries RENAME COLUMN place TO worksite;
ALTER TABLE changes RENAME COLUMN place TO worksite;
DROP INDEX floors_by_place;
CREATE INDEX floors_by_worksite ON floors (worksite);
DROP INDEX scratchpad_entries_by_place;
CREATE INDEX scratchpad_entries_by_worksite ON scratchpad_entries (worksite, id);
