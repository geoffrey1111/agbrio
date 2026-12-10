# Agbrio

**An AI-native multi-agent orchestration bus + mobile supervisor.**

Group native coding & planning agents into **Management Zones**, bridge **Web AI (Gemini / ChatGPT / Claude)** to local agents via chat-scoped MCP, enforce a **financial-grade handoff state machine**, and approve deliverables from your phone PWA—without abandoning your native clients.

Hosted connections through the author’s server are free, with no activation code or trial expiry. Open Settings → Devices → Free connection, then pair your phone. Self-hosted HTTPS remains available.

**Your agents keep working. Stay in control from your phone.**

[![Download](https://img.shields.io/github/v/release/geoffrey1111/agbrio?label=download)](https://github.com/geoffrey1111/agbrio/releases/latest)
[![Build](https://img.shields.io/github/actions/workflows/windows-alpha.yml/badge.svg?branch=main)](https://github.com/geoffrey1111/agbrio/actions/workflows/windows-alpha.yml)
[![MIT](https://img.shields.io/github/license/geoffrey1111/agbrio)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows-x64-0078D4)](https://github.com/geoffrey1111/agbrio/releases/latest)
[![macOS Apple Silicon beta](https://img.shields.io/badge/macOS-Apple_Silicon_beta_rc.122-orange)](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync)

**[Try Interactive Web Sandbox](https://agbrio-sandbox.pages.dev) · [Windows download](https://github.com/geoffrey1111/agbrio/releases/latest) · [macOS beta download (Apple Silicon)](https://github.com/geoffrey1111/agbrio/releases/tag/macos-beta-2026-11-05-rc122-sync) · [Architecture Deep-Dive (Dev.to)](https://dev.to/agbrio/t3-code-has-90k-stars-why-i-still-built-open-source-agbrio-1jba) · [YouTube C02](https://youtu.be/TSdZeF_QVuE)**

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

> Mac public beta: Apple Silicon only; not yet validated on a real Mac. [Limitations: Mac Beta](#mac-beta).

---

## How Agbrio Fits In

Unified multi-agent shells (such as T3 Code, Conductor, Paradev, and Claude Squad) make running multiple local coding threads much smoother. Once you scale past **5+ daily agents**—or want **Web AI**, **non-code deliverables**, and **strict handoff verification** in the loop—you need an organization layer on top of your existing clients.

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

1. **Organization-Grade Management Zones** — Group sessions into **Manager** and **Executor** roles with signal filtering (`ALL / IMPORTANT / OFF`), `AutoContinue`, `PATROL`, and `PRODUCTION_MONITOR`. Escalates only real blockers and owner decisions.
2. **Keep Native Clients + Bridge Web AI → Local MCP** — Keep using native **Codex**, **Claude Code**, **Antigravity**, **Pi**, or **ChatGPT**. Let web AI inspect chat-referenced files/images and dispatch local agents via MCP with zero copy-paste.
3. **Financial-Grade Handoff State Machine** — Strictly runs `prepare → decision → execute → receipt` with `payloadHash` verification, `UNKNOWN` evidence recovery (never blind-retrying), `WAIT_FOR_IDLE_NEVER_STEER`, and a withdrawable 32-item FIFO queue.
4. **Business Decision Gates (Beyond `Allow Bash`)** — Separates routine tool permissions from high-stakes `request_decision` gates so your phone only pings when an architectural split or blocker actually needs you.
5. **Phone Review Boards for Non-Code Deliverables** — Publish HTML specs, rendered images, or deliverable checklists straight to a paired-device **Review Board** in your mobile PWA—no domain or tunnel required—and route annotations straight back to your AI.
6. **Chat-Scoped Least-Privilege Sandbox** — Remote MCP never exposes a raw shell or arbitrary disk scanning; it reads only files explicitly referenced in public chats/manifests, with built-in **raster image scaling** and **Office OpenXML (DOCX/XLSX/PPTX)** parsing.
7. **Rust + Tauri + Zero-Install Mobile PWA + Windows First-Class** — Lightweight Rust `router-core`, install-free mobile PWA (hosted relay or self-hosted), and native Windows named-pipe CLI support.
8. **Auditable Daily Receipt Ledger** — Paginated delivery & action receipts (`agbrio_read_report`) distinguish `APPLIED` from verified native message IDs so multi-agent runs are fully auditable.

---

Follow Codex, Claude Code, Antigravity, Pi, and ChatGPT conversations, reply with the next instruction, and get notified when something needs you. Pair planning with execution, or let one managing conversation coordinate several executors.

![Desktop conversation overview](docs/assets/en/conversations-current.png)

## Check progress. Reply from wherever you are.

See running work, pending decisions and child-conversation activity at a glance. Open the original conversation to read results, follow up or answer supported questions—without a remote desktop.

<p align="center"><img src="docs/assets/en/mobile-conversations-current.png" width="300" alt="Phone conversation list and activity"> &nbsp; <img src="docs/assets/en/mobile-reply-current.png" width="300" alt="Reply to the original conversation from your phone"></p>

## Choose conversations. Watch or connect them.

Pick existing conversations on your computer. Watch one to stay up to date, or bind a manager and executor as a Bridge. Select the content, check the destination and approve each handoff.

<p align="center"><img src="docs/assets/en/select-conversation-current.png" width="300" alt="Choose a conversation to watch"> &nbsp; <img src="docs/assets/en/review-current.png" width="300" alt="Review content and recipient before sending"></p>

![Choose a planning conversation and executor](docs/assets/en/binding-current.png)

## Let a managing conversation handle the follow-up.

Delegate progress checks, task messages and result summaries across several Codex conversations. Bring decisions back to you when needed. Your managing conversation can be in Claude Code or Codex.

```mermaid
flowchart TD
  U["You · direction and key decisions"] <--> M["Manager · Claude Code / Codex"]
  M <--> A["Codex · interface"]
  M <--> B["Codex · API work"]
  M <--> C["Codex · verification"]
```

Delegated sends target Codex. You can reply to Claude Code yourself from your phone. You keep control of decisions and delegated scope.

## Get started

1. Download and open the Windows app. Choose Codex, Claude Code, or both.
2. Follow the first-run guide to connect your agents, authorize access and pair your phone.
3. Choose a conversation and follow up from your phone. Skip setup whenever you want, or reopen it from Settings.

Keep your computer and Agbrio online. Enable notifications on the receiving device.

[Download](https://github.com/geoffrey1111/agbrio/releases/latest) · [Setup guide](docs/START_HERE.md)

<details>
<summary>A few useful extras</summary>

Read linked documents, images and project boards in place. API / MCP is available when you need a custom integration.

Owners can optionally enable a [Host-local Codex idle patrol](docs/PATROL.md)
through the CLI, with stop markers and durable repeat protection.

</details>

<sub>Screenshots show the current interface with fictional example data.</sub>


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
