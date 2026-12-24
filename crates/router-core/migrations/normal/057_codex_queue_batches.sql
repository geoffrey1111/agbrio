CREATE TABLE codex_queue_batches (
 id TEXT PRIMARY KEY,head_reply_id TEXT NOT NULL,thread_id TEXT NOT NULL,generation INTEGER NOT NULL,
 cwd TEXT NOT NULL,wire_text TEXT NOT NULL,wire_hash TEXT NOT NULL,options_json TEXT NOT NULL,
 mode TEXT NOT NULL,expected_turn_id TEXT,status TEXT NOT NULL,attempts INTEGER NOT NULL,
 created_at INTEGER NOT NULL,updated_at INTEGER NOT NULL,error_code TEXT,native_turn_id TEXT
);
CREATE TABLE codex_queue_batch_items (
 batch_id TEXT NOT NULL REFERENCES codex_queue_batches(id),reply_id TEXT NOT NULL REFERENCES watch_replies(id) ON DELETE CASCADE,
 ordinal INTEGER NOT NULL,payload_hash TEXT NOT NULL,PRIMARY KEY(batch_id,reply_id)
);
CREATE INDEX codex_queue_batch_reply ON codex_queue_batch_items(reply_id);
CREATE INDEX codex_queue_batch_head ON codex_queue_batches(head_reply_id,created_at DESC);

-- One physical writer per thread; all logical members share that writer slot.
ALTER TABLE watch_replies ADD COLUMN batch_id TEXT REFERENCES codex_queue_batches(id);
ALTER TABLE watch_replies ADD COLUMN batch_head INTEGER NOT NULL DEFAULT 0 CHECK(batch_head IN(0,1));
DROP INDEX watch_replies_one_writer;
CREATE UNIQUE INDEX watch_replies_one_writer ON watch_replies(thread_id)
 WHERE status IN('SENDING','UNKNOWN') AND NOT(mode='STEER' AND thread_id LIKE 'antigravity:%')
 AND (batch_id IS NULL OR batch_head=1);
CREATE TRIGGER watch_reply_batch_update BEFORE UPDATE OF status,batch_id,batch_head ON watch_replies
WHEN NEW.status IN('SENDING','UNKNOWN') AND NOT(NEW.mode='STEER' AND NEW.thread_id LIKE 'antigravity:%')
BEGIN
 SELECT RAISE(ABORT,'REPLY_OTHER_WRITER_PENDING') WHERE EXISTS(
  SELECT 1 FROM watch_replies w WHERE w.thread_id=NEW.thread_id AND w.id!=NEW.id
  AND w.status IN('SENDING','UNKNOWN') AND NOT(w.mode='STEER' AND w.thread_id LIKE 'antigravity:%')
  AND (NEW.batch_id IS NULL OR w.batch_id IS NULL OR NEW.batch_id!=w.batch_id));
 SELECT RAISE(ABORT,'REPLY_BATCH_MEMBERSHIP_INVALID') WHERE NEW.batch_id IS NOT NULL AND NOT EXISTS(
  SELECT 1 FROM codex_queue_batches b JOIN codex_queue_batch_items i ON i.batch_id=b.id
  WHERE b.id=NEW.batch_id AND i.reply_id=NEW.id AND i.payload_hash=NEW.payload_hash
  AND b.thread_id=NEW.thread_id AND b.generation=NEW.generation AND b.cwd=NEW.cwd
  AND b.status IN('SENDING','UNKNOWN'));
END;
CREATE TRIGGER watch_reply_batch_insert BEFORE INSERT ON watch_replies
WHEN NEW.status IN('SENDING','UNKNOWN') AND NOT(NEW.mode='STEER' AND NEW.thread_id LIKE 'antigravity:%')
BEGIN
 SELECT RAISE(ABORT,'REPLY_OTHER_WRITER_PENDING') WHERE EXISTS(
  SELECT 1 FROM watch_replies w WHERE w.thread_id=NEW.thread_id AND w.id!=NEW.id
  AND w.status IN('SENDING','UNKNOWN') AND NOT(w.mode='STEER' AND w.thread_id LIKE 'antigravity:%')
  AND (NEW.batch_id IS NULL OR w.batch_id IS NULL OR NEW.batch_id!=w.batch_id));
 SELECT RAISE(ABORT,'REPLY_BATCH_MEMBERSHIP_INVALID') WHERE NEW.batch_id IS NOT NULL AND NOT EXISTS(
  SELECT 1 FROM codex_queue_batches b JOIN codex_queue_batch_items i ON i.batch_id=b.id
  WHERE b.id=NEW.batch_id AND i.reply_id=NEW.id AND i.payload_hash=NEW.payload_hash
  AND b.thread_id=NEW.thread_id AND b.generation=NEW.generation AND b.cwd=NEW.cwd
  AND b.status IN('SENDING','UNKNOWN'));
END;
