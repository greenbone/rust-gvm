# JWT authentication, refresh and logout: gvmd evidence

## Evidence scope

Source inspection on 2026-12-10 pins `greenbone/gvmd` `origin/main` at
[`a393e779f319a951505697cfe20613228c10190d`](https://github.com/greenbone/gvmd/commit/a393e779f319a951505697cfe20613228c10190d).
All gvmd references below refer to that revision, not the local checkout's HEAD.
This is source evidence, **not a live gvmd interoperability qualification**.
The comparison with [python-gvm PR #1417](https://github.com/greenbone/python-gvm/pull/1417)
pins its authenticated remote head at `d826b5529929bb8c1c8c3e8ae96e5ad08033abb5`
(open on 2026-12-10); this does not establish that the PR is merged.

Primary implementation references:

- [GMP dispatch and authentication response](https://github.com/greenbone/gvmd/blob/a393e779f319a951505697cfe20613228c10190d/src/gmp.c):
  pre-auth dispatch at lines 4785–4845, response fields at 21733–21745,
  refresh state restoration at 28842–28848.
- [Refresh handler](https://github.com/greenbone/gvmd/blob/a393e779f319a951505697cfe20613228c10190d/src/gmp_refresh_tokens.c),
  especially `refresh_token_run`.
- [Logout handler](https://github.com/greenbone/gvmd/blob/a393e779f319a951505697cfe20613228c10190d/src/gmp_logout.c),
  especially `logout_start` and `logout_run`.
- [Token management](https://github.com/greenbone/gvmd/blob/a393e779f319a951505697cfe20613228c10190d/src/manage_auth_tokens.c):
  `logout_tokens`, `rotate_tokens`, and `store_refresh_token`.
- [SQL token management](https://github.com/greenbone/gvmd/blob/a393e779f319a951505697cfe20613228c10190d/src/manage_sql_auth_tokens.c):
  `revoke_refresh_token` and `rotate_refresh_token`.
- [Authentication validation](https://github.com/greenbone/gvmd/blob/a393e779f319a951505697cfe20613228c10190d/src/manage_sql.c),
  `authenticate`; [deployment and lifecycle notes](https://github.com/greenbone/gvmd/blob/a393e779f319a951505697cfe20613228c10190d/docs/token-based-authentication.md).
  The latter also contains older proposal language: the implemented handlers,
  not proposed JWT contents or optional request wrappers, define this contract.

## Wire contract and connection state

| Operation | Request | Successful result / state |
| --- | --- | --- |
| Password login | `<authenticate><credentials><username>USER</username><password>PASSWORD</password></credentials></authenticate>` | Authenticates the connection; no token pair requested. |
| Password login with issuance | `<authenticate token="1"><credentials><username>USER</username><password>PASSWORD</password></credentials></authenticate>` | Authenticates and returns an access/refresh pair. |
| Access-token login | `<authenticate><credentials><token>ACCESS</token></credentials></authenticate>` | Requires an unexpired, valid JWT; authenticates the connection. |
| Rotation | `<refresh_token><token>ACCESS</token><refresh_token>REFRESH</refresh_token></refresh_token>` | Returns a replacement pair; preserves the previous connection authentication state. |
| Connection logout | `<logout/>` | Requires an authenticated connection; clears its authentication without revoking refresh tokens. |
| Token-session logout | `<logout token="1"><token>ACCESS</token><refresh_token>REFRESH</refresh_token></logout>` | Revokes that refresh-token session and leaves the connection unauthenticated. |

Token strings are opaque confidential values to the client and must be XML-escaped.
The `token="1"` **attribute** selects token issuance/logout mode; token children
alone do not select token logout. Both token inputs must be nonempty for rotation
and token logout. No username/password are sent for those commands.

Issuance appends these direct children to `authenticate_response`:

```xml
<token>ACCESS</token>
<refresh_token>REFRESH</refresh_token>
<refresh_token_expiration_time>1800000900</refresh_token_expiration_time>
```

They are emitted only when issuance was requested and both tokens exist.
Successful `refresh_token_response` has status `200` and the same three children.
The expiration is an absolute **Unix-seconds refresh-token expiration**, not a
TTL, milliseconds, or the access JWT's expiration. Normal authentication keeps
existing role, timezone, and optional password-warning fields.

Refresh and token logout accept an **expired access JWT**, but still verify its
signature/claims and require its subject to identify the refresh token's owner.
They do not accept arbitrary expired-looking strings. Access-token login itself
continues to enforce expiration. Refresh is accepted before authentication and
after authentication; it does not authenticate a fresh connection. Authenticate
with the replacement access token separately when needed.

Successful token logout clears the connection even if it was previously logged
in; failed logout preserves its previous state. It revokes all refresh tokens
in the identified login session, not every login belonging to that user.
Consumed or expired refresh-token history can still identify a session for
logout while retained. Repeating token logout with retained history from an
already-revoked session succeeds; this is not a guarantee after cleanup removes
the identifying row. Disconnect and bare logout do not revoke token sessions.
Already-issued access JWTs remain usable until expiration; refresh revocation
is not an access-token denylist.

### Rotation, replay and failures

SQL rotation locks the login session and re-reads the token before mutation.
Success consumes the old refresh token and creates a new token in the same
session, with expiration `now + configured duration` by default (or the existing
deadline with `renew="0"`; see the renewal evidence below). A retained, consumed token
replayed against a non-revoked session causes **revocation of the entire session**,
including the replacement refresh token. That revocation is committed even though
the command returns an authentication failure. Unknown, expired unused, or already
revoked tokens fail; invalid ownership does not revoke another user's session.
Consumed-token detection precedes the expiration check, while retained history
exists. Cleanup limits how long historical tokens can be recognized.

Consequences for callers:

- Replace both saved tokens atomically after a successful refresh.
- Serialize refresh attempts per login session. Concurrent refreshes using the
  same old token can revoke the session after one succeeds.
- **Do not automatically retry refresh after timeout, disconnect, or a lost
  response.** The server may have committed rotation already; replay is not
  idempotent and can revoke the successful replacement. Recover with a new
  authorized login when the replacement pair is unavailable.
- Do not interpret a failure as proof that no server-side state changed.

Invalid or reused refresh credentials map to authentication failure (`400`),
not distinct public replay diagnostics. Internal refresh errors map to `500`;
runtime-unavailable refresh maps to `503` (disabled-command dispatch can instead
return a `gmp_response`). Token logout likewise distinguishes authentication
failure, internal error, and token-logout unavailability. Authentication can
return `503` for unavailable JWT functionality or `JWT session limit reached`.
Preserve the server status/message rather than converting every rejection into
an expired-token error. A session limit applies to new token-issuing logins;
rotation stays in the same session and ordinary password-only logins are not
subject to that JWT-session limit.

## Version, build and capability gates

[The pinned CMake configuration](https://github.com/greenbone/gvmd/blob/a393e779f319a951505697cfe20613228c10190d/CMakeLists.txt)
identifies gvmd **26.46.1 development**, not a verified released minimum.
Local history contains these additions, all dated 2026-12-10:

- `722baab7e`: return refresh tokens during JWT authentication.
- `5cdb1bbed`: refresh-token rotation and cleanup.
- `06ea91573`: GMP `refresh_token` command.
- `3f54fe96a`: enforce the JWT runtime feature flag.
- `8a7e1c2b1`: token-based logout.
- `9fc541e32`: configurable per-user JWT-session limits.

`git tag --contains 06ea91573` and `git tag --contains 8a7e1c2b1` returned no tags
in the available local tag inventory. `git describe --tags origin/main` returned
`v26.43.0-141-ga393e779f`. Neither result proves a first supported release; they
record the inspected checkout's evidence only.

**Do not claim these operations require, or are guaranteed by, GMP 22.8.**
CMake lines 106–126 select 22.8 when agents, container scanning, AD integration,
or security-intelligence export is enabled; otherwise they select **22.7**.
`ENABLE_JWT_AUTH` is not part of that version-selection condition. Consequently,
a build with JWT support may report 22.7, and a 22.8 build may lack JWT support.
The supplied Python PR places its methods in `GMPNext` (22.8); that is Python's
API placement, not proof of gvmd's minimum protocol version.

JWT support requires `ENABLE_JWT_AUTH=1` (default is 0), runtime enablement, and
working token secrets/configuration. Runtime feature resolution uses
`GVMD_ENABLE_JWT_AUTH`; the feature defaults disabled. The relevant references
are `src/manage_runtime_flags.c`, `src/manage_authentication.c`, and CMake lines
314–329. Help/schema availability is build/runtime-dependent; `refresh_token`
is added to disabled commands when JWT is disabled. Advertisement alone does
not guarantee successful issuance or valid secrets.

### Pre-authentication discovery must not become a deadlock

At this pin, unauthenticated GMP dispatch accepts `get_version`, `authenticate`,
and (when compiled in) `refresh_token`/`logout`. It does **not** accept `help`.
Therefore an unconditional `discover_commands()` prerequisite before JWT login,
refresh, or token logout prevents the very pre-auth flows gvmd supports. Do not
probe `help` automatically on a fresh connection: rejection may invalidate it.

Recommended gating policy (a client design constraint, not a server guarantee):

1. Treat protocol version as insufficient and retain **unknown**, **supported**,
   and **unsupported** capability states. Do not turn missing pre-auth help into
   an authoritative negative result.
2. Let an explicitly requested pre-auth JWT operation reach the server when
   capability is unknown, or provide an explicit trusted deployment capability
   override. Do not require password authentication to refresh an expired token.
3. Use authenticated help/features when available to refine cached capabilities;
   a known absent/disabled capability can fail locally. Scope cached evidence to
   the actual server/deployment and invalidate it on relevant changes.
4. Even with positive evidence, retain server error handling for runtime changes,
   disabled commands, missing secrets, old builds, and session limits.
5. Keep bare authenticated logout separate from optional token-session logout;
   existence of the old `logout` command alone does not prove token mode support.

## Rust surface and Python comparison

The additive public contract uses canonical requests rather than copying Python
keyword parameters:

- `AuthenticateResponse` retains existing fields and adds
  `refresh_token: Option<String>` and
  `refresh_token_expiration_time: Option<i64>` (Unix seconds). Omission remains
  valid for password-only login and older server responses.
- `RefreshTokenRequest::new(access, refresh)` owns both required token inputs.
- `LogoutRequest::new()` selects bare connection logout;
  `LogoutRequest::with_tokens(access, refresh)` selects explicit token mode.
- Client `refresh_token` and `logout` helpers accept their request values and
  use canonical execution/response handling.

The supplied PR #1417 diff corroborates the exact XML shapes, nonempty paired
input validation, pre-auth refresh, preservation of state on refresh, successful
logout clearing state, and disconnect not revoking the token session. Python's
`_authenticated` bookkeeping is not server-side session evidence. In Rust, keep
tokens redacted in Debug and wire traces (including `<refresh_token>`); explicit
serialization and raw XML remain sensitive application-controlled surfaces.

## Mock and qualification boundary

The inspected pre-change mock baseline in `crates/gvm-mock-server/src/store.rs`
uses the deterministic `mock-token`; it is not evidence of JWT signing, signature
verification, or real gvmd session behavior. Any stateful mock implementation of
this contract is a bounded simulation, not an authentication service. Fixtures
can verify encoding, response decoding, statuses and state transitions, but
cannot qualify cryptographic verification, PostgreSQL locking/transactions,
cleanup retention, configuration loading, or deployment feature flags.

Tests should separately cover omission/expiration parsing, input validation,
secret redaction, fresh-connection refresh/logout without help, refresh leaving
connection state unchanged, bare versus token logout, separate-session isolation,
and consumed-token replay revoking the replacement. Mock success must not be
reported as real gvmd validation. Live qualification remains required against
an exact build with JWT enabled and configured, including expired-access refresh,
replay, failed/successful logout, and disabled-feature behavior.

### Implemented bounded mock

Stateful mode now issues unique opaque `mock-access-*` / `mock-refresh-*`
identifiers, not real JWTs. Its single configured user owns all issued tokens;
there is no multi-user claim/signature/issuer/audience validation. Access lifetime
is 60 seconds and refresh lifetime is 900 seconds, independent of production
configuration. `ResourceStore::advance_token_clock(seconds)` advances a local
clock offset for expiry tests without sleeping. Rotation renews refresh expiry
for omitted/true `renew`, or preserves the old deadline for false; it
consumes history and replay revokes that session. Access tokens survive session
revocation until their own expiry. Retained consumed/expired refresh history can
identify a session for idempotent logout. Disconnect only removes connection state.

The store retains at most 4,096 token pairs, including consumed/expired history,
and refuses further issuance/rotation at capacity rather than evicting replay
history. Use a fresh mock store to reset the bound. There is no production cleanup,
per-user configurable session-limit accounting or PostgreSQL concurrency model.
The old `authentication_token()` fixture value is retained for source compatibility,
but unissued static tokens are no longer accepted by stateful authentication.
Mock command history is an explicit raw-wire test fixture and contains secrets;
client wire tracing and typed Debug output are redacted.

### Client capability policy

`refresh_token` uses the observed 22.7 protocol floor, **not** a release or
availability guarantee. Its initial `CommandSupport::AvailabilityUnknown` permits
an explicit pre-auth attempt without calling `help`; server errors are preserved.
Authenticated explicit discovery refines that state to `Supported` or
`NotAdvertised`. Version-only `command_supported` returns false for this optional
command. Legacy password authentication and bare logout remain baseline commands;
existing `authenticate`/`logout` names cannot establish optional token-mode support.
Token modes are explicit attempts and retain server build/runtime rejections.

## Optional session renewal

Source rechecked on 2026-12-14 against authenticated `greenbone/gvmd` main
[`cfa7ecbb2bc4412021004884d2ef22296a963e45`](https://github.com/greenbone/gvmd/commit/cfa7ecbb2bc4412021004884d2ef22296a963e45):

- [`src/gmp_refresh_tokens.c`, lines 118–127](https://github.com/greenbone/gvmd/blob/cfa7ecbb2bc4412021004884d2ef22296a963e45/src/gmp_refresh_tokens.c#L118-L127)
  accepts only `renew="0"` or `renew="1"`; omission defaults to renewal. Invalid
  values fail with `400 Invalid renew attribute` before rotation.
- [`src/manage_sql_auth_tokens.c`, lines 529–540](https://github.com/greenbone/gvmd/blob/cfa7ecbb2bc4412021004884d2ef22296a963e45/src/manage_sql_auth_tokens.c#L529-L540)
  rejects expired sessions before consuming the old token, then uses
  `renew ? now + duration : token->expiration_time`. Both modes create a new
  refresh token; access-token replacement and replay/revocation remain unchanged.
- [python-gvm #1418](https://github.com/greenbone/python-gvm/pull/1418)
  corroborates optional `None` omission and boolean `0`/`1` serialization.

`RefreshTokenRequest` now exposes `pub renew: Option<bool>`; the unchanged
`new(access, refresh)` constructor sets `None`. Set `Some(false)` for background
rotation without prolonging a session, or `Some(true)` to explicitly renew after
user activity. Both replacement secrets must still be stored atomically; use
`refresh_token_expiration_time` from the response, not a locally inferred TTL.
Struct-literal callers must add `renew: None` (a source compatibility change).
The typed client accepts the same request and preserves pre-auth and expired-access
flows without changing connection authentication; logout is unchanged.

This is source evidence, not live gvmd qualification or a first-release claim.
No new protocol-version gate is introduced. Old builds can ignore the attribute;
command advertisement alone does not establish attribute support. Deployments
requiring non-renewal must verify their exact server build supports it. The bounded
non-cryptographic mock uses its existing 900-second lifetime for true/omitted modes,
retains the old deadline for false, and rejects malformed attribute values.
