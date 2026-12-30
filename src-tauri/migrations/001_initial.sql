PRAGMA application_id = 1330009170;
CREATE TABLE records (
  id TEXT PRIMARY KEY NOT NULL,
  kind TEXT NOT NULL,
  sort_name TEXT NOT NULL,
  search_text TEXT NOT NULL,
  owner_id TEXT NOT NULL,
  date_key INTEGER,
  event_type TEXT NOT NULL,
  living INTEGER NOT NULL,
  payload TEXT NOT NULL
);
CREATE INDEX records_listing ON records(kind, sort_name, id);
CREATE INDEX records_recent ON records(kind, date_key, sort_name, id);
CREATE INDEX records_owner ON records(owner_id, kind, event_type, date_key);
CREATE INDEX records_status ON records(kind, living, sort_name, id);
CREATE TABLE record_refs (
  record_id TEXT NOT NULL REFERENCES records(id) ON DELETE CASCADE,
  target_id TEXT NOT NULL,
  PRIMARY KEY (record_id, target_id)
) WITHOUT ROWID;
CREATE INDEX refs_target ON record_refs(target_id, record_id);
CREATE TABLE imports (
  id TEXT PRIMARY KEY NOT NULL,
  active INTEGER NOT NULL,
  payload TEXT NOT NULL
);
CREATE TABLE history (
  sequence INTEGER PRIMARY KEY,
  payload TEXT NOT NULL
);
CREATE TABLE metadata (
  name TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
INSERT INTO metadata VALUES ('history_cursor', '0');
PRAGMA user_version = 1;
