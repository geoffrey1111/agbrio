CREATE TABLE IF NOT EXISTS claude_manual_offer_heads (
 request_id TEXT PRIMARY KEY, offer_id TEXT NOT NULL, previous_not_sent TEXT,
 attempt INTEGER NOT NULL, disposition TEXT NOT NULL, retry_at INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS claude_manual_pre_rejections (
 offer_id TEXT PRIMARY KEY, request_id TEXT NOT NULL, reason TEXT NOT NULL, at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS claude_manual_health (
 session_id TEXT PRIMARY KEY, instance_id TEXT NOT NULL, error_code TEXT,
 writer_busy INTEGER NOT NULL, checked_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS claude_manual_compacted (
 request_id TEXT PRIMARY KEY, at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS claude_manager_queue_intents (
 request_id TEXT PRIMARY KEY
);
