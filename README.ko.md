<div align="center">

<img src="docs/assets/starling/icon.png" width="88" height="88" alt="" />

# Starling Agents

**혼자서도 에이전트 팀을 이끌 수 있습니다.**

Claude Code, Codex, Antigravity, Pi는 지금처럼 쓰세요. 말을 거는 상대는 하나면 됩니다. 그 에이전트가 Starling을 통해 다른 에이전트에게 일을 맡기고, 결과를 확인하고, 당신이 정해야 할 것만 가져옵니다.

**[Windows용 다운로드](https://github.com/geoffrey1111/starling-agents/releases/latest)** &nbsp;·&nbsp; **[브라우저에서 써 보기](https://starling-agents.pages.dev)** &nbsp;·&nbsp; [Mac 베타](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · **한국어**

</div>

<a href="https://starling-agents.pages.dev"><img src="docs/assets/starling/en/hero.png" width="100%" alt="관리자가 있는 구역" /></a>

<div align="center"><sub>실제 화면, 데모 데이터.</sub></div>

## Starling을 쓰는 이유

- **앱은 하나만 엽니다**: 메인 에이전트가 요청을 받아 나누고, 맡기고, 확인합니다. 여러 창 사이에서 복사하고 붙여넣을 필요가 없습니다.
- **에이전트가 정말로 쓸 수 있습니다**: 화면에서 할 수 있는 일은 MCP나 명령줄로도 할 수 있고, 쓰기마다 확인할 수 있는 기록이 돌아옵니다. 이미 보냈을지 모르는 메시지를 스스로 다시 보내지 않습니다.
- **사용량은 일하는 데 씁니다**: Starling은 직접 모델을 호출하지 않습니다. 작업 한 차례가 끝날 때마다가 아니라 결과물, 질문, 막힘이 있을 때만 관리자를 깨우도록 설정할 수 있습니다.
- **이미 쓰는 에이전트가 모두 한 팀으로**: 35가지를 지원합니다. Claude Code, Codex, Antigravity, OpenCode, Gemini CLI, Copilot CLI, Cursor CLI, Qwen Code, Kimi Code 등 어느 회사의 것이든 한 팀에서 일을 받습니다. 목록에 없어도 ACP를 지원하면 이름과 시작 명령만 넣어 추가할 수 있습니다.
- **가볍습니다**: Rust와 Tauri로 만들었고, 브라우저를 함께 넣는 대신 Windows에 있는 WebView를 씁니다.

## 무엇이 있나요

<table>
<tr><td width="58%"><img src="docs/assets/starling/en/team.png" width="100%" alt="관리자가 있는 구역" /></td><td width="42%" valign="middle"><h3>관리자가 있는 구역</h3><p>대화를 구역에 넣습니다. 어느 앱에서 돌아가든 구역마다 관리자 하나와 실행 담당이 있습니다. 누가 일하고, 누가 기다리고, 누가 막혔는지 한 장의 지도로 보입니다.</p></td></tr>
<tr><td width="42%" valign="middle"><h3>에이전트마다 한 번만 누르면 됩니다</h3><p>Starling이 컴퓨터에 있는 에이전트를 찾고, 원하는 것을 공식 출처에서 설치해 연결합니다. 각 페이지는 먼저 쓸 수 있는지 알려 주고, 안 되면 버튼 하나를 보여 줍니다.</p></td><td width="58%"><img src="docs/assets/starling/en/agents.png" width="100%" alt="에이전트마다 한 번만 누르면 됩니다" /></td></tr>
<tr><td width="58%"><img src="docs/assets/starling/en/rules.png" width="100%" alt="협업 규칙 내장" /></td><td width="42%" valign="middle"><h3>협업 규칙 내장</h3><p>추측하기 전에 묻기. 첫 줄에 결과물인지, 검토 요청인지, 막힘인지 쓰기. 스스로 확인하고 내기. 실수를 기억하기. 대화가 길어지면 인계를 적고 새 대화에서 이어 가기. 실제 프로젝트에서 에이전트와 일하며 얻은 규칙이고, 필요 없는 것은 끌 수 있습니다.</p></td></tr>
<tr><td width="42%" valign="middle"><h3>대화, 보드, 할 일</h3><p>어떤 대화든 읽고 답하고, 에이전트가 게시한 페이지를 보고, 당신이 정해야 할 몇 가지만 정하면 됩니다.</p></td><td width="58%"><img src="docs/assets/starling/en/chat.png" width="100%" alt="대화, 보드, 할 일" /></td></tr>
<tr><td width="58%" align="center"><img src="docs/assets/starling/en/phone.png" width="100%" alt="휴대폰에서" /></td><td width="42%" valign="middle"><h3>휴대폰에서</h3><p>코드를 스캔해 연결하면 앱 스토어 없이 쓸 수 있습니다. 대화를 읽고, 질문에 답하고, 승인하고, 알림을 받으세요. 호스팅 연결은 무료이며 직접 중계 서버를 운영할 수도 있습니다.</p></td></tr>
</table>

## 시작하기

1. [설치 파일을 다운로드](https://github.com/geoffrey1111/starling-agents/releases/latest)해 엽니다.
2. 평소 쓰는 에이전트와 말을 걸 하나를 고릅니다.
3. 연결을 누릅니다. 없는 것은 설치하고 Starling 로그인도 자동으로 마칩니다.
4. 메인 에이전트에게 원하는 것을 말합니다.

## 지원하는 앱

<img src="docs/assets/starling/works-with.png" width="100%" alt="Claude Code · Codex · Antigravity · Pi · OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi" />

| 앱 | 일을 맡길 수 있음 | Starling을 쓸 수 있음 |
| --- | --- | --- |
| Claude Code · Codex · Antigravity | 예 | 예 |
| Pi | 하위 작업만 | 아니요 |
| OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi | 예 | 예 |
| 웹의 Claude, ChatGPT, Gemini | 아니요 | 예, MCP 주소 입력 |

일을 맡기기 전에 해당 앱에서 한 번 로그인하세요.

## 알아 두세요

- **미리보기 버전입니다.** 버전은 릴리스 후보이고 자주 업데이트됩니다.
- **Windows**(x64)가 주 플랫폼입니다. 설치 파일에는 업데이트 서명이 있지만 Windows 게시자 인증서는 없어서 SmartScreen이 먼저 물을 수 있습니다. 릴리스 페이지의 SHA-256과 비교하세요.
- **Mac**은 Apple 실리콘용 베타입니다. GitHub에서 빌드하고 확인했을 뿐 실제 Mac에서는 검증하지 않았고, Windows의 일부 기능이 없습니다. [릴리스 페이지](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)를 보세요.
- **데이터는 당신의 컴퓨터에 남습니다.** 대화는 원래 앱 안에 있습니다. 휴대폰 연결을 켰을 때만 중계 서버를 거칩니다. [보안](SECURITY.md)
- Starling의 이전 이름은 Agbrio입니다. 일부 파일과 폴더 이름은 그대로입니다.

## 직접 빌드하기

Node.js 24, Rust 1.98, 그리고 시스템에 맞는 Tauri 필수 구성 요소가 필요합니다.

```sh
npm ci
npm run build:node-runtime
npm run tauri dev
```

[시작 안내](docs/START_HERE.md) · [휴대폰](docs/PHONE_SETUP.md) · [명령줄](tools/agbrio-control/README.md) · [Claude Code 플러그인](tools/starling-plugin/README.md) · [문제 신고](https://github.com/geoffrey1111/starling-agents/issues/new/choose)

[MIT](LICENSE). 타사 고지는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 있습니다. 앱 이름과 마크는 각 소유자의 것이며 Starling은 이들과 제휴 관계가 아닙니다.
