# Agent request gvmd evidence

Issue #613 changes Rust API ownership for agents; it does not change their GMP
wire contract. The contract is anchored in the public gvmd source pinned by
this repository:

- gvmd commit
  [`55e5d4c657c48ce52ee340c2439680418bfe1a4d`](https://github.com/greenbone/gvmd/tree/55e5d4c657c48ce52ee340c2439680418bfe1a4d)
- [`GMP.xml.in`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/schema_formats/XML/GMP.xml.in#L9255)
  documents the shared `get_agents` list/detail root and its optional
  `agent_id`, filter, and saved-filter attributes. The same snapshot registers
  delete at line 7345, installer instructions at line 9070, support bundles at
  line 9155, agent-control defaults at line 36622, modification at line 36860,
  and synchronization at line 40420.
- [`gmp_agents.c`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agents.c#L103)
  parses common get attributes for list and identifier-scoped detail requests.
  The modify handler requires an `<agents>` collection, validates every
  repeated agent identifier, and consumes optional authorization, update,
  comment, and nested configuration fields
  ([line 416](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agents.c#L416)).
- The delete handler likewise requires the repeated agent collection
  ([line 731](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agents.c#L731)),
  while synchronization is an input-free command
  ([line 902](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agents.c#L902)).
- [`gmp_agent_control_scan_agent_config.c`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_control_scan_agent_config.c#L107)
  requires `agent_control_id`, reads `<config_defaults>`, and applies nested
  agent defaults and the agent-controller update setting.
- [`gmp_agent_installer_instructions.c`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_installer_instructions.c#L78)
  parses `scanner_id`, `language`, and `origin_url`; the run handler rejects a
  request when any required attribute is absent or the language is unsupported.
- [`gmp_agent_support_bundle.c`](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_support_bundle.c#L64)
  parses required `agent_uuid` and optional nonnegative `days`. Its response
  emits the filename, content type, declared size, and base64-encoded binary
  content
  ([line 288](https://github.com/greenbone/gvmd/blob/55e5d4c657c48ce52ee340c2439680418bfe1a4d/src/gmp_agent_support_bundle.c#L288)).

This source/schema evidence is intentionally separate from repository-local
mock evidence:

- request-module tests assert independent exact XML for all eight semantic
  operations and verify their metadata and static response types;
- `gvm-client/tests/canonical_request_foundation.rs` proves every operation is
  rejected on GMP 22.7 with empty transport history;
- the stateful versioned-client test exercises agent list, detail, modify,
  delete, synchronization, agent-control defaults, installer instructions, and
  support-bundle download through the request-accepting facade on GMP 22.8;
- response tests retain binary/base64 decoding and declared-size validation for
  support bundles.

The mock is not claimed as real-gvmd interoperability proof. The existing
post-merge Community E2E dispatch remains the deployed runtime check against
gvmd; this pinned evidence is reviewable before that main-branch-only gate.

## Issue #715 projection follow-up

Current audit pin
[`5385fcb0130bb15230ada02effb78fab74c166b1`](https://github.com/greenbone/gvmd/commit/5385fcb0130bb15230ada02effb78fab74c166b1)
adds source/schema evidence for the optional support-bundle `encryption`
attribute. It is parsed strictly as integer `0` or `1` and defaults to `1`
when omitted. The canonical request now exposes `Option<bool>` without
changing its constructor. See the
[typed projection evidence](typed-schema-projections-gvmd-evidence.md#agent-support-bundle-encryption).

## Operating-system metadata (#853)

Current gvmd `150a4cfad39d00f45ef147c35e1a5f27f415c8e9`,
`src/gmp_agents.c:178–181`, emits `operating_system`, `architecture`,
`os_cpe`, and `os_status` as agent children. `Agent` preserves all four as
optional strings. Missing, empty, and whitespace-only children decode to
`None`; no OS or status is inferred. The server-shaped
`agent_os_metadata.xml` fixture covers populated and unknown/legacy responses.

## Support-bundle anonymization (#854)

At gvmd `150a4cfad39d00f45ef147c35e1a5f27f415c8e9`,
`src/gmp_agent_support_bundle.c:277–302` defaults encryption to 1 and
anonymization to 0. `GetAgentSupportBundleRequest::anonymized` is an
`Option<bool>`: `None` omits the attribute, and explicit false/true encode as
`anonymized="0"`/`anonymized="1"`. Encryption remains independently optional.
All nine omission/boolean combinations are codec-tested. The versioned client
round trip checks anonymization alongside disabled encryption in mock command
history; mock bundle bytes remain an inert fixed fixture, not evidence of
actual encryption or anonymization. Existing command version gates are unchanged.

## File-search exclusions (#890; writes only)

Following [python-gvm #1411](https://github.com/greenbone/python-gvm/pull/1411),
`AgentConfigOpts::file_search` supports both `ModifyAgentRequest::config` and
`ModifyAgentControlScanConfigRequest::agent_defaults` through the shared encoder.
The existing GMP 22.8 command gates are unchanged.

```rust
use gvm_gmp::commands::agents::{
    AgentConfigOpts, AgentFileSearchConfig, ModifyAgentRequest,
    ModifyAgentControlScanConfigRequest,
};
use gvm_gmp::EntityId;

let config = AgentConfigOpts {
    file_search: Some(AgentFileSearchConfig {
        excluded_paths: Some(vec![r"C:\Program Files\Agent".into(),
                                  r"\\server\share".into()]),
    }),
    ..Default::default()
};
let mut agent = ModifyAgentRequest::new(vec![EntityId::new("agent-1")?]);
agent.config = Some(config.clone());
let mut controller =
    ModifyAgentControlScanConfigRequest::new(EntityId::new("controller-1")?);
controller.agent_defaults = Some(config);
```

- `file_search: None` omits the section, preserving existing request behavior.
- `Some(AgentFileSearchConfig::default())` emits `<file_search/>`, without a list.
- `excluded_paths: Some(vec![])` emits
  `<file_search><excluded_paths is_list="1"/></file_search>` to clear exclusions.
- A populated list emits one `<item>` per path with `is_list="1"` on
  `<excluded_paths>`. Strings retain ordering, whitespace, and backslashes;
  only XML escaping is applied. Paths are not normalized or interpreted locally.

The section is nested under `<config>` for agent updates and under
`<config_defaults><agent_defaults>` for controller defaults. Exact-wire tests
cover all four states for both commands, including Windows, doubled-backslash,
UNC, whitespace, and XML-special-character inputs.

**Deferred follow-up:** GET/read-back support in `responses::agent::AgentConfig`
and the scanner defaults that reuse it is not implemented by this write change.
Response parsers, fixtures, and mock persistence remain unchanged; these tests
prove request serialization, not a live-gvmd round trip or GET projection.
