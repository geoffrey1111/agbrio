Current physical evidence (0.2.5 / 8, iOS 27.2.1): USB screenshot/touch/typing,
three cover updates, retained pairing, exact app restart, search focus/results,
Settings entry, quota dates, collapsed/expanded categories and quick navigation
were checked. See [DEVICE_VALIDATION.md](DEVICE_VALIDATION.md). This supersedes
the blanket pending statement in the historical 0.2.0 inventory below only for
those named checks. Full feature parity, mutation flows and UI acceptance remain
open; the owner requested the Settings grouping after the first real-device loop.

Owner correction: 0.2.0 was rejected on the physical phone for changed layout,
missing information and interactions. The implementation inventory below did
not establish feature parity. Current restoration and acceptance boundaries are
recorded in [PWA_FIDELITY.md](PWA_FIDELITY.md) for 0.2.1.

# UIKit implementation and validation — 0.2.0 preview

The native entry point is `AGNativeRoot()`, not `/mobile`. All rows below have
native implementation. **Physical-device acceptance is pending for every row**;
compilation and fixture evidence cannot sign their real iPhone behavior.

| Surface | Native implementation |
|---|---|
| App navigation | UITabBarController, UINavigationController, native Back; one system safe area |
| Conversations | UITableView, UISearchController, segmented filters, current watched identities, Bridge entries |
| Chat | Public messages, native Markdown text, progress/status, history pagination and reading-position retention |
| Composer | UITextView, local draft/attachment references, native file/photo/camera selection |
| Sending | Existing SEND/QUEUE/STEER rules, exact generation/turn, durable attempt ID, original receipt-only recovery |
| Delivery | Native receipt list, cancellation of queued messages; UNKNOWN is not silently cleared |
| Questions | Native Codex choices/free text/secret input and Claude answer/one-time permission forms |
| Tasks | Native child history, pending child questions, child-result notifications and goal pause/resume receipts |
| Creation | Current provider/model discovery; AGY default Orchestrator and explicit model choice; durable creation receipt |
| Files | Native selectable text/link stack, nested document scope, Quick Look and share sheets |
| Management | Native zones, manager appointment, membership add/move/remove, reporting and autoContinue controls |
| Patrol | Native scope/receiver selection, CAS revision, enable/disable/interval/quiet time and status |
| Quota | Existing Codex/Claude/AGY snapshots, low-frequency cache reads |
| Boards | Native shelf/navigation; existing arbitrary HTML content uses an opaque sandbox |
| Bridge | Native bindings, reply reading, transfer editing/attachments, approval/hash and one send, lifecycle forms |
| Settings | Native connection/pairing, notifications/email, MCP grants, runtime/cache status and recycle restoration |
| Language | System default, Simplified/Traditional Chinese and English; app-owned fixed copy only; relaunch to apply |

## Evidence and limits

- Windows clang/ld64.lld compiles the full arm64 iPhoneOS app locally. Package
  inspection verifies its native executable, system-only frameworks, code-page
  signature and unchanged bundle identity. The package still needs owner signing.
- The document-host tests reject foreign-frame messages, unlisted resources,
  arbitrary review routes and duplicate requests, and bound asset concurrency.
- Ego Lite rendered the actual shared BoardShell/BoardHost, exercised a document
  control and displayed its manifest-provided image. This validates the document
  path in Chromium, **not** UIKit/WebKit layout or iPhone performance.
- No test messages were sent into real native conversations; Host was not
  restarted or reconfigured for this iPhone build. No source was uploaded.
- Native APNs and fixed-frequency background execution are not provided. Keep
  the PWA for existing system notifications. iOS schedules background runtime;
  this client currently performs foreground reads only.
- A full per-function physical acceptance is still open; do not advertise full
  PWA parity as accepted. Changing language takes effect after app relaunch;
  original conversation/file content and names are not translated.
- The existing product record uses the legacy Impeccable schema. Optional `init`
  can migrate that record separately; it does not block this implementation.

Knowledge receipt: Level 1, experimental METHOD-VALIDATION-004 informed final
entry/lifecycle checks. No Candidate: the applicable method already exists;
this implementation and its unaccepted device behavior are project-specific.
