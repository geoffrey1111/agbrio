use super::*;
#[test]
fn native_events_do_not_prune_and_timer_preserves_replay_fences() {
    let temp=tempfile::tempdir().unwrap();let path=temp.path().join("router.db");
    let store=RouterStore::open_at(&path).unwrap();let pairing=store.create_claude_connection().unwrap();
    let start=event(temp.path(),"SESSION_START",1);store.ingest_claude_event(&pairing.token,&start).unwrap();
    let latest=event(temp.path(),"HEARTBEAT",300);store.ingest_claude_event(&pairing.token,&latest).unwrap();
    let count=|s:&RouterStore|s.with_connection(|c|c.query_row("SELECT count(*) FROM claude_event_journal",[],|r|r.get::<_,i64>(0)).map_err(db_error)).unwrap();
    assert_eq!(count(&store),2,"event acceptance must not run maintenance");
    {let _busy=store.connection.lock().unwrap();assert_eq!(store.maintain_claude_event_journal().unwrap(),0);}
    assert_eq!(count(&store),2);
    assert_eq!(store.maintain_claude_event_journal_at(1000).unwrap(),0,"first start only schedules daily cleanup");
    assert_eq!(count(&store),2);
    assert_eq!(store.maintain_claude_event_journal_at(86_401_000).unwrap(),1);
    assert_eq!(count(&store),1);
    store.with_connection(|c|c.execute("INSERT INTO claude_event_journal SELECT 'daily-deferred',connection_id,session_id,instance_id,2,digest,created_at FROM claude_event_journal WHERE event_id=?1",[&latest.event_id]).map(|_|()).map_err(db_error)).unwrap();
    assert_eq!(store.maintain_claude_event_journal_at(86_401_001).unwrap(),0);
    assert_eq!(count(&store),2,"eligible rows wait for the next daily run");
    assert!(!store.ingest_claude_event(&pairing.token,&latest).unwrap());
    assert_eq!(store.ingest_claude_event(&pairing.token,&start).unwrap_err(),"CLAUDE_EVENT_OUT_OF_ORDER");
    drop(store);let store=RouterStore::open_at(&path).unwrap();
    assert_eq!(store.maintain_claude_event_journal_at(86_401_002).unwrap(),0,"restart must not bypass the daily claim");
    assert_eq!(count(&store),2);
    assert_eq!(store.maintain_claude_event_journal_at(172_801_000).unwrap(),1);
    assert_eq!(store.ingest_claude_event(&pairing.token,&start).unwrap_err(),"CLAUDE_EVENT_OUT_OF_ORDER");
}
#[test]
fn existing_journal_reopens_with_indexed_instance_pruning() {
    let temp=tempfile::tempdir().unwrap();let path=temp.path().join("router.db");
    let store=RouterStore::open_at(&path).unwrap();
    store.with_connection(|c|{c.execute_batch("DROP INDEX claude_event_journal_session_instance_sequence").map_err(db_error)}).unwrap();
    drop(store);
    let store=RouterStore::open_at(&path).unwrap();
    store.with_connection(|c|{
        let plan:String=c.query_row("EXPLAIN QUERY PLAN DELETE FROM claude_event_journal WHERE session_id=?1 AND sequence<?2 AND instance_id=?3",params!["session",256,"instance"],|r|r.get(3)).map_err(db_error)?;
        assert!(plan.contains("INDEX claude_event_journal_session_instance_sequence"),"{plan}");
        Ok(())
    }).unwrap();
}
fn legacy_store(path:&Path)->RouterStore {
    let mut connection=Connection::open(path).unwrap();
    connection.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    run_migrations(&mut connection).unwrap();run_normal_feature_migrations(&mut connection).unwrap();
    managed_conversations::migrate(&mut connection).unwrap();
    role_bridge::migrate(&mut connection,path).unwrap();endpoint_claims::migrate(&mut connection,path).unwrap();
    bridge_notifications::migrate(&mut connection).unwrap();goal_control::migrate(&connection).unwrap();assistant_processed::migrate(&connection).unwrap();
    RouterStore{connection:Mutex::new(connection),watch_slots:std::sync::Arc::new(Mutex::new(0)),_preview_profile:None}
}
fn event(root:&Path,kind:&str,sequence:i64)->Event {
    Event {event_id:id(),session_id:"10000000-0000-4000-8000-000000000001".into(),instance_id:"20000000-0000-4000-8000-000000000001".into(),sequence,cwd:root.to_string_lossy().into(),version:"2.1.286".into(),kind:kind.into(),turn_id:None,text:None,completed_at:None}
}
#[test] fn private_credentials_dedupe_order_restart_and_quota_boundary() {
    let temp=tempfile::tempdir().unwrap();let path=temp.path().join("router.db");
    let store=RouterStore::open_at(&path).unwrap();let pairing=store.create_claude_connection().unwrap();
    let start=event(temp.path(),"SESSION_START",1);
    assert!(store.ingest_claude_event("bad",&start).is_err());
    assert!(store.ingest_claude_event(&pairing.token,&start).unwrap());
    assert!(!store.ingest_claude_event(&pairing.token,&start).unwrap());
    let mut conflict=start.clone();conflict.kind="RUNNING".into();conflict.turn_id=Some(id());
    assert_eq!(store.ingest_claude_event(&pairing.token,&conflict).unwrap_err(),"CLAUDE_EVENT_REPLAY_CONFLICT");
    let mut complete=event(temp.path(),"COMPLETE",3);
    complete.turn_id=Some(id());complete.text=Some("完整回复\n\n```text\n保持原文\n```".into());complete.completed_at=Some(now());
    let mut active=event(temp.path(),"RUNNING",2);active.turn_id=complete.turn_id.clone();store.ingest_claude_event(&pairing.token,&active).unwrap();
    assert!(store.ingest_claude_event(&pairing.token,&complete).unwrap());
    assert_eq!(store.claude_session(&start.session_id).unwrap().latest_reply.unwrap().text,complete.text.clone().unwrap());
    drop(store);let store=RouterStore::open_at(&path).unwrap();
    assert!(!store.ingest_claude_event(&pairing.token,&complete).unwrap());
    let mut reordered=event(temp.path(),"RUNNING",1);reordered.turn_id=complete.turn_id.clone();
    assert_eq!(store.ingest_claude_event(&pairing.token,&reordered).unwrap_err(),"CLAUDE_EVENT_OUT_OF_ORDER");
    let mut next=event(temp.path(),"RUNNING",4);next.turn_id=Some(id());
    store.ingest_claude_event(&pairing.token,&next).unwrap();
    assert!(store.claude_session(&start.session_id).unwrap().latest_reply.is_none());
    assert!(!pairing.writes_enabled);assert!(!store.claude_catalog().unwrap().writes_enabled);
    store.revoke_claude_connection(&pairing.connection_id).unwrap();
    assert!(store.claude_catalog().unwrap().sessions.is_empty());
    assert!(store.claude_session(&start.session_id).is_err());
    assert!(store.ingest_claude_event(&pairing.token,&event(temp.path(),"HEARTBEAT",5)).is_err());
}
#[test] fn connection_root_instance_and_completion_fences() {
    let temp=tempfile::tempdir().unwrap();let other=tempfile::tempdir().unwrap();
    let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();
    let a=store.create_claude_connection().unwrap();let b=store.create_claude_connection().unwrap();
    let start=event(temp.path(),"SESSION_START",1);store.ingest_claude_event(&a.token,&start).unwrap();
    assert_eq!(store.ingest_claude_event(&b.token,&event(temp.path(),"HEARTBEAT",2)).unwrap_err(),"CLAUDE_SESSION_ALREADY_OWNED");
    let mut changed=event(other.path(),"RUNNING",2);changed.turn_id=Some(id());
    assert_eq!(store.ingest_claude_event(&a.token,&changed).unwrap_err(),"CLAUDE_ROOT_CHANGED");
    changed=event(temp.path(),"SESSION_START",1);changed.instance_id=id();
    assert_eq!(store.ingest_claude_event(&a.token,&changed).unwrap_err(),"CLAUDE_SESSION_INSTANCE_CHANGED");
    let incomplete=event(temp.path(),"COMPLETE",2);
    assert_eq!(store.ingest_claude_event(&a.token,&incomplete).unwrap_err(),"CLAUDE_COMPLETE_REPLY_UNPROVEN");
    store.with_connection(|c|{c.execute("UPDATE claude_sessions SET lease_until=0",[]).map_err(db_error)?;Ok(())}).unwrap();
    store.ingest_claude_event(&a.token,&changed).unwrap();
    assert!(store.ingest_claude_event(&a.token,&event(temp.path(),"HEARTBEAT",3)).is_err());
    store.with_connection(|c|{c.execute("UPDATE claude_connections SET expires_at=0",[]).map_err(db_error)?;Ok(())}).unwrap();
    assert!(store.claude_catalog().unwrap().sessions.is_empty());
    let replacement=store.create_claude_connection().unwrap();
    let mut recovered=event(temp.path(),"SESSION_START",1);recovered.instance_id=id();
    store.ingest_claude_event(&replacement.token,&recovered).unwrap();
    assert_eq!(store.claude_catalog().unwrap().sessions.len(),1);
    assert!(store.ingest_claude_event(&a.token,&event(temp.path(),"HEARTBEAT",5)).is_err());
}
#[test] fn newer_connection_takes_over_only_after_the_earlier_publisher_goes_quiet() {
    let temp=tempfile::tempdir().unwrap();
    let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();
    let old=store.create_claude_connection().unwrap();let new=store.create_claude_connection().unwrap();
    store.with_connection(|c|{c.execute("UPDATE claude_authorization SET issued_at=issued_at-1000 WHERE connection_id=?1",[&old.connection_id]).map_err(db_error)?;Ok(())}).unwrap();
    store.ingest_claude_event(&old.token,&event(temp.path(),"SESSION_START",1)).unwrap();
    let mut start=event(temp.path(),"SESSION_START",1);start.instance_id=id();
    // The earlier plugin is still reporting: never displaced.
    assert_eq!(store.ingest_claude_event(&new.token,&start).unwrap_err(),"CLAUDE_SESSION_ALREADY_OWNED");
    store.with_connection(|c|{c.execute("UPDATE claude_sessions SET lease_until=0",[]).map_err(db_error)?;Ok(())}).unwrap();
    // Both credentials remain valid; the plugin retries the same start event.
    assert!(store.ingest_claude_event(&new.token,&start).unwrap());
    let mut beat=start.clone();beat.event_id=id();beat.kind="HEARTBEAT".into();beat.sequence=2;
    assert!(store.ingest_claude_event(&new.token,&beat).unwrap());
    // The earlier credential can never take the conversation back.
    store.with_connection(|c|{c.execute("UPDATE claude_sessions SET lease_until=0",[]).map_err(db_error)?;Ok(())}).unwrap();
    let mut back=event(temp.path(),"SESSION_START",9);back.instance_id=id();
    assert_eq!(store.ingest_claude_event(&old.token,&back).unwrap_err(),"CLAUDE_SESSION_ALREADY_OWNED");
}
#[test] fn provider_migration_preserves_existing_history_and_foreign_keys() {
    let temp=tempfile::tempdir().unwrap();let path=temp.path().join("router.db");
    let store=legacy_store(&path);
    let project=store.create_project("fixture".into(),None).unwrap();let w=store.create_workstream(&project.id,"fixture".into()).unwrap();
    store.bind_role_bridge(&w.id,0,role_bridge::RoleBindingInput{provider:"CODEX".into(),external_id:"existing-thread-a".into(),label:"A".into(),cwd:Some(temp.path().to_string_lossy().into())},role_bridge::RoleBindingInput{provider:"CODEX".into(),external_id:"existing-thread-b".into(),label:"B".into(),cwd:Some(temp.path().to_string_lossy().into())}).unwrap();
    let bridge=store.role_bridge(&w.id).unwrap();
    let observation=store.record_reply_observation(&w.id,&bridge.decision.unwrap().endpoint.id,Some("codex:fictional-turn:fictional-message"),"old private fixture",None).unwrap().unwrap();
    let handoff=store.prepare_role_handoff(&w.id,"DECISION",&observation.id,"keep bytes\n\n```text\nfixture\n```").unwrap();
    store.approve_role_handoff(&handoff.id).unwrap();store.claim_role_handoff(&handoff.id).unwrap();
    let snapshot=serde_json::to_value(store.snapshot().unwrap()).unwrap();
    let schema=store.with_connection(|c|{
        let mut s=c.prepare("SELECT name,sql FROM sqlite_master WHERE type IN ('index','trigger') AND sql IS NOT NULL ORDER BY name").unwrap();
        let rows=s.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).unwrap().collect::<Result<Vec<_>,_>>().unwrap();Ok(rows)
    }).unwrap();drop(store);
    let store=RouterStore::open_at(&path).unwrap();
    assert_eq!(serde_json::to_value(store.snapshot().unwrap()).unwrap(),snapshot);
    assert_eq!(store.role_handoff(&handoff.id).unwrap().status,"SENDING");
    let after=store.with_connection(|c|{
        let mut s=c.prepare("SELECT name,sql FROM sqlite_master WHERE type IN ('index','trigger') AND sql IS NOT NULL ORDER BY name").unwrap();
        let rows=s.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).unwrap().collect::<Result<Vec<_>,_>>().unwrap();Ok(rows)
    }).unwrap();
    let preserved:Vec<_>=after.into_iter().filter(|(name,_)|name!="claude_event_journal_session_instance_sequence").collect();
    let mut expected=schema;
    // These independently maintained startup indexes are intentionally added
    // when an older provider schema is opened; all original DDL must survive.
    for (name,sql) in [
      ("claude_manual_pending_session","CREATE INDEX claude_manual_pending_session ON claude_manual_commands(session_id,offered_at)"),
      ("codex_subscription_receiver","CREATE INDEX codex_subscription_receiver ON claude_codex_subscriptions(receiver_sid,receiver_cwd,status,expires_at)"),
      ("watch_replies_latest_generation","CREATE INDEX watch_replies_latest_generation ON watch_replies(thread_id,generation,updated_at)"),
      ("watch_replies_queued_fifo","CREATE INDEX watch_replies_queued_fifo ON watch_replies(mode) WHERE status='QUEUED'")
    ] {expected.push((name.to_string(),sql.to_string()));}
    expected.extend(hot_reads::stored());
    expected.sort();assert_eq!(expected,preserved);
    store.with_connection(|c| {assert_eq!(c.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");assert!(!c.prepare("PRAGMA foreign_key_check").unwrap().exists([]).unwrap());assert_eq!(c.query_row("PRAGMA foreign_keys",[],|r|r.get::<_,i64>(0)).unwrap(),1);Ok(())}).unwrap();
}
#[test] fn failed_migration_rolls_back_schema_and_restores_foreign_key_enforcement() {
    let temp=tempfile::tempdir().unwrap();let path=temp.path().join("router.db");let store=legacy_store(&path);
    store.with_connection(|c|{
        let before:String=c.query_row("SELECT sql FROM sqlite_master WHERE name='endpoints'",[],|r|r.get(0)).unwrap();
        c.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO workstreams(id,project_id,name,status,created_at,updated_at) VALUES('orphan-fixture','missing-fixture','fixture','ACTIVE',1,1); PRAGMA foreign_keys=ON;").unwrap();
        assert_eq!(migrate(c,&path).unwrap_err(),"CLAUDE_MIGRATION_FOREIGN_KEY_INVALID");
        assert_eq!(c.query_row("SELECT sql FROM sqlite_master WHERE name='endpoints'",[],|r|r.get::<_,String>(0)).unwrap(),before);
        assert_eq!(c.query_row("PRAGMA foreign_keys",[],|r|r.get::<_,i64>(0)).unwrap(),1);
        assert!(!c.query_row("SELECT EXISTS(SELECT 1 FROM router_feature_migrations WHERE key='claude-code-adapter-v1')",[],|r|r.get::<_,bool>(0)).unwrap());
        Ok(())
    }).unwrap();
}
#[test] fn a_desktop_spare_session_survives_its_deleted_folder_and_moves_once_into_its_project() {
    let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pairing=store.create_claude_connection().unwrap();
    let spare=temp.path().join(".claude").join("spares").join("spare-AbC123");
    let mut start=event(temp.path(),"SESSION_START",1);start.cwd=spare.to_string_lossy().into();
    // The app deleted the spare folder already; its exact text still identifies the root.
    assert!(!spare.exists());assert!(store.ingest_claude_event(&pairing.token,&start).unwrap());
    let mut beat=start.clone();beat.event_id=id();beat.sequence=2;beat.kind="HEARTBEAT".into();assert!(store.ingest_claude_event(&pairing.token,&beat).unwrap());
    let project=temp.path().join("project");fs::create_dir(&project).unwrap();
    let mut moved=event(&project,"HEARTBEAT",3);assert!(store.ingest_claude_event(&pairing.token,&moved).unwrap());
    assert_eq!(store.claude_session(&start.session_id).unwrap().cwd,project.to_string_lossy());
    // Once in a real project, any further root change is refused.
    moved.event_id=id();moved.sequence=4;moved.cwd=temp.path().to_string_lossy().into();
    assert_eq!(store.ingest_claude_event(&pairing.token,&moved).unwrap_err(),"CLAUDE_ROOT_CHANGED");
    // A missing folder that is not a spare is still unavailable.
    let mut gone=event(&temp.path().join("missing"),"SESSION_START",1);gone.session_id="10000000-0000-4000-8000-000000000009".into();
    assert_eq!(store.ingest_claude_event(&pairing.token,&gone).unwrap_err(),"CLAUDE_ROOT_UNAVAILABLE");
    assert!(crate::claude_code::spare_root("C:/Users/x/.claude/spares/spare-q"));assert!(!crate::claude_code::spare_root(r"C:\Users\x\.claude\spares\spare-q\..\..\projects"));
}
#[test] fn a_reloaded_plugin_instance_reregisters_on_any_event_once_the_old_lease_lapses() {
    let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pairing=store.create_claude_connection().unwrap();
    let start=event(temp.path(),"SESSION_START",1);assert!(store.ingest_claude_event(&pairing.token,&start).unwrap());
    let mut reloaded=event(temp.path(),"SESSION_START",1);reloaded.instance_id="20000000-0000-4000-8000-000000000002".into();
    assert_eq!(store.ingest_claude_event(&pairing.token,&reloaded).unwrap_err(),"CLAUDE_SESSION_INSTANCE_CHANGED");
    store.with_connection(|c|{c.execute("UPDATE claude_sessions SET lease_until=1",[]).map_err(db_error)?;Ok(())}).unwrap();
    // Its start event was already dropped; a later heartbeat re-registers the instance.
    let mut beat=reloaded.clone();beat.event_id=id();beat.sequence=2;beat.kind="HEARTBEAT".into();
    assert!(store.ingest_claude_event(&pairing.token,&beat).unwrap());
    assert_eq!(store.claude_session(&start.session_id).unwrap().instance_id,reloaded.instance_id);
}
#[test] fn a_working_directory_inside_the_root_is_the_same_session() {
    let temp=tempfile::tempdir().unwrap();let sub=temp.path().join("src-tauri");fs::create_dir(&sub).unwrap();
    let (root,inner,other)=(temp.path().to_string_lossy().to_string(),sub.to_string_lossy().to_string(),std::env::temp_dir().to_string_lossy().to_string());
    assert!(crate::claude_code::within_root(&root,&inner));assert!(crate::claude_code::within_root(&root,&root));
    assert!(!crate::claude_code::within_root(&inner,&root));assert!(!crate::claude_code::within_root(&root,&other));
    let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pairing=store.create_claude_connection().unwrap();
    let start=event(temp.path(),"SESSION_START",1);store.ingest_claude_event_owned(&pairing.token,&start,true).unwrap();
    let mut beat=event(&sub,"HEARTBEAT",2);beat.session_id=start.session_id.clone();
    assert!(store.ingest_claude_event_owned(&pairing.token,&beat,true).unwrap());
    assert_eq!(store.claude_session(&start.session_id).unwrap().cwd,root);
}

#[test] fn transcript_recovers_plugin_shutdown_and_late_old_end_cannot_take_over() {
    let temp=tempfile::tempdir().unwrap();let store=RouterStore::open_at(temp.path().join("router.db")).unwrap();let pair=store.create_claude_connection().unwrap();
    let start=event(temp.path(),"SESSION_START",1);store.ingest_claude_event_owned(&pair.token,&start,true).unwrap();
    store.apply_claude_transcript(&start.session_id,&start.cwd,"FAILED",Some("claude_turn:p1"),None).unwrap();
    let end=event(temp.path(),"SESSION_END",2);store.ingest_claude_event_owned(&pair.token,&end,true).unwrap();
    assert_eq!(store.claude_session(&start.session_id).unwrap().state,"SESSION_END");
    // An unchanged transcript is still authoritative after plugin shutdown.
    store.apply_claude_transcript(&start.session_id,&start.cwd,"FAILED",Some("claude_turn:p1"),None).unwrap();
    assert_eq!(store.claude_session(&start.session_id).unwrap().state,"FAILED");
    let mut next=event(temp.path(),"SESSION_START",1);next.instance_id=id();store.ingest_claude_event_owned(&pair.token,&next,true).unwrap();
    assert_eq!(store.claude_session(&start.session_id).unwrap().state,"SESSION_START");
    // Even after expiry an old publisher cannot reclaim the new owner's slot by ending.
    store.with_connection(|c|{c.execute("UPDATE claude_sessions SET lease_until=0",[]).map_err(db_error)?;Ok(())}).unwrap();
    let late=event(temp.path(),"SESSION_END",3);assert_eq!(store.ingest_claude_event_owned(&pair.token,&late,true).unwrap_err(),"CLAUDE_SESSION_INSTANCE_CHANGED");
    assert_eq!(store.claude_session(&start.session_id).unwrap().instance_id,next.instance_id);
    let mut end=next.clone();end.event_id=id();end.sequence=2;end.kind="SESSION_END".into();store.ingest_claude_event_owned(&pair.token,&end,true).unwrap();
    let mut beat=next.clone();beat.event_id=id();beat.sequence=3;beat.kind="HEARTBEAT".into();store.ingest_claude_event_owned(&pair.token,&beat,true).unwrap();
    assert_eq!(store.claude_session(&start.session_id).unwrap().state,"SESSION_START");
    store.apply_claude_transcript(&start.session_id,&start.cwd,"FAILED",Some("claude_turn:p1"),None).unwrap();
    assert_eq!(store.claude_session(&start.session_id).unwrap().state,"FAILED");
}
