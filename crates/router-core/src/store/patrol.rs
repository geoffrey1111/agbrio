//! Owner-only patrol persistence: a durable intent precedes native submission.
use super::*;
pub(super) fn migrate(c: &Connection) -> Result<(), String> {
    super::claude_manager_wake::migrate(c)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS patrol_state(singleton INTEGER PRIMARY KEY CHECK(singleton=1),revision INTEGER NOT NULL,json TEXT NOT NULL);CREATE TABLE IF NOT EXISTS patrol_audit(id INTEGER PRIMARY KEY AUTOINCREMENT,at INTEGER NOT NULL UNIQUE,json TEXT NOT NULL);CREATE TABLE IF NOT EXISTS patrol_alerts(id TEXT PRIMARY KEY,at INTEGER NOT NULL,json TEXT NOT NULL);CREATE TABLE IF NOT EXISTS stalled_runs_kv(key TEXT PRIMARY KEY,json TEXT NOT NULL);").map_err(db_error)
}
impl RouterStore {
    pub fn stalled_runs_read(&self, key: &str) -> Result<Option<Value>, String> {
        self.with_connection(|c| {
            let row: Option<String> = c
                .query_row("SELECT json FROM stalled_runs_kv WHERE key=?1", [key], |r| r.get(0))
                .optional()
                .map_err(db_error)?;
            row.map(|s| serde_json::from_str(&s).map_err(|_| "STALLED_RUNS_STATE_INVALID".into()))
                .transpose()
        })
    }
    pub fn stalled_runs_save(&self, key: &str, value: &Value) -> Result<(), String> {
        self.with_connection(|c| {
            let json = serde_json::to_string(value).map_err(|_| "STALLED_RUNS_STATE_INVALID")?;
            c.execute(
                "INSERT INTO stalled_runs_kv(key,json) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET json=excluded.json",
                params![key, json],
            )
            .map_err(db_error)?;
            Ok(())
        })
    }
    pub fn patrol_read(&self) -> Result<Option<(i64, Value)>, String> {
        self.with_connection(|c| {
            let row: Option<(i64, String)> = c
                .query_row(
                    "SELECT revision,json FROM patrol_state WHERE singleton=1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(db_error)?;
            row.map(|(r, s)| {
                serde_json::from_str(&s)
                    .map(|v| (r, v))
                    .map_err(|_| "PATROL_STATE_INVALID".into())
            })
            .transpose()
        })
    }
    pub fn patrol_save(
        &self,
        expected: i64,
        value: &Value,
        audit: Option<&Value>,
    ) -> Result<i64, String> {
        self.with_connection(|c|{let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(db_error)?;let rev=tx.query_row("SELECT revision FROM patrol_state WHERE singleton=1",[],|r|r.get::<_,i64>(0)).optional().map_err(db_error)?.unwrap_or(0);if rev!=expected{return Err("PATROL_STATE_CHANGED".into())}let json=serde_json::to_string(value).map_err(|_|"PATROL_STATE_INVALID")?;tx.execute("INSERT INTO patrol_state(singleton,revision,json) VALUES(1,?1,?2) ON CONFLICT(singleton) DO UPDATE SET revision=excluded.revision,json=excluded.json",params![rev+1,json]).map_err(db_error)?;if let Some(v)=audit{tx.execute("INSERT INTO patrol_audit(at,json) VALUES(?1,?2) ON CONFLICT(at) DO UPDATE SET json=excluded.json",params![v["at"].as_i64().unwrap_or_else(now),v.to_string()]).map_err(db_error)?;}tx.commit().map_err(db_error)?;Ok(rev+1)})
    }
    pub fn patrol_alert_once(&self, id: &str, at: i64, value: &Value) -> Result<bool, String> {
        self.with_connection(|c| {
            Ok(c.execute(
                "INSERT OR IGNORE INTO patrol_alerts(id,at,json) VALUES(?1,?2,?3)",
                params![id, at, value.to_string()],
            )
            .map_err(db_error)?
                == 1)
        })
    }
    pub fn patrol_alert_delivery_state(&self, id: &str) -> Result<Option<String>, String> {
        self.with_connection(|c| {
            Ok(c.query_row(
                "SELECT json_extract(json,'$.desktopDelivery') FROM patrol_alerts WHERE id=?1",
                [id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()
            .map_err(db_error)?
            .flatten())
        })
    }
    pub fn patrol_alert_delivery(&self, id: &str, result: &str) -> Result<(), String> {
        self.with_connection(|c| {
            c.execute(
                "UPDATE patrol_alerts SET json=json_set(json,'$.desktopDelivery',?2) WHERE id=?1",
                params![id, result],
            )
            .map_err(db_error)?;
            Ok(())
        })
    }
    pub fn patrol_history(&self, alerts: bool) -> Result<Vec<Value>, String> {
        self.with_connection(|c| {
            let sql = if alerts {
                "SELECT json FROM patrol_alerts ORDER BY at DESC LIMIT 8"
            } else {
                "SELECT json FROM patrol_audit ORDER BY id DESC LIMIT 8"
            };
            let mut q = c.prepare(sql).map_err(db_error)?;
            let rows = q
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?;
            rows.into_iter()
                .map(|s| serde_json::from_str(&s).map_err(|_| "PATROL_STATE_INVALID".into()))
                .collect()
        })
    }
    pub fn patrol_unsettled_items(&self,threads:&[String],excluded:&str)->Result<Vec<Value>,String>{self.with_connection(|c|{
        let mut result=Vec::new();
        for id in threads {
            let mut q=c.prepare("SELECT id,status FROM watch_replies WHERE thread_id=?1 AND id!=?2 AND status IN ('UNKNOWN','SENDING','QUEUED') UNION SELECT id,status FROM assistant_actions WHERE json_extract(input_json,'$.threadId')=?1 AND id!=?2 AND status='UNKNOWN' LIMIT 128").map_err(db_error)?;
            let rows=q.query_map(params![id,excluded],|r|Ok(serde_json::json!({"id":r.get::<_,String>(0)?,"status":r.get::<_,String>(1)?,"threadId":id}))).map_err(db_error)?.collect::<Result<Vec<_>,_>>().map_err(db_error)?;result.extend(rows);
        }Ok(result)
    })}
    pub fn patrol_has_unsettled(&self, threads: &[String]) -> Result<bool, String> {
        self.patrol_has_unsettled_except(threads, "")
    }
    pub fn patrol_has_unsettled_except(
        &self,
        threads: &[String],
        excluded: &str,
    ) -> Result<bool, String> {
        self.with_connection(|c|{for id in threads{let pending:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM watch_replies WHERE thread_id=?1 AND id!=?2 AND status IN ('UNKNOWN','SENDING','QUEUED')) OR EXISTS(SELECT 1 FROM assistant_actions WHERE json_extract(input_json,'$.threadId')=?1 AND status='UNKNOWN')",params![id,excluded],|r|r.get(0)).map_err(db_error)?;if pending{return Ok(true)}}Ok(false)})
    }
}
