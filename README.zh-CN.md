<div align="center">

<img src="docs/assets/starling/icon.png" width="88" height="88" alt="" />

# Starling Agents

**一个人，也能带一支 AI 团队。**

Claude Code、Codex、Antigravity、Pi 照常用。你只跟其中一个说话，它通过 Starling 给其他 Agent 派活、验收，只把需要你定的事带回来。

**[下载 Windows 版](https://github.com/geoffrey1111/starling-agents/releases/latest)** &nbsp;·&nbsp; **[在浏览器里试试](https://starling-agents.pages.dev)** &nbsp;·&nbsp; [Mac 测试版](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)

[English](README.md) · **简体中文** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

</div>

<a href="https://starling-agents.pages.dev"><img src="docs/assets/starling/zh/hero.png" width="100%" alt="管理区" /></a>

<div align="center"><sub>真实界面，演示数据。</sub></div>

## 为什么用 Starling

- **你只开一个窗口**：主 Agent 接需求、拆活、派活、验收。你不用再在几个窗口之间复制粘贴。
- **Agent 真的能用它**：界面上能做的事，Agent 用 MCP 或命令行都能做，每次写入都有回执可查。可能已经发出去的消息，不会自己再发一遍。
- **额度花在干活上**：Starling 自己不调用任何模型。你可以设成只在交付、提问、卡住时才叫醒管理对话，不必每做完一轮就叫一次。
- **你有的 Agent 都能进队**：已支持 35 家：Claude Code、Codex、Antigravity、OpenCode、Gemini CLI、Copilot CLI、Cursor CLI、Qwen Code、Kimi Code 等，不管来自哪家，都在一支队伍里接活。名单外的，只要支持 ACP，填个名字和启动命令就能加进来。
- **轻**：用 Rust 和 Tauri 写，直接用 Windows 自带的 WebView，不用再装一个浏览器内核。

## 有什么

<table>
<tr><td width="58%"><img src="docs/assets/starling/zh/team.png" width="100%" alt="管理区" /></td><td width="42%" valign="middle"><h3>管理区</h3><p>把对话放进管理区，每个区有一个管理对话和几个执行对话，不管它们在哪个应用里。一张图看清谁在干活、谁在等、谁卡住了。</p></td></tr>
<tr><td width="42%" valign="middle"><h3>每个 Agent 点一次就好</h3><p>Starling 会找到电脑上的 Agent，从官方来源装好你想要的，再帮你连上。每一页先说能不能用，不能用就给一个按钮。</p></td><td width="58%"><img src="docs/assets/starling/zh/agents.png" width="100%" alt="每个 Agent 点一次就好" /></td></tr>
<tr><td width="58%"><img src="docs/assets/starling/zh/rules.png" width="100%" alt="自带协作规范" /></td><td width="42%" valign="middle"><h3>自带协作规范</h3><p>先问清楚再动手；第一行写明是交付、待审还是卡住；做完先自查；记住教训；聊太久就写好交接，换新对话接着做。这些来自真实项目里带 Agent 干活的经验，不想要的可以关掉。</p></td></tr>
<tr><td width="42%" valign="middle"><h3>对话、看板和待办</h3><p>读和回复任何一个对话，看 Agent 发布的页面，只决定那几件需要你定的事。</p></td><td width="58%"><img src="docs/assets/starling/zh/chat.png" width="100%" alt="对话、看板和待办" /></td></tr>
<tr><td width="58%" align="center"><img src="docs/assets/starling/zh/phone.png" width="100%" alt="手机上" /></td><td width="42%" valign="middle"><h3>手机上</h3><p>扫码配对就能用，不用应用商店：看对话、回答问题、批准、收通知。托管连接免费，也可以自己搭中转。</p></td></tr>
</table>

## 开始用

1. [下载安装包](https://github.com/geoffrey1111/starling-agents/releases/latest)并打开。
2. 选你平时用的 Agent，再选一个当主 Agent。
3. 点连接。缺的会帮你装好，Starling 自己的登录也会自动完成。
4. 告诉主 Agent 你想要什么。

## 支持哪些

<img src="docs/assets/starling/works-with.png" width="100%" alt="Claude Code · Codex · Antigravity · Pi · OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi" />

| 应用 | 能被派活 | 能用 Starling |
| --- | --- | --- |
| Claude Code · Codex · Antigravity | 能 | 能 |
| Pi | 能接子任务 | 不能 |
| OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi | 能 | 能 |
| 网页版 Claude、ChatGPT、Gemini | 不能 | 能，填一个 MCP 地址 |

第一次派活前，先在那个应用里登录好。

## 先说清楚

- **这是预览版**。版本号带 rc，更新比较频繁。
- **Windows**（x64）是主要平台。安装包有更新签名，但没有 Windows 发布者证书，SmartScreen 可能会先问你一次。可以对照发布页上的 SHA-256。
- **Mac** 是 Apple Silicon 测试版，只在 GitHub 上构建和检查过，没有在实体 Mac 上验证，也少一些 Windows 上的功能，见[发布页](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)。
- **数据留在你的电脑上**。对话仍在原来的应用里。只有你打开手机连接后，才会经过中转。[安全说明](SECURITY.md)
- Starling 以前叫 Agbrio，所以少数文件名和文件夹名还是旧的。

## 自己构建

需要 Node.js 24、Rust 1.98，以及系统对应的 Tauri 依赖。

```sh
npm ci
npm run build:node-runtime
npm run tauri dev
```

[开始使用](docs/START_HERE.zh-CN.md) · [手机](docs/PHONE_SETUP.md) · [命令行](tools/agbrio-control/README.md) · [Claude Code 插件](tools/starling-plugin/README.md) · [反馈问题](https://github.com/geoffrey1111/starling-agents/issues/new/choose)

[MIT](LICENSE)。第三方说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。各应用的名称和标志归各自所有者，Starling 与它们没有隶属关系。
