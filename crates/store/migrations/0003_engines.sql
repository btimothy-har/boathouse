-- The engine that a session runs on, by the name settings call it. The server names the one of older sessions when it
-- starts, since only it knows which engine there was.
ALTER TABLE sessions ADD COLUMN engine TEXT;
