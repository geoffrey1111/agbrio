CREATE TABLE management_reporting (
 zone_id TEXT PRIMARY KEY REFERENCES management_zones(id) ON DELETE CASCADE,
 target_zone_id TEXT REFERENCES management_zones(id) ON DELETE SET NULL,
 mode TEXT NOT NULL CHECK(mode IN ('OFF','IMPORTANT','ALL'))
);
CREATE TABLE management_report_routes (
 subscription_id TEXT PRIMARY KEY REFERENCES claude_codex_subscriptions(id),
 source_zone_id TEXT NOT NULL, target_zone_id TEXT NOT NULL
);
CREATE TABLE management_report_marks (
 thread_id TEXT NOT NULL, generation INTEGER NOT NULL, turn_id TEXT NOT NULL,
 important INTEGER NOT NULL, PRIMARY KEY(thread_id,generation,turn_id)
);
