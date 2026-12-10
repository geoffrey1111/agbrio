CREATE TABLE IF NOT EXISTS watch_failure_breakers (
    thread_id TEXT PRIMARY KEY,
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    last_failed_turn_id TEXT,
    tripped_at INTEGER,
    updated_at INTEGER NOT NULL
);
