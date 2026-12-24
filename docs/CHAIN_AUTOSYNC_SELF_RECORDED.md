# Self-recorded terminal chain tasks

RESULT_READY may return SKIPPED / ALREADY_RECORDED without a chain write when
all explicit first-line IDs have evidence of review/done by this exact native
thread after this turn's observed START and no later than its END observation.
With no first-line ID, only one distinct explicit ID in the entire answer may
use this check. Missing START, ambiguous IDs, other actors, missing timestamps,
nonterminal states and incomplete/corrupt files retain the ordinary decision.
The observed START is a conservative upper bound on actual native start; chain
minute timestamps must be strictly later, so same-minute uncertainty stays visible.

Read-only proof uses current chain.json/ops.json state and the last item write in
at most the last 2 MiB of log.jsonl. Only the chain CLI's exact tool cleanup row
(by=工具, freeResult, the fixed cleanup prefix and no state/owner fields) can be
skipped, then the preceding named terminal state write must qualify. Arbitrary
unattributed PM notes cannot be skipped. Absent evidence never marks a task complete.
Native FAILED and SUPERSEDED/UNKNOWN/write-uncertainty fences are unchanged.
