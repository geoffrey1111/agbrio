# Chain autosync and per-turn manager reports

The one-shot autosync adapter recognizes bracketed item IDs, active IDs next to
Chinese text, and task-directory `_8hex` suffixes. A real registered ID with that
suffix keeps its identity. First-line IDs take precedence; among multiple owned
mentions only a unique doing item wins. Without an ID, only a unique doing item
or a sole pending item is eligible; blocked/upstream/window items are not inferred.
Unknown explicit t-/a-/n-/s- IDs never fall back to an unrelated task.

RUNNING without any doing item and NO_ITEM are SKIPPED, without writes. Ambiguous
completion ownership and CLI errors remain PM_REQUIRED; actual failures remain
visible. This does not silently claim work on behalf of an executor. The workbench
independently compares real native activity with task accounting: a genuine
running-without-doing warning remains valid. PM_REQUIRED does not itself emit a
workbench error or send a management message.

Every new exact Codex `turn/completed` notification for an enabled, subscribed
management source is journalled under (thread, generation, turn), before consulting
the latest-turn snapshot. The existing observer drains at most four queued events
per source per pass. It reads only the exact turn's public final_answer, then
atomically records its classification, enqueues existing metadata-only notices,
and consumes the event. A subsequent round, duplicate event or Host restart cannot
replace that identity. No new worker, timer, model call or history scan is added.

Existing IMPORTANT/OFF rules, current routes/generation/root checks, notice
identities and UNKNOWN delivery fences remain authoritative. Commentary never
classifies a report. The source body is neither forwarded nor stored in the event
journal. Events pre-dating a new subscription are not replayed to it. Historical
missing reports are not backfilled. Goal/question processing keeps its existing
contract and is not driven by this management-only completion queue.

Final-result reads retry at most three times using the existing observer, with
five seconds between attempts. Once a turn is journalled, the compatibility
latest-turn snapshot path cannot bypass that budget. Failure remains durable as FAILED, with a bounded
reason and exact identity. Shared diagnostics expose only `codexReportEvents` counts. Owner local CLI
`Diagnostics` additionally exposes the most recent 16 failures with exact native
identities; these details do not enter the delegated diagnostics surface. Duplicate notifications
never reset attempts or re-arm an uncertain send. Event-capture storage failure
also emits REPORT_EVENT_CAPTURE_FAILED to stderr; this is not a durable database
receipt when the store itself is unavailable.
