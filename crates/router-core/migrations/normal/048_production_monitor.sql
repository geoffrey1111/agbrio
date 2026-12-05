ALTER TABLE management_members ADD COLUMN auto_continue_review INTEGER NOT NULL DEFAULT 0 CHECK(auto_continue_review IN(0,1));
ALTER TABLE management_auto_actions ADD COLUMN instruction TEXT;
CREATE TABLE production_monitor_state(singleton INTEGER PRIMARY KEY CHECK(singleton=1),revision INTEGER NOT NULL,json TEXT NOT NULL);
CREATE TABLE production_monitor_events(id TEXT PRIMARY KEY,at INTEGER NOT NULL,json TEXT NOT NULL);
CREATE INDEX production_monitor_recent ON production_monitor_events(at DESC);
