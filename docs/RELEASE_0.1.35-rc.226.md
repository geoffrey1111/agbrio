# Agbrio 0.1.35-rc.226

This Windows release repairs queue delivery after network failures and adds a
short, platform-neutral web AI setup guide to the existing MCP & CLI dialog.
Hosted access remains free; pairing, OAuth grants and tenant isolation remain.

## Changes

- Explicitly optional questions no longer block accepted FIFO messages. Blocking
  approvals and unknown delivery receipts keep their existing protection.
- A confirmed failed native turn can release its accepted queue after reconnect,
  including when no terminal event is replayed. Active retrying turns stay busy.
- Local CLI can answer an exact question using its native keys, or dismiss an
  explicitly nonblocking card without pretending to send an answer.
- Idle local SEND can obtain the current turn anchor. A never-attempted MCP
  read failure can use an immediate idle local fallback; explicit QUEUE remains
  available. A prior prepare/execute attempt must reconcile its original receipt.
- Local manager delivery notices use the existing authenticated TASK route,
  stable request identity and readable receipts instead of relying on remote MCP.
- CLI stdout uses UTF-8. Verified native state changes refresh management views
  immediately rather than retaining an obsolete INTERRUPTED snapshot.
- Includes the bounded dead-tunnel recovery from rc.224/225. Only a confirmed
  zero-connection tunnel with a healthy local Host and public 1033 can reconnect;
  cooldown and attempt limits remain. There is no new daemon or history poller.
- Web AI setup is a single generic three-step guide with the actual MCP URL and
  its copy button, using the existing dialog, cards, controls and design tokens.

## Validation and limits

51 focused Rust tests, 63 UI tests, TypeScript and local CLI question/encoding
contracts passed. Desktop and narrow-screen views were inspected in the browser.
The signed installer and bundled native bytes are verified separately before
publication. No production business messages are used as tests.

A successful tunnel reconnect does not establish why its edge connections were
lost. Remote availability cannot guarantee a third-party web AI supports every
MCP media type. A local notice being accepted is not proof of delivery: inspect
its receipt. New owner commands require this Host version to be installed.

Updating the Host can interrupt in-flight conversations. The direct local updater
does not wait for idle, retain backups or automatically replay tasks. The manager
chooses when to run it. Existing UNKNOWN/SENDING entries are not blindly retried.
