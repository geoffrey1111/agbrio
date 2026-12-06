//! Application commands shared by authenticated HTTP, MCP and local maintenance.
//! This surface never calls a provider, changes approval policy or returns chat data.
use crate::{host_application::RouterCore, HostRuntime};
use serde_json::{json, Value};

pub(crate) const API_VERSION: u32 = 1;
pub(crate) fn version() -> &'static str {
    option_env!("VITE_AGBRIO_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

pub(crate) fn capabilities(scope: &str) -> Value {
    let instance = matches!(scope,"INSTANCE"|"OWNER");
    let cli_path=(instance&&cfg!(windows)).then(||std::env::current_exe().ok()).flatten().and_then(|p|p.parent().map(|d|d.join("app-control/control.ps1"))).filter(|p|p.is_file()).map(|p|p.to_string_lossy().into_owned());
    json!({
        "apiVersion":API_VERSION,"appVersion":version(),"scope":scope,
        "tools":crate::assistant_mcp::tools_for_scope(scope)["tools"],
        "discoveryOnly":true,"delegationRequired":true,
        "operationPreference":{"delegated":"MCP","ownerLocal":"CLI","visualFallback":"ONLY_WHEN_NO_AUTHORIZED_API","rule":"Discover capabilities first; prefer MCP for granted operations and the current-user CLI for local owner operations."},
        "memberAutoContinue":if instance{json!({"default":false,"cliCommand":"SetMemberNotifications","cliParameter":"AutoContinue","cliValues":["ON","OFF"],"memberField":"autoContinue","reviewField":"autoContinueReview","reviewCliParameter":"AutoContinueReview","reviewInstruction":router_core::store::member_auto_continue::REVIEW_INSTRUCTION,"receiptField":"zones[].autoContinueActions","receiptTool":"agbrio_action_receipt","instruction":router_core::store::member_auto_continue::INSTRUCTION,"ownerPolicyOnly":true,"automaticReplay":false})}else{Value::Null},
        "queuedMessageWithdrawal":if instance{json!({"tool":"agbrio_withdraw_queued_chat","requires":["actionId","expectedHash"],"claudeQueueExpiryMinutes":30,"ownership":"ORIGINAL_ACTION_GRANT","nativeCallerAttested":false,"onlyBeforeNativeClaim":true,"neverWithdraws":["SENDING","UNKNOWN","SENT"],"receiptTool":"agbrio_action_receipt"})}else{Value::Null},
        "management":if instance{json!({"mcpRead":{"tool":"agbrio_read_app","view":"MANAGEMENT","legacyConnectorFallback":{"tool":"agbrio_read_app","view":"FULL","field":"management"}},"localCliRead":"ListManagementZones","localCliChange":"ChangeManagementZone","automaticCodexNoticeDelivery":"WAIT_FOR_IDLE_NEVER_STEER","memberNotifications":{"cliCommand":"SetMemberNotifications","modeField":"subscriptions[].reportingMode","modes":["ALL","IMPORTANT","OFF"],"importantFinalPrefixes":["【交付】","【待审】","【卡住】","【阻塞】","【找总管理】","【停"],"questionsFailuresUnknown":"AUTOMATIC","productionChainRead":false},"mcpWrite":instance,"mcpJoin":{"operation":"ENABLE_WATCH","createdBySameGrantOnly":true,"requires":["threadId","management.zoneId","management.revision","management.managerId","management.generation"],"callerAttested":false},"executorView":"RUNNING_ONLY","membershipRetention":"EXPLICIT_CHANGES_ONLY"})}else{Value::Null},
        "boards":{"listTool":"agbrio_list_boards","readTool":"agbrio_read_board","readScope":"THIS_AUTHORIZED_AGBRIO_INSTANCE","defaultFlow":"OWNER_LOCAL_CLI","maxBoards":32,"mcpWrite":false,"publication":"OWNER_LOCAL_CLI_OR_DESKTOP","reviewService":{"kind":"REVIEW","publication":"OWNER_LOCAL_ONLY","command":"PublishReviewBoard -Folder <exact-original-service-root> -ReviewPort <loopback-port>","writer":"ORIGINAL_REVIEW_SERVICE","authentication":"PAIRED_DEVICE_ONLY","mcpApproval":false,"statusTool":"agbrio_read_board","statusFilters":["group","since","until"],"statusReadOnly":true},"cliPath":&cli_path,"command":"app-control/control.ps1 -Command PublishBoard -Folder <absolute-folder>","manifest":"agbrio-board.json","schema":{"schemaVersion":1,"title":"My board","entry":"index.html","files":["index.html"]},"phone":"existing paired mobile origin; no separate domain setup","updates":"edit manifest-listed files in the registered folder","limits":{"files":256,"fileBytes":8388608,"totalBytes":33554432},"sandbox":"read-only presentation; no provider, permission or approval authority"},
        "applicationReads":instance,
        "http":if scope=="OWNER" {json!({"capabilities":"GET /v1/mobile/app/capabilities","diagnostics":"GET /v1/mobile/app/diagnostics","authentication":"existing owner authentication"})}else{Value::Null},
        "providers":{
            "ANTIGRAVITY":{"read":true,"mcpWrite":instance,"createChat":"REVIEWED_CREATE_CHAT","createChatSettings":{"modelsTool":"agbrio_list_agent_models","defaultsField":"creationDefaults","ownerCliDefaultsField":"providers[].creationDefaults","explicitModelOverridesDefault":true,"directJudgmentExample":"gemini-4-neon-high","scope":"NEW_THREAD_ONLY"},"transport":"NATIVE_ACP","identity":"antigravity:<nativeSessionId>","queueRequiresExplicitRequest":true,"steer":false,"nativePermissionBypass":false,"deliveryReceipt":"NATIVE_PROMPT_RESULT","nativeTurnIdExposed":false,"runtimeVerificationRequired":true},
            "PI":{"read":true,"mcpWrite":instance,"createChat":"REVIEWED_CREATE_CHAT","modelsTool":"agbrio_list_pi_models","identity":"pi:<nativeSessionId>","parentRelation":"REVIEWED_AGBRIO_DELEGATION","nativeCallerAttested":false,"directoryPermission":"OWNER_WORKSPACE_CEILING_MANAGER_TASK_SUBSET","modelSelection":["modelProvider","model","thinking"],"automaticRouting":"NOT_INSTALLED","defaultFollowUp":"NATIVE_STEER_WHEN_ACTIVE_SEND_WHEN_IDLE","implicitQueue":false,"terminal":"OWNER_AUTHORIZED_TASK_POLICY","administrator":"VERIFIED_WINDOWS_TOKEN_AND_UAC","resourceInheritance":"NATIVE_CONTEXT_AND_EXPLICIT_SKILL_ROOTS","taskScopeFields":["accessRoots","writable"],"directShellApi":false,"nativeTaskRestore":"EXACT_ORIGINAL_FILE_REVIEWED_ENABLE_WATCH","runtimeVerificationRequired":true},
            "CODEX":{"read":true,"createChat":"REVIEWED_CREATE_CHAT","createChatSettings":{"modelsTool":"agbrio_list_codex_models","fields":["model","effort","serviceTier"],"scope":"NEW_THREAD_ONLY","standardSpeed":"default","globalConfigWrite":false},"defaultFollowUp":"STEER_WHEN_ACTIVE_SEND_WHEN_IDLE","implicitQueue":false,"writes":"EXISTING_REVIEWED_ACTIONS","runtimeVerificationRequired":true},
            "CHATGPT":{"read":true,"writes":"EXISTING_REVIEWED_HANDOFF","accountSecurityStop":true},
            "CLAUDE_CODE":{"read":true,"writes":"OWNER_TEXT_FILES_AND_REVIEWED_INSTANCE_TEXT","mcpWrite":instance,"assistantSend":{"operation":"SEND_CHAT","textOnly":true,"reviewRequired":true,"idleRequiresInputReady":true,"busyRequiresExplicitQueue":true,"steer":false,"deliveryReceipt":"agbrio_action_receipt","nativeReceiptRequired":true},"attachments":"OWNER_LOCAL_FILE_REFERENCE","attachmentLimits":{"fileBytes":10485760,"totalBytes":41943040,"files":4},"goalControl":false}
        },
        "conversationCreation":if instance{json!({"ownerLocalCli":{"options":"ConversationOptions","create":"CreateConversation -CreationInputFile <original-request.json>","receipt":"ConversationReceipt -RequestId <original-request-id>"},"platforms":["CODEX","ANTIGRAVITY"],"claudeDesktopNewConversation":false,"firstInstruction":"EXPLICIT_OWNER_INPUT","retry":"READ_ORIGINAL_RECEIPT_NO_AUTOMATIC_REPLAY"})}else{Value::Null},
        "localMaintenance":{"transport":"WINDOWS_CURRENT_USER_NAMED_PIPE","cliPath":cli_path,"commands":["CONVERSATION_COMMAND","CHAIN_AUTOSYNC_STATUS","CHAIN_AUTOSYNC_CONFIGURE","STATUS","UPDATE_READINESS","RESUME_INTERRUPTED_QUEUE","CAPABILITIES","DIAGNOSTICS","SHUTDOWN","PUBLISH_BOARD","PUBLISH_REVIEW_BOARD","REGISTER_CODEX_NOTICES","LIST_MANAGEMENT_ZONES","READ_MANAGEMENT_ZONE","CHANGE_MANAGEMENT_ZONE","REPLACE_ZONE_MANAGER","ADD_ZONE_EXECUTORS","CONVERSATION_OPTIONS","CREATE_CONVERSATION","CONVERSATION_RECEIPT","ANTIGRAVITY_PERMISSIONS","SET_ANTIGRAVITY_PERMISSIONS","CLAUDE_MANAGER_WAKE","SET_CLAUDE_MANAGER_WAKE","REFRESH_CLAUDE_PLUGIN","PRODUCTION_MONITOR_STATUS","PRODUCTION_MONITOR_CONFIGURE","PATROL_STATUS","PATROL_ENABLE","PATROL_DISABLE","PATROL_CHANGE"],"conversationFallback":{"help":"DeliveryHelp (works without Host)","afterReadFailure":"SendConversationFallback -ChangeJsonFile <zero-write-proof-and-message.json> -RequestId <stable-guid>","read":"ReadConversation -Compact -SessionId <full-native-id>","send":"SendConversation -ChangeJsonFile <utf8-request.json> -RequestId <original-stable-guid>","receipt":"ReadMessageReceipt -ChangeJsonFile <threadId-replyId.json>","authority":"CURRENT_USER_LOCAL_OWNER_NOT_NATIVE_SENDER_ATTESTATION","uncertainWrite":"INSPECT_ORIGINAL_RECEIPT_NEVER_CROSS_CHANNEL_REPLAY","claudeMode":"QUEUE_ONLY"},"start":"external local CLI","shutdownRequiresExactInstance":true,"remoteShutdown":false},
        "rules":["Discovery is not delegation or runtime readiness","Use stable native identities and existing review/receipt commands","After uncertain writes inspect the original receipt; never resend automatically","No shell, credentials, provider restart or permission changes"]
    })
}

pub(crate) fn diagnostics(core: &RouterCore, host: Option<&HostRuntime>) -> Result<Value, String> {
    let watches=core.store.codex_watches().map_err(|_|"APP_DIAGNOSTICS_STORE_UNAVAILABLE")?;
    let catalog=core.store.claude_catalog().map_err(|_|"APP_DIAGNOSTICS_STORE_UNAVAILABLE")?;
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
    let codex=match core.session.try_lock() {
        Ok(s)=>json!({"observation":"AVAILABLE","connecting":s.connecting,"borrowed":s.codex_adapter_borrowed,"connected":s.adapter.as_ref().is_some_and(|a|!a.is_closed())}),
        Err(_)=>json!({"observation":"BUSY","connected":null})
    };
    let runtime=host.map(|h| {
        let web=h.web.status();
        json!({"instanceId":h.instance_id(),"pid":std::process::id(),"mobileListening":h.mobile_address().is_some(),
            "web":{"localReady":web.local_ready,"tunnelReady":web.tunnel_ready,"publicReady":web.public_ready,"checkedAt":web.checked_at}})
    });
    Ok(json!({"apiVersion":API_VERSION,"appVersion":version(),"checkedAt":now,"host":runtime,
        "store":{"readable":true},"codex":codex,
        "claude":{"plugin":crate::claude_code::plugin_versions(),"registeredSessions":catalog.sessions.len(),"livePublishers":catalog.sessions.iter().filter(|s|s.lease_until>now&&s.state!="SESSION_END").count(),"mcpWrite":true,"writeMode":"REVIEWED_INSTANCE_TEXT_ONLY","readiness":"PER_SESSION_FRESH_INPUT_LEASE_REQUIRED"},
        "watches":{"total":watches.len(),"enabled":watches.iter().filter(|w|w.enabled).count()},
        "coverage":"LOCAL_OBSERVATION_ONLY","providerProbePerformed":false,
        "connectorDiagnostics":{"coverage":"HOST_ONLY_CLIENT_TOOL_REGISTRY_NOT_OBSERVABLE","toolUnavailable":"A tool listed in the client can still be unavailable before reaching Host; Host liveness cannot identify that failure. Rediscover client tools and retry a read once. For unavailable writes inspect the original action receipt; never resend or mint a replacement ID.","managementSchemaFallback":"agbrio_read_app view FULL returns management; local owner CLI ReadManagementZone is also available"},
        "notice":"Counts and liveness do not prove end-to-end delivery, provider account readiness or user acceptance"}))
}
