<div align="center">

<img src="docs/assets/starling/icon.png" width="88" height="88" alt="" />

# Starling Agents

**One person. A whole team of agents.**

Keep using Claude Code, Codex, Antigravity and Pi as they are. You talk to one of them; it hands work to the others through Starling, checks the results, and brings you only what needs you.

**[Download for Windows](https://github.com/geoffrey1111/starling-agents/releases/latest)** &nbsp;·&nbsp; **[Try it in the browser](https://starling-agents.pages.dev)** &nbsp;·&nbsp; [Mac beta](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)

**English** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

</div>

<a href="https://starling-agents.pages.dev"><img src="docs/assets/starling/en/hero.png" width="100%" alt="Areas with a manager" /></a>

<div align="center"><sub>Real interface, demo data.</sub></div>

## Why Starling

- **You open one app**: Your main agent takes the request, splits it up, hands it out and checks the work. You stop copying messages between windows.
- **Agents can really use it**: Everything you can do on screen, an agent can do through MCP or the command line, and every write returns a receipt it can check. A message that may already have been sent is never sent again by itself.
- **Your quota goes into the work**: Starling never calls a model itself. You can set a manager to be woken only for a delivery, a question or a blocker, instead of every turn an executor finishes.
- **Bring the agents you already have**: 35 agents work in one team, whoever makes them: Claude Code, Codex, Antigravity, OpenCode, Gemini CLI, Copilot CLI, Cursor CLI, Qwen Code, Kimi Code and more. Any other agent that speaks ACP joins with a name and its start command.
- **Light**: Rust and Tauri, using the WebView already in Windows instead of shipping a browser.

## What you get

<table>
<tr><td width="58%"><img src="docs/assets/starling/en/team.png" width="100%" alt="Areas with a manager" /></td><td width="42%" valign="middle"><h3>Areas with a manager</h3><p>Put conversations into areas. Each has one manager and its executors, whichever app they run in. The map shows who is working, who is waiting and who is stuck.</p></td></tr>
<tr><td width="42%" valign="middle"><h3>One press per agent</h3><p>Starling finds the agent apps on your computer, installs the ones you want from their official source, and connects them. Each page says whether it works and gives you one button if it does not.</p></td><td width="58%"><img src="docs/assets/starling/en/agents.png" width="100%" alt="One press per agent" /></td></tr>
<tr><td width="58%"><img src="docs/assets/starling/en/rules.png" width="100%" alt="Working rules, built in" /></td><td width="42%" valign="middle"><h3>Working rules, built in</h3><p>Ask before guessing. Say on the first line whether it is a delivery, a review or a blocker. Check your own work. Remember what went wrong. Pick up where a long conversation left off. These come from running real projects with agents; switch off the ones you do not want.</p></td></tr>
<tr><td width="42%" valign="middle"><h3>Chats, boards and to-dos</h3><p>Read and answer any conversation, look at the pages your agents publish, and decide the few things that need you.</p></td><td width="58%"><img src="docs/assets/starling/en/chat.png" width="100%" alt="Chats, boards and to-dos" /></td></tr>
<tr><td width="58%" align="center"><img src="docs/assets/starling/en/phone.png" width="100%" alt="On your phone" /></td><td width="42%" valign="middle"><h3>On your phone</h3><p>Scan a code to pair. Starling opens as a web app, with no app store: read chats, answer questions, approve, and get notified. The hosted connection is free, or run your own relay.</p></td></tr>
</table>

## Start

1. [Download the installer](https://github.com/geoffrey1111/starling-agents/releases/latest) and open it.
2. Pick the agents you use and the one you want to talk to.
3. Press connect. Starling installs what is missing and signs in to itself.
4. Tell your main agent what you want.

## Works with

<img src="docs/assets/starling/works-with.png" width="100%" alt="Claude Code · Codex · Antigravity · Pi · OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi" />

| App | Can be given work | Can use Starling |
| --- | --- | --- |
| Claude Code · Codex · Antigravity | Yes | Yes |
| Pi | Subtasks | No |
| OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi | Yes | Yes |
| Claude, ChatGPT and Gemini on the web | No | Yes, through an MCP address |

Sign in once inside an app before you hand it work.

## Good to know

- **This is a preview.** Versions are release candidates, and updates come often.
- **Windows** (x64) is the main platform. The installer carries an update signature, but not a Windows publisher certificate, so SmartScreen may ask before opening it. Compare the SHA-256 on the release page.
- **Mac** is an Apple Silicon beta built and checked on GitHub, not on a physical Mac. It leaves out some Windows features; see its [release page](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289).
- **Your data stays on your computer.** Conversations stay in the original apps. The phone connection goes through a relay only when you turn it on. [Security](SECURITY.md)
- Starling used to be called Agbrio, so a few file and folder names still say so.

## Build it yourself

Node.js 24, Rust 1.98 and the Tauri prerequisites for your system.

```sh
npm ci
npm run build:node-runtime
npm run tauri dev
```

[Getting started](docs/START_HERE.md) · [Phone](docs/PHONE_SETUP.md) · [Command line](tools/agbrio-control/README.md) · [Claude Code plugin](tools/starling-plugin/README.md) · [Report a problem](https://github.com/geoffrey1111/starling-agents/issues/new/choose)

[MIT](LICENSE). Third-party notices are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). App names and marks belong to their owners; Starling is not affiliated with them.
