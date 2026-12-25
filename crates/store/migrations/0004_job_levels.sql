-- How strong a model a job is given. Written when it is opened, and never changed.
ALTER TABLE jobs ADD COLUMN level TEXT NOT NULL DEFAULT 'default' CHECK (level IN ('high', 'default', 'low'));
