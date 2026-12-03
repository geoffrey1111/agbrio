ALTER TABLE management_members ADD COLUMN auto_continue INTEGER NOT NULL DEFAULT 0 CHECK(auto_continue IN(0,1));
ALTER TABLE management_members ADD COLUMN auto_continue_epoch INTEGER NOT NULL DEFAULT 0;
CREATE INDEX management_auto_enabled ON management_members(thread_id) WHERE auto_continue=1;
CREATE TABLE management_auto_actions (
 id TEXT PRIMARY KEY, zone_id TEXT NOT NULL, thread_id TEXT NOT NULL,
 generation INTEGER NOT NULL, cwd TEXT NOT NULL, turn_key TEXT NOT NULL,
 snapshot_turn TEXT NOT NULL, manager_epoch INTEGER NOT NULL, policy_epoch INTEGER NOT NULL,
 payload_hash TEXT NOT NULL, created_at INTEGER NOT NULL, attempted_at INTEGER,
 cancel_reason TEXT, call_error TEXT, sealed_at INTEGER,
 UNIQUE(thread_id,generation,turn_key)
);
CREATE INDEX management_auto_history ON management_auto_actions(zone_id,created_at DESC);
CREATE INDEX management_auto_pending ON management_auto_actions(thread_id) WHERE sealed_at IS NULL;
CREATE TABLE management_auto_terminals (
 thread_id TEXT NOT NULL,generation INTEGER NOT NULL,turn_key TEXT NOT NULL,
 normal INTEGER NOT NULL,PRIMARY KEY(thread_id,generation,turn_key)
);
