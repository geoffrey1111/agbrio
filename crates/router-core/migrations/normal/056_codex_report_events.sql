-- New live terminal events only. No historical scan or message-body storage.
CREATE TABLE codex_report_events (
 thread_id TEXT NOT NULL,generation INTEGER NOT NULL,turn_id TEXT NOT NULL,cwd TEXT NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('completed','failed','interrupted')),
 observed_at INTEGER NOT NULL,status TEXT NOT NULL DEFAULT 'PENDING',attempts INTEGER NOT NULL DEFAULT 0,
 retry_at INTEGER NOT NULL DEFAULT 0,error_code TEXT,
 PRIMARY KEY(thread_id,generation,turn_id)
);
CREATE INDEX codex_report_events_pending ON codex_report_events(thread_id,generation,status,retry_at,observed_at);
