# Codex 直接给 Claude 管理会话发消息

复用已授权的 INSTANCE MCP 连接和 SEND_CHAT，不需要中转对话或新消息服务。
管理区任命只确定目标，不增加发送权限，也不证明调用者的原生身份。

1. 用 `agbrio_read_app` 的 `MANAGEMENT` 视图读取管理区的当前 `managerId`；
   不使用旧交接文档中的固定 ID，也不按标题匹配。
2. `agbrio_read_chat({threadId: managerId, cursor: null})`，读取 `sendContext`。
   已由 owner 任命的 Claude 管理者即使没有独立监听，也有聊天上下文；
   显式暂停/移除、原生会话身份、工作目录、插件就绪检查仍然生效。
3. `agbrio_prepare_action`：operation 为 `SEND_CHAT`，input 使用刚读到的
   threadId、generation、expectedTurnId 和 sourceSequence，加正文及
   `mode: "QUEUE", queueRequested: true`。同一意图保留 requestId 和输入。
4. 按现有授权审阅目标和正文，再 `agbrio_execute_action`，传原 actionId、
   expectedHash 和真实 assessment；不让执行助手自行授权。
5. 用原 actionId/hash 查 `agbrio_action_receipt`。QUEUED/SENDING 不是 SENT；
   只有独立原生回执才能证明送达。UNKNOWN 不重发、不换 ID。

默认排队等待当前轮结束，不能把失败改为 STEER 或直接 Enter。换任后重新读取管理区
和上下文，旧管理席位的虚拟 generation 失效；旧动作和不确定回执保留原身份。
显式监听和 Bridge 仍优先于管理席位上下文。

本地 owner 操作优先使用已安装的 `app-control/control.ps1` 的对应动作；
MCP 传输故障不证明业务未执行。先核原 action receipt，不因网络错误切换通道重发。
