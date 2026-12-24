# Free hosted connection

Starling hosted connections are free. There are no activation codes, trial periods,
renewals or subscription expiry checks. Local and self-hosted usage remain free.

`POST /v1/connect` with a generated per-installation `deviceKey` allocates or
reuses one isolated HTTPS tenant address. It returns a device-scoped host token,
never the operator secret. Legacy redeem/trial routes are free-connect aliases.
Existing non-revoked leases retain their address/token and become free on access.
Revocation, phone pairing, MCP OAuth/grants, tenant isolation and bounded relay
traffic remain enforced. The free service does not grant access to AI providers.

Deploy `worker.mjs` with the existing control custom domain and zone settings.
`CONTROL_HOST` accepts a comma-separated list; keep every address an installed build uses.
Keep `ADMIN_TOKEN` secret unchanged: it derives existing device tokens. Never
reuse the owner's private tunnel for other users or put account tokens in builds.
The desktop build sets `AGBRIO_HOSTED_CONTROL_ORIGIN` to the deployed control URL.

Address capacity uses the existing prepared HTTPS address pool. Register each
exact `ag-<32 hex>.<zone>` hostname with this Worker, POST `/admin/free/prepare`
and `/admin/free/ready` with `{tenantIds:[...]}` using operator Bearer auth, and
verify HTTPS readiness before marking it ready. Alternatively set deployment-owned `FREE_READY_TENANTS` to a comma-separated
list of HTTPS-verified unused tenant IDs; these are seeded on first allocation.
The historical trial pool is
compatible; used addresses never get reassigned. `/admin/status` returns pool
availability and `/admin/free/revoke` revokes an exact tenant for security.
Fresh allocation has daily abuse limits (`FREE_DAILY_LIMIT`, default 100;
`FREE_IP_DAILY_LIMIT`, default 10). Existing devices are not subject to allocation
limits. Exhaustion returns a temporary capacity error, never a payment prompt.

The relay stores routing/authentication metadata, not transcripts. Bodies are
transient and bounded (16 MiB, 12 in-flight requests per tenant). No new desktop
resident process is added: the existing single outbound connector is reused.
No expiry timer runs for free leases. Pairing and self-hosted settings survive.
Cloudflare/operator can observe relay traffic; this is not end-to-end encryption.

Deployment status must be checked independently from a successful desktop build.
