<div align="center">

<img src="public/assets/brand/app-192-v1.png" width="84" height="84" alt="Agbrio" />

# Agbrio

**Don't just run AI threads. Run an AI organization.**

An AI-native multi-agent orchestration bus + mobile supervisor.<br/>
Group native **Codex**, **Claude Code**, **Antigravity**, and **Pi** sessions into **Management Zones**, bridge **Web AI (Gemini / ChatGPT / Claude)** to local agents via chat-scoped MCP, enforce an **audited handoff state machine**, and approve deliverables from your phone PWA—without abandoning your native clients.

[![Download](https://img.shields.io/github/v/release/geoffrey1111/agbrio?label=release&color=black)](https://github.com/geoffrey1111/agbrio/releases/latest)
[![Build](https://img.shields.io/github/actions/workflows/windows-alpha.yml/badge.svg?branch=main)](https://github.com/geoffrey1111/agbrio/actions/workflows/windows-alpha.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows-x64-0078D4)](https://github.com/geoffrey1111/agbrio/releases/latest)
[![macOS Apple Silicon beta](https://img.shields.io/badge/macOS-Apple_Silicon_beta-orange)](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync)

**[Try Live Interactive Sandbox](https://agbrio-sandbox.pages.dev)** · **[Windows Download](https://github.com/geoffrey1111/agbrio/releases/latest)** · **[macOS Beta (Apple Silicon)](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync)** · **[Architecture Deep-Dive](https://dev.to/agbrio/t3-code-has-90k-stars-why-i-still-built-open-source-agbrio-1jba)** · **[Walkthrough Video](https://youtu.be/TSdZeF_QVuE)**

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

</div>

<br/>

<div align="center">
  <a href="https://agbrio-sandbox.pages.dev">
    <img src="docs/assets/showcase/showcase-hero.png" width="100%" alt="Agbrio Live Interactive Sandbox" />
  </a>
  <br/>
  <sub><i>Click the preview above to explore the live interactive web sandbox (Desktop & Mobile PWA, 3 industry scenarios, zero install).</i></sub>
</div>

<br/>

## Visual Tour

<table>
  <tr>
    <td width="33%" valign="top">
      <strong>1. Management Zones (8/8 Map)</strong><br/>
      <sub>Organize Manager &amp; Executor sessions with noise-filtered upward reporting (<code>ALL</code> / <code>IMPORTANT</code> / <code>OFF</code>).</sub>
      <br/><br/>
      <img src="docs/assets/showcase/showcase-constellation.png" alt="Management Zones Constellation Map" />
    </td>
    <td width="33%" valign="top">
      <strong>2. Business Decision Gates</strong><br/>
      <sub>Escalate only real architecture forks and owner sign-offs instead of low-level tool permissions.</sub>
      <br/><br/>
      <img src="docs/assets/showcase/showcase-decision.png" alt="Business Decision Gate" />
    </td>
    <td width="33%" valign="top">
      <strong>3. Phone &amp; Desktop Review Boards</strong><br/>
      <sub>Publish HTML deliverables &amp; structured sign-off checklists directly to your paired phone PWA.</sub>
      <br/><br/>
      <img src="docs/assets/showcase/showcase-board.png" alt="Review Board" />
    </td>
  </tr>
</table>

> **Mac public beta:** Apple Silicon only; not yet validated on a real Mac. See [Mac Beta limits](#mac-beta).

---

## How Agbrio Fits In

Unified multi-agent shells (such as **T3 Code**, **Conductor**, **Paradev**, and **Claude Squad**) make running multiple local coding threads much smoother. Once you scale past **5+ daily agents**—or want **Web AI**, **non-code deliverables**, and **strict handoff verification** in the loop—you need an organization layer on top of your existing clients.

**Agbrio complements native coding tools as an auditable AI organization bus:**

| Dimension | **Agbrio** | **Unified Thread Shells (e.g. T3 Code)** | **Workspace IDEs (Conductor / Paradev)** | **CLI Multiplexers (Claude Squad / Paseo)** |
| :--- | :--- | :--- | :--- | :--- |
| **Core Metaphor** | **AI org routing bus + phone supervisor** | Unified chat shell + mobile remote | Parallel workspace IDE | Terminal multiplexer / daemon |
| **Hierarchy** | **Native Manager / Executor Zones** | Flat threads | Flat workspaces (by branch) | Flat session list |
| **Native Clients** | **Keeps native clients** + bridges web AI | Replaces frontend (wraps CLI/ACP) | Replaces frontend | Wraps terminal process |
| **Web AI → Local** | **Built-in** (Web Gemini/ChatGPT/Claude → Local MCP) | Local CLI centric | Local CLI centric | None |
| **Handoff Reliability** | **State machine + `payloadHash` + `UNKNOWN` recovery** | Standard send | Standard send | Standard send |
| **Non-Code Review** | **Phone Review Boards + Office/Image parsing** | Git Worktree / Diff / PR | Git Worktree / PR | Plain text / terminal |
| **Stack & OS** | **Rust + Tauri + PWA (MIT, Windows first-class)** | Electron + Web + Mobile (MIT) | Conductor Mac-only closed; Paradev OSS | TUI / lightweight client |

---

## 8 Core Architectural Differentiators

1. **Organization-Grade Management Zones** — Group sessions into **Manager** + **Executor** zones with `ALL` / `IMPORTANT` / `OFF` report routing, automatic escalation on blockers, `AutoContinue` chains, and patrol monitoring.
2. **Non-Invasive Native Mounting + Web AI → Local MCP** — Keep using Codex, Claude Code, Antigravity, and Pi natively while letting Web Gemini / ChatGPT / Claude inspect local progress and dispatch local work via MCP—zero copy-pasting.
3. **Production Handoff State Machine (`UNKNOWN` Recovery)** — Every cross-agent handoff runs `prepare → review / decision → execute → receipt` with `payloadHash` integrity, `WAIT_FOR_IDLE_NEVER_STEER` protection, a withdrawable 32-item FIFO queue, and evidence-checked `RECOVER_UNKNOWN_CHAT` (never blind-resending).
4. **Business-Level Decision Gates** — Beyond bash/file permission prompts: block risky handoffs on architectural forks via `request_decision` until the human owner records an explicit answer.
5. **Phone & Desktop Review Boards** — Publish local HTML deliverables, charts, and review checklists to your paired phone PWA with zero domain/tunnel setup; structured annotations flow straight back to your AI via `agbrio_read_board`.
6. **Chat-Scoped Read-Only File Sandbox** — Remote MCP exposes zero shell access and zero arbitrary disk scans—only files explicitly referenced in public threads or linked Markdown manifests, with built-in raster image resizing and Office OpenXML (`DOCX`/`XLSX`/`PPTX`) parsing.
7. **Lightweight Rust + Tauri + Zero-Install PWA + Windows First-Class** — Native Rust core (`crates/router-core`), Windows named-pipe CLI (`control.ps1`), UAC/directory ceiling controls, and QR-paired mobile PWA.
8. **Auditable Daily Receipt Ledger** — Persistent ledger (`agbrio_read_report`) distinguishing `APPLIED`, native delivery proof (`nativeMessageId`), and completion.

```mermaid
flowchart TD
  U["You · Direction & Key Decisions (Desktop / Phone PWA)"] <--> M["Manager · Antigravity / Claude Code / Codex"]
  W["Web AI (Gemini / ChatGPT / Claude via MCP)"] --> M
  M <--> A["Executor · Codex (Code & Tests)"]
  M <--> B["Executor · Claude Code (Review & QA)"]
  M <--> C["Executor · Pi / Antigravity (Docs & Ops)"]
```

---

## Get started

1. Try the **[Live Interactive Web Sandbox](https://agbrio-sandbox.pages.dev)** in your browser first (Desktop & Mobile PWA views).
2. Download and open the **[Windows app](https://github.com/geoffrey1111/agbrio/releases/latest)** (or **[macOS Apple Silicon beta](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync)**). Choose Codex, Claude Code, Antigravity, or Pi.
3. Follow the first-run guide to connect your agents, authorize access, and pair your phone.

Keep your computer and Agbrio online. Enable notifications on the receiving device.

[Try Web Sandbox](https://agbrio-sandbox.pages.dev) · [Download](https://github.com/geoffrey1111/agbrio/releases/latest) · [Setup guide](docs/START_HERE.md)

<sub>Screenshots show the live web sandbox interface with sanitized example data.</sub>

---

## Mac Beta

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
