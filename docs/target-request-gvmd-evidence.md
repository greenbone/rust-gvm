# Standard target request gvmd evidence

The canonical target slice in issue #607 changes Rust API ownership, not GMP
semantics. Its wire contract is anchored separately from the mock server in the
public gvmd source pinned by this repository:

- gvmd commit
  [`55e5d4c657c48ce52ee340c2439680418bfe1a4d`](https://github.com/greenbone/gvmd/tree/55e5d4c657c48ce52ee340c2439680418bfe1a4d)
- [`GMP.xml.in`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/schema_formats/XML/GMP.xml.in)
  documents `create_target`, `delete_target`, `get_targets`, and
  `modify_target`; `gmp_schema_snapshot` verifies those roots remain in the
  checked command registry.
- [`gmp.c`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp.c#L1090)
  defines the create inputs represented by `CreateTargetRequest`, including
  host selections, port list/range, credentials, reverse lookup, alive tests,
  and simultaneous-IP behavior.
- The same parser accepts target clone through `<create_target><copy>…</copy>`
  and dispatches it through `copy_target`
  ([handler](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp.c#L25181)).
- gvmd rejects simultaneous SMB and Kerberos credentials during create
  ([validation](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp.c#L25247));
  the canonical request performs the same value-independent validation before
  capability checks or transport.
- The modify handler forwards the complete replacement/update set—including
  port-list, SSH/elevation, SMB, ESXi, SNMP, Kerberos, reverse lookup, and alive
  tests—to the gvmd management layer
  ([dispatch](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp.c#L28302)).

This is source/schema evidence from gvmd itself. It is intentionally distinct
from repository-local mock evidence:

- `gvm-gmp/tests/test_targets.rs` asserts independent exact XML for all six
  semantic operations and verifies the pinned schema qualification.
- `gvm-client/tests/client_integration.rs` exercises target lifecycle,
  relationship mutation, error precedence, and typed response decoding against
  the stateful mock.
- `gvm-client/tests/canonical_request_foundation.rs` proves a mutated invalid
  target value leaves transport history empty.

The mock is not claimed as real-gvmd interoperability proof. The existing
post-merge Community E2E dispatch remains the runtime check against a deployed
gvmd; this source evidence is reviewable before that main-branch-only gate runs.

## Target provenance (#849)

Current gvmd [150a4cfad39d00f45ef147c35e1a5f27f415c8e9](https://github.com/greenbone/gvmd/blob/150a4cfad39d00f45ef147c35e1a5f27f415c8e9/src/manage_sql_targets.c#L799)
accepts `source` values `manual` and `active_directory`. Creation without the
field defaults to `manual`; modification without it preserves the stored source.
An explicit empty value is invalid, not a clear operation. Copy preserves source
([copy_resource columns](https://github.com/greenbone/gvmd/blob/150a4cfad39d00f45ef147c35e1a5f27f415c8e9/src/manage_sql_targets.c#L396)).

Canonical create/modify requests expose an optional validated string. Existing
constructors omit it, preserving legacy XML; no version-number gate is invented
for this additive field. Callers explicitly using it must select a supporting
server. Typed target responses preserve optional source strings, including
unknown future values; older responses and older serialized targets remain
absent rather than fabricating manual provenance. Existing filter strings pass
`source=active_directory` through unchanged.

The stateful mock implements defaults, atomic validation, modification, copying,
and source filtering. Tests independently exercise request XML and actual typed
response decoding; they are not live-server qualification.

## Host Discovery IPv6 alive test

GVMD's [target input parser](https://github.com/greenbone/gvmd/blob/ea278cacf/src/manage_sql_targets.c#L698)
accepts `Host Discovery IPv6` (or `host_discovery_ipv6`) in the scalar
`alive_tests` field. The typed selector emits the display spelling for create
and modify. The [target response](https://github.com/greenbone/gvmd/blob/ea278cacf/src/gmp.c#L19636)
emits legacy text ` Ping` and a nested `alive_test` with the actual display
name; typed reads return that name rather than the placeholder.

This is target configuration support, not scanner qualification. GVMD wires
the value into [openvasd targets](https://github.com/greenbone/gvmd/blob/ea278cacf/src/manage_openvasd.c#L325)
and [rejects OSP task start/resume](https://github.com/greenbone/gvmd/commit/959278614)
with status 400 and `Host Discovery IPv6 is not supported by OSP scanners`.
[Queued OSP scans are also rechecked before launch](https://github.com/greenbone/gvmd/commit/b882a43c8)
and interrupted if the setting is present. Use a scanner deployment that
supports the option or select a different alive test for OSP. Do not infer
scanner support from the negotiated GMP version or successful target storage.
The mock tests cover target persistence and readback, not scanner capability.
