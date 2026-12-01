# Agent-group request gvmd evidence

Issue #611 changes Rust API ownership for agent groups; it does not change
their GMP wire contract. The contract is anchored in the public gvmd source
pinned by this repository:

- gvmd commit
  [`55e5d4c657c48ce52ee340c2439680418bfe1a4d`](https://github.com/greenbone/gvmd/tree/55e5d4c657c48ce52ee340c2439680418bfe1a4d)
- [`GMP.xml.in`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/schema_formats/XML/GMP.xml.in#L3736)
  documents `create_agent_group`; the same snapshot contains the delete,
  list/detail, and modify roots at lines 7290, 8897, and 36774.
  `gmp_schema_snapshot` verifies all four wire roots remain in the checked
  command registry.
- [`gmp_agent_groups.c`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_groups.c#L54)
  parses the common get attributes used for both list and identifier-scoped
  detail requests and emits the agent-group response collection.
- The create handler treats `<copy>` as clone input
  ([line 307](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_groups.c#L307));
  otherwise it consumes nonempty `name` and `scheduler_cron_time`, optional
  `comment`, and repeated `<agents><agent id="…"/></agents>` values
  ([line 355](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_groups.c#L355)).
- The modify handler consumes the `agent_group_id` attribute, name, scheduler,
  comment, and repeated agent identifiers
  ([line 657](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_groups.c#L657)).
- Issue #812 additionally traced omission and empty-list behavior through both
  the pinned revision and the then-current upstream `main`
  [`c11dc2e5adcfe97bb158ff73c51bd5dc5fee2935`](https://github.com/greenbone/gvmd/tree/c11dc2e5adcfe97bb158ff73c51bd5dc5fee2935)
  (checked 2026-11-08). The modify parser
  passes the number of `<agent>` children to `agent_uuid_list_new`
  ([pinned parser](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_groups.c#L724-L731),
  [current parser](https://github.com/greenbone/gvmd/blob/c11dc2e5adcfe97bb158ff73c51bd5dc5fee2935/src/gmp_agent_groups.c#L768-L799)).
  The pinned/current constructor returns `NULL` for a zero count
  ([pinned constructor](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/manage_agent_common.c#L31-L42),
  [current constructor](https://github.com/greenbone/gvmd/blob/c11dc2e5adcfe97bb158ff73c51bd5dc5fee2935/src/manage_agent_common.c#L31-L42)),
  making `<agents/>` indistinguishable from omission. The SQL modify function
  then commits and returns before deleting relationships when the list is null
  or empty
  ([pinned persistence](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/manage_sql_agent_groups.c#L345-L364),
  [current persistence](https://github.com/greenbone/gvmd/blob/c11dc2e5adcfe97bb158ff73c51bd5dc5fee2935/src/manage_sql_agent_groups.c#L345-L376)).
  Therefore those unpatched revisions have no real membership-clear wire form:
  omission preserves and non-empty `<agents>` replaces, while `<agents/>` is a
  successful server no-op.
- Current-support correction (#893), checked 2026-12-01: gvmd commit
  [`548b25a00c99927a6634c97624109b5f069a7498`](https://github.com/greenbone/gvmd/commit/548b25a00c99927a6634c97624109b5f069a7498),
  present in baseline `5b3f0e12b7bb42b18b5b827c3714faed6589c6d1`, rejects a
  present agents container with zero accepted agent children using status 400,
  `No agents provided`
  ([handler lines 801–808](https://github.com/greenbone/gvmd/blob/5b3f0e12b7bb42b18b5b827c3714faed6589c6d1/src/gmp_agent_groups.c#L801-L808)).
  Omission preserves membership and a nonempty list replaces it. The historical
  no-op behavior above is not the current contract. The proposed clearing PR
  [gvmd#3251](https://github.com/greenbone/gvmd/pull/3251) was closed unmerged;
  it is neither a prerequisite nor supported behavior. No patched-server clear
  capability is retained. GMP 22.8 remains the command gate, not a clear gate.
- The central parser routes `delete_agent_group` through gvmd's common
  deletion path
  ([line 5208](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp.c#L5208)).

This source/schema evidence is intentionally separate from repository-local
mock evidence:

- request-module tests assert independent exact XML for all six semantic
  operations and verify their metadata and static response types; the external
  `agent_groups_test` sidecar separately covers exact preserve, replacement,
  and rejection of clear and empty replacement;
- `gvm-client/tests/canonical_request_foundation.rs` proves every operation is
  rejected on GMP 22.7 with empty transport history;
- the stateful versioned-client test exercises create, clone, list, detail,
  modify, rejected empty updates, and delete through the request-accepting typed
  facade on GMP 22.8, including empty transport history for invalid updates and
  unchanged membership;
- mock-server version-gating tests separately verify 22.7 rejection and 22.8
  acceptance of the encoded wire commands.

The mock is not claimed as real-gvmd interoperability proof. The existing
post-merge Community E2E dispatch remains the deployed runtime check against
gvmd; this pinned evidence is reviewable before that main-branch-only gate.

The raw stateful regression covers both `<agents/>` and `<agents></agents>`
with valid metadata and asserts status 400, exact error text, and unchanged
readback (membership and metadata), plus omission and nonempty replacement.
This correction was verified against source and local tests, not a live gvmd.

## Downstream API handoff

[greenbone/rust-gvm-api#782](https://github.com/greenbone/rust-gvm-api/issues/782)
tracks wording cleanup: keep the API's existing rejection of empty `agentIds`.
Document omission as preserve, nonempty arrays as replace, and empty arrays as
unsupported validation errors. Remove clear/deployment promises; never map an
empty array to omission. Coordinate adoption of the rust-gvm fix and API wording
in that issue; no API implementation or permission changes are part of #893.
