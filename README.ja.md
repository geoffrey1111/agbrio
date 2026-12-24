<div align="center">

<img src="docs/assets/starling/icon.png" width="88" height="88" alt="" />

# Starling Agents

**ひとりでも、エージェントのチームを率いられる。**

Claude Code、Codex、Antigravity、Pi は今までどおり使えます。話しかけるのは 1 つだけ。そのエージェントが Starling を通して他のエージェントに仕事を渡し、結果を確かめ、あなたの判断が必要なことだけを持ち帰ります。

**[Windows 版をダウンロード](https://github.com/geoffrey1111/starling-agents/releases/latest)** &nbsp;·&nbsp; **[ブラウザで試す](https://starling-agents.pages.dev)** &nbsp;·&nbsp; [Mac ベータ](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · **日本語** · [한국어](README.ko.md)

</div>

<a href="https://starling-agents.pages.dev"><img src="docs/assets/starling/en/hero.png" width="100%" alt="管理役のいるエリア" /></a>

<div align="center"><sub>実際の画面、デモ用のデータ。</sub></div>

## Starling を使う理由

- **開くアプリは 1 つ**：メインのエージェントが依頼を受け、分けて、渡して、確かめます。ウィンドウの間でコピーと貼り付けを繰り返す必要はありません。
- **エージェントが本当に使える**：画面でできることは、MCP でもコマンドラインでもできます。書き込みのたびに確認用の控えが返ります。送信済みかもしれないメッセージを勝手に送り直すことはありません。
- **利用枠は仕事に使う**：Starling 自身はモデルを呼び出しません。管理役を起こすのを、作業の区切りごとではなく、納品、質問、行き詰まりのときだけに設定できます。
- **手持ちのエージェントがそのままチームに**：35 種類に対応。Claude Code、Codex、Antigravity、OpenCode、Gemini CLI、Copilot CLI、Cursor CLI、Qwen Code、Kimi Code など、どの会社のものでも同じチームで仕事を受けます。一覧にないものも、ACP に対応していれば名前と起動コマンドを入れるだけで加えられます。
- **軽い**：Rust と Tauri で作り、Windows に入っている WebView を使います。ブラウザを同梱しません。

## できること

<table>
<tr><td width="58%"><img src="docs/assets/starling/en/team.png" width="100%" alt="管理役のいるエリア" /></td><td width="42%" valign="middle"><h3>管理役のいるエリア</h3><p>会話をエリアに入れます。どのアプリで動いていても、エリアごとに管理役 1 つと実行役がいます。誰が作業中で、誰が待っていて、誰が止まっているかが 1 枚の図でわかります。</p></td></tr>
<tr><td width="42%" valign="middle"><h3>エージェントごとに 1 回押すだけ</h3><p>Starling がパソコンにあるエージェントを見つけ、必要なものを公式の配布元から入れて、接続します。各ページはまず使えるかどうかを示し、使えなければボタンを 1 つ出します。</p></td><td width="58%"><img src="docs/assets/starling/en/agents.png" width="100%" alt="エージェントごとに 1 回押すだけ" /></td></tr>
<tr><td width="58%"><img src="docs/assets/starling/en/rules.png" width="100%" alt="協力のルールを内蔵" /></td><td width="42%" valign="middle"><h3>協力のルールを内蔵</h3><p>推測する前に聞く。最初の行に納品か、確認待ちか、行き詰まりかを書く。自分で確かめてから出す。失敗を覚えておく。会話が長くなったら引き継ぎを書き、新しい会話で続ける。実際のプロジェクトでの経験から生まれたもので、不要なものはオフにできます。</p></td></tr>
<tr><td width="42%" valign="middle"><h3>会話、ボード、やること</h3><p>どの会話も読んで返信でき、エージェントが公開したページを見て、自分が決めるべきことだけを決められます。</p></td><td width="58%"><img src="docs/assets/starling/en/chat.png" width="100%" alt="会話、ボード、やること" /></td></tr>
<tr><td width="58%" align="center"><img src="docs/assets/starling/en/phone.png" width="100%" alt="スマートフォンで" /></td><td width="42%" valign="middle"><h3>スマートフォンで</h3><p>コードを読み取ってペアリングすれば、アプリストアなしで使えます。会話を読み、質問に答え、承認し、通知を受け取れます。ホスト型の接続は無料で、自分で中継を立てることもできます。</p></td></tr>
</table>

## はじめかた

1. [インストーラーをダウンロード](https://github.com/geoffrey1111/starling-agents/releases/latest)して開きます。
2. ふだん使うエージェントと、話しかける 1 つを選びます。
3. 接続を押します。足りないものを入れ、Starling へのサインインも自動で済ませます。
4. メインのエージェントに、やりたいことを伝えます。

## 対応アプリ

<img src="docs/assets/starling/works-with.png" width="100%" alt="Claude Code · Codex · Antigravity · Pi · OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi" />

| アプリ | 仕事を渡せる | Starling を使える |
| --- | --- | --- |
| Claude Code · Codex · Antigravity | はい | はい |
| Pi | サブタスクのみ | いいえ |
| OpenCode · Gemini CLI · Copilot CLI · Qwen Code · Kimi Code · CodeBuddy · Grok Build · Cursor CLI · goose · Kiro CLI · Hermes · Factory Droid · Cline · Kilo Code · Junie · Devin CLI · Muse Code · Mistral Vibe · Auggie CLI · Qoder CLI · MiniMax Code · OpenClaw · GitLab Duo CLI · IBM Bob · Poolside · Command Code · Stakpak · Autohand Code · DimCode · Dirac · Kimchi | はい | はい |
| Web 版の Claude、ChatGPT、Gemini | いいえ | はい（MCP アドレスを入力） |

仕事を渡す前に、そのアプリで一度サインインしてください。

## 知っておいてほしいこと

- **プレビュー版です**。バージョンはリリース候補で、頻繁に更新します。
- **Windows**（x64）が主な対応環境です。インストーラーには更新用の署名がありますが、Windows の発行元証明書はないため、SmartScreen が確認を求めることがあります。リリースページの SHA-256 と照らし合わせてください。
- **Mac** は Apple シリコン向けのベータです。GitHub 上でビルドと確認をしただけで、実機では検証していません。Windows 版の一部の機能はありません。[リリースページ](https://github.com/geoffrey1111/starling-agents/releases/tag/macos-beta-2026-12-24-rc289)をご覧ください。
- **データは自分のパソコンに残ります**。会話は元のアプリの中にあります。中継を通るのは、スマートフォン接続をオンにしたときだけです。[セキュリティ](SECURITY.md)
- Starling は以前 Agbrio という名前でした。一部のファイル名とフォルダー名は当時のままです。

## 自分でビルドする

Node.js 24、Rust 1.98、お使いの環境に応じた Tauri の前提ソフトが必要です。

```sh
npm ci
npm run build:node-runtime
npm run tauri dev
```

[はじめに](docs/START_HERE.md) · [スマートフォン](docs/PHONE_SETUP.md) · [コマンドライン](tools/agbrio-control/README.md) · [Claude Code プラグイン](tools/starling-plugin/README.md) · [問題を報告](https://github.com/geoffrey1111/starling-agents/issues/new/choose)

[MIT](LICENSE)。第三者ソフトウェアの表示は [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にあります。各アプリの名称とマークはそれぞれの所有者のもので、Starling は提携していません。
