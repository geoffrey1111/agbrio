CREATE TABLE watch_queue_resumptions (
 thread_id TEXT NOT NULL, generation INTEGER NOT NULL, turn_id TEXT NOT NULL,
 head_reply_id TEXT NOT NULL, created_at INTEGER NOT NULL,
 PRIMARY KEY(thread_id,generation,turn_id)
);
