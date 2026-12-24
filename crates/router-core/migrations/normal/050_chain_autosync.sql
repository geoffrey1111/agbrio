CREATE TABLE chain_autosync_config(singleton INTEGER PRIMARY KEY CHECK(singleton=1),revision INTEGER NOT NULL,json TEXT NOT NULL);
CREATE TABLE chain_autosync_events(sequence INTEGER PRIMARY KEY AUTOINCREMENT,thread_id TEXT NOT NULL,generation INTEGER NOT NULL,turn_id TEXT NOT NULL,phase TEXT NOT NULL,json TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'PENDING',result TEXT,UNIQUE(thread_id,generation,turn_id,phase));
CREATE INDEX chain_autosync_pending ON chain_autosync_events(status,sequence);
