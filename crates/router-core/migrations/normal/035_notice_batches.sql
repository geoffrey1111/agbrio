CREATE TABLE IF NOT EXISTS management_notice_pending (
 notice_id TEXT PRIMARY KEY REFERENCES claude_codex_notices(id), saw_busy INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS management_notice_batches (
 root_id TEXT NOT NULL REFERENCES claude_codex_notices(id),
 notice_id TEXT PRIMARY KEY REFERENCES claude_codex_notices(id)
);
CREATE INDEX IF NOT EXISTS management_notice_batch_root ON management_notice_batches(root_id);
CREATE TABLE IF NOT EXISTS management_notice_final_flags (
 thread_id TEXT NOT NULL, generation INTEGER NOT NULL, turn_id TEXT NOT NULL,
 urgent INTEGER NOT NULL, PRIMARY KEY(thread_id,generation,turn_id)
);
CREATE TABLE IF NOT EXISTS watch_retirement_clock (
 thread_id TEXT PRIMARY KEY, last_activity INTEGER NOT NULL,
 missing_since INTEGER, paused_at INTEGER, reason TEXT
);
CREATE TABLE IF NOT EXISTS owner_creation_sources (
 request_id TEXT PRIMARY KEY, provider TEXT NOT NULL, cwd TEXT NOT NULL
);
