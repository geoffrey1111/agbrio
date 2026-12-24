# 直接向本机对话发消息（用户 2026-12-23 定）

完整原生编号对应本机真实对话，即可走已有授权发送链路；不用先监听、不用成为经理，也不用绑定 Bridge。暂停或移除监听只影响通知，不阻止发消息；发送不会新增或恢复监听。

1. 给经理发消息时，先读 MANAGEMENT 的当前 managerId，不能按标题或旧交接文档猜。普通收件方直接使用完整原生编号。
2. 用 starling_read_chat 读当前 sendContext：threadId、generation、expectedTurnId、sourceSequence。无通知来源的新消息用 sourceSequence:null。
3. prepare SEND_CHAT 的 mode 默认 AUTO、queueRequested:false：Claude 空闲时 SEND，RUNNING 时向当前原生回合 STEER。只有用户明确要求等空闲，才用 QUEUE、queueRequested:true。明确传的旧 turnId 必须重读，不能猜。
4. 仍按原有授权审阅准确正文和收件方，execute 原 actionId/hash；本规则不让执行线自己批准授权，也不扩大旧 Bridge 级 grant。
5. 查原 actionId/hash 的 action_receipt。QUEUED 是 Starling 本地等待；SENDING + CLAUDE_NATIVE_RECEIPT_PENDING 表示已调用 Claude 提交接口、等原生行回执；它们都不是最终 SENT。SENT 仍须独立原生消息行。UNKNOWN 不重发、不换编号，不转备用通道。

会话身份、真实目录、generation/turn、Claude 插件在线/新鲜租约、未回答的原生权限与提问、发送者授权及已有不确定写入检查仍保留。管理席位和 Bridge 的元数据通知继续按原路由复核，不能因普通消息放开而冒充管理授权。

本机 CLI 使用已安装 app-control/control.ps1 的 SendConversation / SendConversationFallback；Claude AUTO 忙时走引导，明确 QUEUE 才等待。MCP 传输失败不证明没执行；已有 prepare/execute/actionId 或 UNKNOWN 时只核原回执。
