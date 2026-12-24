-- Legacy credentials keep their exact expiry. No inferred origin or consent.
CREATE TABLE claude_authorization (
    connection_id TEXT PRIMARY KEY REFERENCES claude_connections(id),
    issued_at INTEGER,
    issued_via TEXT,
    initial_days INTEGER,
    auto_renew INTEGER NOT NULL DEFAULT 0 CHECK(auto_renew IN (0,1)),
    last_renewed_at INTEGER
);
