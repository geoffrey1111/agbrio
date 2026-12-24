# Management areas

Open **Management areas** in the sidebar (or the bottom bar on a phone) to organize separate lines of work.

1. Create an area and select an existing Claude Code, Codex or Antigravity manager.
2. Add its executors, or adopt existing notification subscriptions together. Adoption can merge them into an existing area with the same manager; the dialog shows the target area.
3. Use **Change manager** to hand over an area. Its previous notification subscriptions are retired automatically. Use **Transfer** to move an executor to another area.
4. **Delete area** removes the area and all its assignments in one confirmation, cancelling its notification subscriptions. It preserves original conversations, watch settings and running tasks; uncertain delivery receipts are retained.

Each executor belongs to one area. Tasks keep running and their native IDs, histories and permissions stay in place. An area assignment does not grant extra MCP access.

Claude managers need the application MCP connection and the notification plugin. Configure MCP once for your computer's user account; after adding it, an already-open Code conversation may need its existing tools reconnected or the same conversation reopened.

While a Claude manager is working, fixed task notices can arrive with its next original text tool result. If it is idle, a separate plugin notice is used. A long tool must still finish before the next model step. Native delivery is different from the manager processing the task.

Managers can read the current assignments through `starling_read_app` in its `management` field. New tool lists also support `view: "MANAGEMENT"`. Appointment and transfer remain owner actions in Starling.

Starling synchronizes watched Codex and Claude Code display names at startup and once an hour, independently of history and status checks. A native rename does not require reopening the conversation. If a Codex conversation has no name, Starling can display the first line of its native preview in place of “Untitled”; a preview does not replace a name already shown. This does not rename the original conversation or change its routing.

## Overview

The page opens on every area at once. The star map puts each manager in the middle of its own ring and draws a line to the area it reports to; the card view lists the same members. Filters show all, running, or needs attention. The view choice stays on the device. Select an area name to open that area alone.

Orange always means the owner is needed, green means running. Delivery problems appear as notices that can be folded; a folded notice returns only when the problem returns. A refused operation shows its reason for eight seconds. An operation without a confirmed result is checked again automatically with the same request ID, up to three times, and keeps a manual check button; it is never sent as a new request.

With no area yet, the desktop page offers the guided setup and **New area**. The guided setup lets the owner choose which agents they have, who manages, the working rules and the first members, then creates the area through the same revision-bound operations.

## Live executors

Inside one area, both views show the current manager and only the executors assigned to that manager whose latest available state is running or thinking. The view refreshes every five seconds while visible, and when it regains focus or connectivity.

A finished, idle, waiting or unreadable executor disappears from the view. It comes back automatically when Starling observes its next active turn. The view does not change assignments, notification routes or the native chat, and there is no automatic age-based removal.

For automation, use [the owner-local CLI](../tools/agbrio-control/README.md) for management changes and the grant-scoped MCP management view for delegated reads. The desktop/PWA and CLI share the same management actions and durable receipts.

## AGY manager through the owner CLI

An AGY conversation with owner-authorized local shell access may run these same
current-user commands. Do not substitute a title for a native identity. Read the
current revisions first; retain each request ID and receipt. A lost write response
requires readback, never a new request or a transfer repeated blindly.

```powershell
$control = 'D:/apps/AI Work Router/app-control/control.ps1'
& $control -Command ListManagementZones
# Create a new area. This does not send any task to the manager.
$request = [guid]::NewGuid()
$change = @{ action='CREATE'; name='Effects'; managerId='antigravity:<native UUID>' }
& $control -Command ChangeManagementZone -RequestId $request -ChangeJson ($change | ConvertTo-Json -Compress)
# Read both areas and copy the exact revisions from this response.
& $control -Command ReadManagementZone -ZoneId '<destination zone UUID>'
& $control -Command ReadManagementZone -ZoneId '<source zone UUID>'
$transfer = @{ action='MOVE'; zoneId='<destination zone UUID>'; revision=1;
  fromZoneId='<source zone UUID>'; fromRevision=7;
  threadId='<native executor UUID>'; generation=1 }
& $control -Command ChangeManagementZone -RequestId ([guid]::NewGuid()) -ChangeJson ($transfer | ConvertTo-Json -Compress)
& $control -Command ReadManagementZone -ZoneId '<destination zone UUID>'
# Existing-area handover is also supported, with its current revision.
& $control -Command ReplaceZoneManager -ZoneId '<zone UUID>' -ExpectedRevision 2 -Provider ANTIGRAVITY -SessionId '<native UUID>'
```

Each successful transfer changes both revisions. Re-read before the next move.
Managers cannot also be executors; each executor belongs to only one area.
No example above approves an actual business transfer during software validation.

AGY receives fixed member notices through native ACP. Idle: SEND; busy: durable
QUEUE behind the current turn. A physical admission rechecks the current area,
manager, source generation, fixed content and receipt. UNKNOWN never resends.
Unconfirmed manager notices produce a deduplicated desktop alert and remain in
area notification status. Area members retain normal completion notifications;
`reporting.mode` still controls upward manager reports (IMPORTANT filters normal
success and preserves questions, failures/unknown and `【找总管理】` markers).
Owner-opted patrol may select the AGY manager seat, follows supported handovers,
and retains the original stop/hourly/idle/UNKNOWN protections.
