-- Allow native concurrent Antigravity STEER replies to run alongside the active
-- SENDING turn and recover cleanly on restart without breaking the single-writer
-- unique index for Codex, Claude Code, or non-STEER Antigravity writes.
DROP INDEX IF EXISTS watch_replies_one_writer;
CREATE UNIQUE INDEX watch_replies_one_writer ON watch_replies(thread_id)
WHERE status IN ('SENDING','UNKNOWN')
  AND NOT (mode = 'STEER' AND thread_id LIKE 'antigravity:%');
