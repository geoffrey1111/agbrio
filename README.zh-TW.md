<div align="center">

<img src="docs/assets/starling/icon.png" width="88" height="88" alt="" />

# Starling Agents

**一個人，也能帶一支 AI 團隊。**

Claude Code、Codex、Antigravity、Pi 照常使用。你只跟其中一個說話，它透過 Starling 替其他 Agent 派工、驗收，只把需要你決定的事帶回來。

**[下載 Windows 版](https://github.com/geoffrey1111/starling-agents/releases/latest)** &nbsp;·&nbsp; **[在瀏覽器裡試試](https://starling.geoffreygroup.cc)** &nbsp;·&nbsp; [Mac 測試版](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)

[English](README.md) · [简体中文](README.zh-CN.md) · **繁體中文** · [日本語](README.ja.md) · [한국어](README.ko.md)

</div>

<a href="https://starling.geoffreygroup.cc"><img src="docs/assets/starling/zh/hero.png" width="100%" alt="管理區" /></a>

<div align="center"><sub>真實介面，示範資料。</sub></div>

## 為什麼用 Starling

- **你只開一個視窗**：主 Agent 接需求、拆工作、派工、驗收。你不必再於幾個視窗之間複製貼上。
- **Agent 真的能用它**：介面上能做的事，Agent 用 MCP 或命令列都能做，每次寫入都有回執可查。可能已經送出的訊息，不會自己再送一次。
- **額度花在做事上**：Starling 自己不呼叫任何模型。你可以設成只在交付、提問、卡住時才喚醒管理對話，不必每做完一輪就叫一次。
- **你有的 Agent 都能進隊**：已支援 35 家：Claude Code、Codex、Antigravity、OpenCode、Gemini CLI、Copilot CLI、Cursor CLI、Qwen Code、Kimi Code 等，不論來自哪家，都在一支隊伍裡接工作。名單外的，只要支援 ACP，填個名字和啟動命令就能加進來。
- **輕**：以 Rust 和 Tauri 寫成，直接使用 Windows 內建的 WebView，不必再裝一個瀏覽器核心。

## 有什麼

<table>
<tr><td width="58%"><img src="docs/assets/starling/zh/team.png" width="100%" alt="管理區" /></td><td width="42%" valign="middle"><h3>管理區</h3><p>把對話放進管理區，每個區有一個管理對話和幾個執行對話，不論它們在哪個應用程式裡。一張圖看清誰在做事、誰在等、誰卡住了。</p></td></tr>
<tr><td width="42%" valign="middle"><h3>每個 Agent 點一次就好</h3><p>Starling 會找到電腦上的 Agent，從官方來源裝好你想要的，再替你連上。每一頁先說能不能用，不能用就給一個按鈕。</p></td><td width="58%"><img src="docs/assets/starling/zh/agents.png" width="100%" alt="每個 Agent 點一次就好" /></td></tr>
<tr><td width="58%"><img src="docs/assets/starling/zh/rules.png" width="100%" alt="內建協作規範" /></td><td width="42%" valign="middle"><h3>內建協作規範</h3><p>先問清楚再動手；第一行寫明是交付、待審還是卡住；做完先自查；記住教訓；聊太久就寫好交接，換新對話接著做。這些來自真實專案裡帶 Agent 做事的經驗，不想要的可以關掉。</p></td></tr>
<tr><td width="42%" valign="middle"><h3>對話、看板和待辦</h3><p>讀取和回覆任何一個對話，看 Agent 發布的頁面，只決定那幾件需要你決定的事。</p></td><td width="58%"><img src="docs/assets/starling/zh/chat.png" width="100%" alt="對話、看板和待辦" /></td></tr>
<tr><td width="58%" align="center"><img src="docs/assets/starling/zh/phone.png" width="100%" alt="手機上" /></td><td width="42%" valign="middle"><h3>手機上</h3><p>掃碼配對就能用，不必經過應用程式商店：看對話、回答問題、核准、收通知。託管連線免費，也可以自己架設中繼。</p></td></tr>
</table>

## 開始使用

1. [下載安裝檔](https://github.com/geoffrey1111/starling-agents/releases/latest)並開啟。
2. 選你平常用的 Agent，再選一個當主 Agent。
3. 點連線。缺的會替你裝好，Starling 自己的登入也會自動完成。
4. 告訴主 Agent 你想要什麼。

## 支援哪些

<img src="docs/assets/starling/works-with.png" width="100%" alt="Claude Code · Codex · Antigravity · Pi · OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi" />

| 應用程式 | 能被派工 | 能用 Starling |
| --- | --- | --- |
| Claude Code · Codex · Antigravity | 能 | 能 |
| Pi | 能接子任務 | 不能 |
| OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi | 能 | 能 |
| 網頁版 Claude、ChatGPT、Gemini | 不能 | 能，填一個 MCP 位址 |

第一次派工前，先在那個應用程式裡登入好。

## 先說清楚

- **這是預覽版**。版本號帶 rc，更新較頻繁。
- **Windows**（x64）是主要平台。安裝檔有更新簽章，但沒有 Windows 發行者憑證，SmartScreen 可能會先問你一次。可以對照發布頁上的 SHA-256。
- **Mac** 是 Apple Silicon 測試版，只在 GitHub 上建置和檢查過，沒有在實體 Mac 上驗證，也少一些 Windows 上的功能，見[發布頁](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)。
- **資料留在你的電腦上**。對話仍在原來的應用程式裡。只有你開啟手機連線後，才會經過中繼。[安全說明](SECURITY.md)
- Starling 以前叫 Agbrio，所以少數檔案名稱和資料夾名稱還是舊的。

## 自己建置

需要 Node.js 24、Rust 1.98，以及系統對應的 Tauri 相依套件。

```sh
npm ci
npm run build:node-runtime
npm run tauri dev
```

[開始使用](docs/START_HERE.md) · [手機](docs/PHONE_SETUP.md) · [命令列](tools/agbrio-control/README.md) · [Claude Code 外掛](tools/starling-plugin/README.md) · [回報問題](https://github.com/geoffrey1111/starling-agents/issues/new/choose)

[MIT](LICENSE)。第三方說明見 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。各應用程式的名稱和標誌歸各自擁有者，Starling 與它們沒有隸屬關係。
