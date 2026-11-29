# 只把要事报告给总管理

管理区 → **向上报告**：选择接收管理区、选择“只推要事”，保存。
规则绑定两个管理区的席位，跟随当前负责人，不按名字匹配，也不把子管理改成执行成员。
当前自动报告只支持 Codex 负责人作为源；换成 Claude、源监听暂停或目标负责人缺失时
规则暂停，保留配置。接收者可以是 Claude Code 或 Codex，使用原有固定元数据通知渠道。

“只推要事”推送提问、失败/中断、原生未知状态；普通完成回合仅在**最终回复第一行**
以 `【找总管理】` 开头时推送。中间 commentary、工具输出或 private reasoning 不能触发。
Host 仅在需要分类的完成回合读取有界的原生 final_answer，落库仅保留布尔标记，
不转发最终回复正文。未读到 final_answer 不当成普通完成；后续检查仍可恢复分类。
日常回合不唤醒总管理。规则本身不调用模型；真正投递的一条通知可能唤醒接收会话。

可切换“每轮完成都报告”或关闭。关闭只取消未来自动报告，不停止对话、不改权限。
直接 SEND_CHAT 仍通过现有审阅和 QUEUE 回执。普通完成通知保留原有监听方式，
不因为升级而替全部管理区开启报告。

同一事件去重；已尝试/UNKNOWN、已送达和过期 BACKLOG 不因换任或改模式而重放。
尚未尝试的 READY 通知可向新接收席位重新对账。循环报告配置被拒绝。
旧 `codex_wait followTask:true` 若目标与 owner 配置相同，复用此席位路线，
不旁路建立一条“每轮都发”的重复订阅。无需恢复已取消的旧订阅。

## Owner CLI

优先使用已安装 `app-control/control.ps1`。先 ListManagementZones 取得区 ID/revision，再：

```powershell
$change=@{action='REPORTING';zoneId='<子管理区 ID>';revision=7;reportMode='IMPORTANT';reportTargetZoneId='<总管理区 ID>'}|ConvertTo-Json -Compress
& 'D:/apps/AI Work Router/app-control/control.ps1' -Command ChangeManagementZone -RequestId ([guid]::NewGuid()) -ChangeJson $change
```

关闭用 reportMode `OFF`。本地 CLI、桌面和配对 PWA 共用 revision/requestId 原子回执。
读取 management.zones[].reporting 得到 mode、targetZoneId、sourceId、receiverId、state。
MCP 可读这些字段，但不能自行任命管理者、开启路线或扩大授权。

验证采用隔离存储和模拟原生 RPC，不派发真实业务：普通回合过滤、提问和标记结果、
失败/未知、去重、双方换任、关闭、循环拒绝、旧 wait 复用、commentary 不触发。
真实手机布局和真实业务通知仍需 owner 更新后验收。
