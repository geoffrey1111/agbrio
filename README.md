<div align="center">

<img src="public/assets/brand/app-192-v1.png" width="84" height="84" alt="Agbrio" />

# Agbrio

**An AI-Native, Agent-Friendly Multi-Agent Orchestration Bus & Mobile Supervisor**

*Don't just run parallel threads—run an organized AI team.*<br/>
Keep your native **Codex**, **Claude Code**, **Antigravity**, and **Pi** clients. Add **Management Zones**, **MCP & CLI**, **audited handoffs**, and **phone Review Boards**.

[![Release](https://img.shields.io/github/v/release/geoffrey1111/agbrio?label=release&color=111111)](https://github.com/geoffrey1111/agbrio/releases/latest)
[![Build](https://img.shields.io/github/actions/workflows/windows-alpha.yml/badge.svg?branch=main)](https://github.com/geoffrey1111/agbrio/actions/workflows/windows-alpha.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows-x64-0078D4)](https://github.com/geoffrey1111/agbrio/releases/latest)
[![macOS Apple Silicon beta](https://img.shields.io/badge/macOS-Apple_Silicon_beta-orange)](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync)

**[Try Live Interactive Sandbox](https://agbrio-sandbox.pages.dev)** &nbsp;·&nbsp; **[Download Windows](https://github.com/geoffrey1111/agbrio/releases/latest)** &nbsp;·&nbsp; **[macOS Beta](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync)** &nbsp;·&nbsp; **[Walkthrough Video](https://youtu.be/TSdZeF_QVuE)**

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

</div>

<br/>

<div align="center">
  <a href="https://agbrio-sandbox.pages.dev">
    <img src="docs/assets/showcase/desktop-hero-workbench.png" width="96%" alt="Agbrio Desktop Workbench & Decision Gate" />
  </a>
  <br/>
  <sub><i>Agbrio Desktop: Multi-agent sub-thread trees, live progress, and inline <b>Business Decision Gates</b>. <a href="https://agbrio-sandbox.pages.dev">Click to try the live sandbox →</a></i></sub>
</div>

---

## Why AI-Native & Agent-Friendly?

Most multi-agent tools replace your terminal with a unified chat wrapper and expect **humans** to micromanage 10 parallel threads. **Agbrio is built for both humans and agents:**

- **Agents keep their native superpowers** — Zero forced migration; mount existing Codex, Claude Code, Antigravity, and Pi sessions directly.
- **Agents talk to agents safely** — Built-in **MCP & CLI**, `prepare → decision → execute → receipt` state machine, `payloadHash` checks, and `WAIT_FOR_IDLE_NEVER_STEER` protection so turns are never interrupted mid-thought.
- **Humans only step in when it matters** — Escalate blockers, architectural forks, and final deliverable sign-offs to your desktop or paired phone PWA.

---

## Product Tour

<table>
  <tr>
    <td width="54%" valign="middle">
      <img src="docs/assets/showcase/desktop-constellation-map.png" width="100%" alt="Management Zones 8/8 Constellation Map" />
    </td>
    <td width="46%" valign="middle">
      <h3>1. Management Zones &amp; Constellation Map</h3>
      <p>Organize agents into <b>Manager</b> and <b>Executor</b> zones instead of drowning in flat thread lists.</p>
      <ul>
        <li><b>Signal-filtered reporting</b>: Route <code>ALL</code>, <code>IMPORTANT</code>, or <code>OFF</code> updates upward—only blockers &amp; sign-offs surface.</li>
        <li><b>Automated pipelines</b>: Built-in <code>AutoContinue</code> chains, <code>PATROL</code> sweeps, and cross-zone escalation.</li>
        <li><b>Live constellation view</b>: See all 8+ active executors, sub-threads, and manager health at a glance.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="46%" valign="middle">
      <h3>2. Built-in MCP &amp; CLI (Web AI → Local Agents)</h3>
      <p>Bridge <b>Web Gemini, ChatGPT, and Claude</b> directly to local agents—zero copy-pasting.</p>
      <ul>
        <li><b>One-click MCP setup</b>: Streamable HTTP + OAuth URL ready for both web AI and local CLI clients.</li>
        <li><b>Chat-scoped read-only sandbox</b>: Remote AI reads only files referenced in public threads (including images &amp; Office OpenXML)—zero shell exposure.</li>
        <li><b>Native Windows CLI</b>: Automate dispatch, capability checks, and receipts via PowerShell (<code>control.ps1</code>).</li>
      </ul>
    </td>
    <td width="54%" valign="middle">
      <img src="docs/assets/showcase/desktop-mcp-cli.png" width="100%" alt="Agbrio MCP & CLI" />
    </td>
  </tr>
  <tr>
    <td width="54%" valign="middle">
      <img src="docs/assets/showcase/desktop-bridge-handoff.png" width="100%" alt="Audited Bridge Handoffs" />
    </td>
    <td width="46%" valign="middle">
      <h3>3. Audited Handoff State Machine</h3>
      <p>Eliminate lost messages, duplicate runs, and blind retries across agent boundaries.</p>
      <ul>
        <li><b>4-step verified flow</b>: <code>prepare → review / decision → execute → receipt</code> with <code>payloadHash</code> integrity.</li>
        <li><b><code>UNKNOWN</code> evidence recovery</b>: Inspects local disk evidence before deciding whether to replace a timed-out send.</li>
        <li><b>Withdrawable 32-item FIFO queue</b> &amp; daily auditable receipt ledger (<code>agbrio_read_report</code>).</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="46%" valign="middle">
      <h3>4. Phone &amp; Desktop Review Boards</h3>
      <p>Go beyond code diffs—approve specs, UI renders, charts, and media deliverables from anywhere.</p>
      <ul>
        <li><b>Instant HTML publishing</b>: Stage local boards straight to your paired phone PWA—no domain or tunnel needed.</li>
        <li><b>Structured feedback loop</b>: Approve, reject, or annotate items; results flow back to your AI via <code>agbrio_read_board</code>.</li>
      </ul>
    </td>
    <td width="54%" valign="middle">
      <img src="docs/assets/showcase/desktop-board-review.png" width="100%" alt="Review Boards" />
    </td>
  </tr>
</table>

<br/>

<table>
  <tr>
    <td width="32%" align="center" valign="middle">
      <img src="docs/assets/showcase/mobile-pwa-todo.png" width="230" alt="Zero-Install Mobile PWA" />
    </td>
    <td width="68%" valign="middle">
      <h3>5. Zero-Install Mobile PWA Supervisor</h3>
      <p>Pair your phone in seconds via QR code—no App Store install required. Built on lightweight <b>Rust + Tauri</b> with Windows first-class support.</p>
      <ul>
        <li><b>Needs your OK queue</b>: Answer pending Claude Code / Codex decision cards and Bridge handoffs in 2 taps.</li>
        <li><b>Hosted or Self-Hosted</b>: Use the managed relay or deploy your own self-hosted relay.</li>
        <li><b>Try Mobile mode online</b>: Switch to <i>Mobile PWA</i> inside the <a href="https://agbrio-sandbox.pages.dev">Interactive Sandbox</a>.</li>
      </ul>
    </td>
  </tr>
</table>

---

## Ecosystem Fit

Agbrio complements parallel coding shells (like **T3 Code**, **Conductor**, **Paradev**, and **Claude Squad**) when you scale past **5+ daily agents** or add **Web AI**, **non-code deliverables**, and **strict handoff verification**:

| Dimension | **Agbrio** | **Unified Thread Shells (e.g. T3 Code)** | **Workspace IDEs / CLI Multiplexers** |
| :--- | :--- | :--- | :--- |
| **Role** | **AI-native org bus + phone supervisor** | Unified multi-thread chat shell | Parallel branch IDE / TUI |
| **Hierarchy** | **Manager / Executor Zones** | Flat threads | Flat workspaces / sessions |
| **Native Clients** | **Preserved** + Web AI → Local MCP | Replaces frontend (wraps CLI/ACP) | Replaces frontend / wraps terminal |
| **Handoff Safety** | **State machine + `payloadHash` + `UNKNOWN` recovery** | Standard send | Standard send |
| **Deliverables** | **HTML Review Boards + Image/Office parsing** | Git Diff / PR | Git Diff / Terminal |
| **Stack & OS** | **Rust + Tauri + PWA (MIT, Windows first-class)** | Electron + Web + Mobile (MIT) | macOS closed / TUI |

---

## Architecture & Quick Start

```mermaid
flowchart LR
  U["You (Desktop / Phone PWA)"] <--> M["Manager Agent (Antigravity / Claude Code / Codex)"]
  W["Web AI (Gemini / ChatGPT / Claude via MCP)"] --> M
  M <--> E1["Executor · Codex"]
  M <--> E2["Executor · Claude Code"]
  M <--> E3["Executor · Pi / Antigravity"]
```

1. **Explore first**: Open the **[Live Interactive Web Sandbox](https://agbrio-sandbox.pages.dev)** (Desktop & Mobile PWA views, 3 industry scenarios).
2. **Install**: Download the **[Windows release](https://github.com/geoffrey1111/agbrio/releases/latest)** (or **[macOS Apple Silicon beta](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync)**).
3. **Connect & Pair**: Follow the first-run guide ([Setup Guide](docs/START_HERE.md)) to mount your agents, enable MCP/CLI, and scan to pair your phone.

---

<details>
<summary><b>Mac Public Beta (Apple Silicon ARM64) — Setup &amp; Known Limits</b></summary>

<br/>

This beta includes the management areas, constellation view and first-run flow from Windows rc.122. Mac still excludes Pi, shared Codex and in-app updates. First-run skips shared Codex on Mac; Claude MCP uses manual setup in the original Code conversation.

**Mac public beta — Apple Silicon (ARM64) only. Not formal macOS support. External testers have not yet validated it on their own Macs; problems may exist.** Intel Macs are unsupported. macOS 13.5 is the declared minimum, not a verified OS/model matrix. GitHub Mac CI is engineering evidence, not user UAT or Windows feature parity. General feature descriptions above primarily describe Windows; these beta limits govern Mac.

[Mac beta Release](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync) · [DMG](https://github.com/geoffrey1111/agbrio/releases/download/macos-beta-2026-11-05-rc122-sync/Agbrio_0.1.0_aarch64.dmg) · [SHA-256](https://github.com/geoffrey1111/agbrio/releases/download/macos-beta-2026-11-05-rc122-sync/SHA256SUMS.txt) · [Report a problem](https://github.com/geoffrey1111/agbrio/issues/new)

### First open and personal approvals

This is an unsigned test distribution in Apple's identified-developer sense: **ad-hoc signature only, no Developer ID signature or notarization**.

1. Download the DMG and `SHA256SUMS.txt` from this Release. Compare the full DMG SHA-256 using macOS `shasum -a 256` before opening.
2. Copy `Agbrio.app` from the DMG to Applications or your own `~/Applications`, eject the DMG, and try opening the copied app in Finder.
3. If blocked and you trust this download, use **System Settings → Privacy & Security → Open Anyway**, then confirm **Open** yourself. [Apple instructions](https://support.apple.com/en-us/102445). Stop on malware alerts or checksum mismatch.
4. First launch, notification, selected-file and login-item permissions must be handled by you. Your Codex/agent must not approve security prompts. Agbrio does not automatically remove quarantine or change system trust.

Email passwords and MCP Events keys use your current-user Keychain. Ad-hoc upgrades may prompt again: only if you trust this build, choose **Allow / Always Allow** yourself. Refusal/incomplete prompts can leave those features unavailable. No Keychain ACL migration. Real accounts, system prompts, phone end-to-end use and long-term operation remain unverified.

### Unavailable in this beta

- **Pi:** no Mac entry, tasks or bundled `pi-adapter` resources.
- **Shared Codex:** production prepare/activate/close is unsupported. Internal app-server fixtures do not prove actual Codex Desktop compatibility. Other CLI/account integrations also need testing with your own installation/account. No OpenAI installer, SDK or profile is bundled or redistributed.
- **In-app updates:** unavailable. Manually download each new Mac version, verify its checksum, quit Agbrio normally, then replace the app. Preserve application data, pairing and history; do not copy Windows credentials/profiles. Mac is not added to the updater manifest.
- **Hosted phone connection, trial and activation codes:** enabled in this beta. Isolated Mac CI uses an unchanged test-service Worker, real TLS/WSS, the bundled Node connector and a browser to verify redemption, trial activation, renewal, pairing and message round-trip with a synthetic provider. Trials use only a scoped hash of IOPlatformUUID for eligibility; the raw UUID is not saved or sent, and a failed read reports an error rather than using a random replacement. Real service accounts/entitlements, a physical Mac and a real phone remain unverified. Codes are for hosted connectivity, not Codex/Claude subscriptions.

Use only your own Mac/accounts. At [Issues](https://github.com/geoffrey1111/agbrio/issues/new), include chip/model, macOS, Release tag, reproduction steps and relevant screenshots/logs. First redact personal paths, accounts, keys/tokens and conversations; never upload credentials, profiles or conversation databases. Windows downloads/updates still use the existing [Windows Latest](https://github.com/geoffrey1111/agbrio/releases/latest).

</details>
