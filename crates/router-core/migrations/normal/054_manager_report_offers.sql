-- A plugin OFFER is metadata, never evidence of a native prompt or a CLAIM.
ALTER TABLE claude_codex_notices ADD COLUMN offer_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE claude_codex_notices ADD COLUMN last_offer_at INTEGER;
UPDATE claude_codex_notices SET offer_count=1,last_offer_at=offered_at
 WHERE offered_at IS NOT NULL AND status IN ('READY','BACKLOG')
 AND subscription_id IN (SELECT subscription_id FROM management_report_routes);
