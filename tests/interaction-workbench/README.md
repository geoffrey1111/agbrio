# 界面预览

用演示数据打开真实界面，不连接账号，也不发送消息。

| 页面 | 地址（先启动 `npm run dev`） |
| --- | --- |
| 工作台、设置 | `tests/interaction-workbench/index.html?preview` |
| 管理区总览 | 加 `&management&org`；全新用户加 `&empty`；手机加 `&phone` |
| 新手引导 | `tests/first-run/index.html`；英文加 `?lang=en` |
| 文件预览 | `tests/interaction-workbench/file-preview.html` |

设置分五页：连接（这台电脑上的所有 Agent、共用设置、可以添加的 Agent）、手机、通知、用量（每个平台一张卡）、通用（更新、语言、看板来源、关于）。“重新运行设置引导”常驻在设置分类下方。

`&grant=3` 看授权还剩 3 天的提醒，`&grant=-1` 看已到期的。`&noaddress` 看没有 MCP 地址时的样子。

导出不依赖开发服务器的单文件：

```powershell
node tests/interaction-workbench/export-preview.mjs 'D:/path/to/starling.html' workbench '?preview&management&org'
node tests/interaction-workbench/export-preview.mjs 'D:/path/to/guide.html' first-run
```
