# Working on Starling Agents

Read [README.md](README.md) and [docs/BUILD.md](docs/BUILD.md) first. Windows is the main platform; Mac is a beta that has not been checked on a physical Mac.

- Never stop a user's running agent apps, start a second Codex Desktop, or touch their data and paired devices.
- Address conversations by their exact native ID. Titles and screenshots are for people, not for routing.
- Keep provider details inside their adapters. The core does not know about desktop windows, HTML or HTTP.
- A send that failed or is unclear is UNKNOWN. Read the original receipt; do not send again and do not make a new request ID.
- The phone listener stays on loopback. Public addresses keep the exact Host and Origin checks and paired-device sign-in.
- Agents cannot appoint themselves, widen their own access, or approve their own work.
- Never commit credentials, keys, conversations, profiles or attachments.
- Test what you changed, and say what you did not test. A browser check is not a phone check.
- Database changes need a new migration. Never edit one that has shipped.
- Text in the interface goes through `src/i18n`, in Simplified Chinese, Traditional Chinese and English.
