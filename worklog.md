# Report projection stack worklog

- 2026-11-18: Read project guidance/issues #856/#857; verified hive-bumblebee identity. Clean worktree based on 125e16f.
- #856: Added optional lossless VT discriminator, backwards-compatible serde, realistic fixture and opt-in stateful attributes. Parser regression covers classic, CVE, future, absent and unchanged JSON metadata.
- Local toolchain pending parent provisioning; no host tool changes.
- #857: Reused NamedEntity and shared reference parser for optional report task scan_config; both scan/audit paths covered. Shared mock renderer resolves only existing configs, with config-less omission tests.
- First PR: https://github.com/greenbone/rust-gvm/pull/858 (head 21a9656). Local rustfmt passed; local tests blocked before crate build by missing native libc/libgcc_s linker inputs. Full CI selected instead of changing host tools.
# Agent GMP stack — 2026-11-18

- Read repository instructions, code map, roadmap/status, issues #851–#855 and pinned gvmd evidence. Isolated worktree from origin/main 125e16f.
- #851: implementing nested scheduler entries, shared delay validation, scanner defaults and agent-group delay round trips. Legacy text entries accepted on decode only; current nested wire always emitted.
- Parallel bounded implementation of #852 and #853–#855 in independent worktrees; changes will be reviewed and cherry-picked in required order.
- Native Rust toolchain pending workspace provisioning; no host packages installed.
- #851 local verification: workspace unit/integration tests with `gvm-client/unix-socket-tests` passed (including group round trips and rollback); initial doc test failed because default temp is noexec. Re-ran `cargo test --workspace --doc` with workspace TMPDIR and linker flags: passed. Strict workspace all-targets clippy with socket-test features passed; cargo fmt/diff checks passed. GMP group parser recheck passed after final assertions.
- Tooling: sourced /workspace/.cache/rust-tooling/env; RUSTFLAGS/RUSTDOCFLAGS `-C linker=rust-lld -L native=/workspace/.cache/rust-tooling/native-libs`, TMPDIR `/workspace/.cache/rust-tooling/tmp`. No host changes.
- #852 cherry-picked and reviewed: redacted token wrapper, discovery gate, deterministic mock and inventories. Stacked focused tests passed: 4 socket-client tests and 3 GMP tests. PR #863 based on #861.
- #853 cherry-picked and reviewed: four optional OS fields plus independent populated/absent/empty fixture. Twelve relevant parser tests passed. PR #864 based on #863.
- #854 cherry-picked and reviewed: optional anonymization with all nine encryption/anonymization combinations; command tests and 16 versioned-client tests passed. PR #865 based on #864.
- #855 cherry-picked and reviewed: application counts/threat preserve server severity; independent malformed/absent/empty/zero fixtures and client/mock drill-down test passed. Full final-stack workspace run underway.
- #851 full CI passed at 8668795 (run 44398663891), including all features, stable/MSRV, strict clippy, coverage, documentation and python-gvm integration. Upper PR CI dispatched explicitly because pull_request branch filters exclude stacked bases.
- Final combined local verification: `cargo test --workspace --features gvm-client/unix-socket-tests` passed 1,585 tests including doctests (one pre-existing ignored doctest); all 121 target summaries passed. Strict clippy found one test-only missing semicolon in #854; repaired in that layer and rebased #855. Strict workspace all-targets clippy and fmt now pass. No behavior changed by the lint repair.
# AD stack worklog

- 2026-11-18: Read #847/#848 and repository guidance; source evidence from gvmd origin/main. Isolated worktree from 125e16f. GitHub skill used, identity hive-bumblebee.
- #847 credential/verification layer in progress; #848 new-file discovery layer delegated independently. Commits and PRs remain sequential.
- No local Rust initially; parent arranging workspace-local toolchain. No host installs.

- #847 implementation complete: typed AD credentials/metadata, mutually exclusive verification, discovery gating, redaction, and bounded mock rejection.
- Focused checks passed: AD protocol (4), existing credentials (9), enums (31), AD facade integration (1). Full workspace unit/integration tests passed with unix-socket-tests; initial doctest run hit /tmp noexec, then all workspace doctests passed with TMPDIR under target and workspace-local rust-lld flags.
- Strict Clippy with unix-socket-tests passed, as did formatting/diff checks. Bare default all-target Clippy trips pre-existing cfg-disabled test-crate missing-doc warnings; enabling integration tests resolves them. All-feature Clippy blocked locally by absent native cc; CI required for native TLS/SSH dependencies.

- #847 published as PR #866, commits ed18e32 and 1523673. Evidence hash corrected against immutable git show origin/main (shared gvmd checkout is older). Current source permission and destination policy rechecked.
- #848 restored independent discovery layer, reviewed against immutable current schema/source, wired exports, discovery-only capabilities, negative built-in mock, inventories and client integration coverage. Preserves current nested counts and optional collections/references.
## 2026-11-19 — PR #866 review
- Review at f832a831: AD partial updates containing only host, port, clear-port or CA bypass built-in mock rejection.
- Clean review worktree; adding table-driven typed-client coverage for all eight AD update shapes across Echo/Fixture/Stateful. Stateful test seeds a saved AD credential, authenticates, and checks complete stored snapshots remain unchanged despite accompanying ordinary-field mutations.
- Tooling uses workspace-local Rust/linker/native libraries and existing AD target cache; no host changes.
- Confirmed regression fails on original code with false 200 OK, then passes for all 24 mode/update combinations after including host/port/CA children.
- Full workspace socket-enabled + serde verification: 1,614 tests passed across 124 targets, zero failures, one pre-existing ignored doctest. Strict workspace/all-target Clippy passes after extracting the test case table; formatting/diff checks pass.

## 2026-11-19 — PR #861 review
- Confirmed pinned gvmd requires nonempty modify-agent-group name before processing delay.
- Constructor now takes a name; validation/encoding reject missing or empty names. Updated callers and migration guidance.
- Stateful mock rejects nameless updates before mutation; regression compares complete response before/after rejected schedule, delay, comment, and membership changes.
- Optional serde accepts legacy cron strings and current objects while retaining structured serialization, with malformed-input and round-trip tests.
- Verification: workspace tests with serde and both Unix-socket features passed 1,599 tests across 122 targets (zero failures, one pre-existing ignored doctest). Strict workspace/all-target Clippy with those features passed. Formatting and diff checks passed. No live-server qualification.

## 2026-11-19 — PR #866 review
- Review at f832a831: AD partial updates containing only host, port, clear-port or CA bypass built-in mock rejection.
- Clean review worktree; adding table-driven typed-client coverage for all eight AD update shapes across Echo/Fixture/Stateful. Stateful test seeds a saved AD credential, authenticates, and checks complete stored snapshots remain unchanged despite accompanying ordinary-field mutations.
- Tooling uses workspace-local Rust/linker/native libraries and existing AD target cache; no host changes.
- Confirmed regression fails on original code with false 200 OK, then passes for all 24 mode/update combinations after including host/port/CA children.
- Full workspace socket-enabled + serde verification: 1,614 tests passed across 124 targets, zero failures, one pre-existing ignored doctest. Strict workspace/all-target Clippy passes after extracting the test case table; formatting/diff checks pass.

## 2026-11-19 — bounded built-in fixture completion
- Isolated branch/worktree from 2ee5789; parent checkout untouched.
- Added crate-local built-in agent OS/scheduler and report-application fixtures from existing source-shaped parser cases; GMP 22.8 scanner fixture adds optional Agent Control defaults while retaining ordinary scanner absence.
- Added typed Unix-socket coverage for built-in decoding, legacy omission/empty/zero distinctions, client version gating versus direct raw fixture playback, inert support-bundle options/history, and seeded unknown VT type/opaque metadata.
- Verification: 5 new socket tests passed; affected client + mock crate suites with both Unix-socket features passed (748 tests across 67 targets, zero failures). Strict Clippy for the new integration target, cargo fmt --all -- --check, and git diff --check passed. Tooling: /workspace/866-test-env and shared target cache. No LDAP, signing, scheduler execution/persistence, or archive transformations implemented.

## 2026-11-19 — mock/docs/spec completion
- Audited all eleven feature slices. Added built-in agent OS/nested scheduler, scanner-default, and application-count fixtures with typed socket tests, bundle flag history/inert-byte checks, and opaque VT metadata decoding.
- Added scan/audit optional config transport regression plus direct AD rejection and explicit scenario-success coverage. Live LDAP/scheduling/signing/anonymization remain deliberate boundaries.
- Integrated both #861/#866 review corrections through all six upper branches without rewriting published history; exact branch heads saved in review-restack.json.
- Full combined workspace verification with serde and socket tests: 1,634 passed across 128 targets, zero failures, one pre-existing ignored doctest. Strict socket-enabled workspace/all-target Clippy, formatting and diff checks passed.
- Documentation matrix links APIs, feature evidence and mock limits; downstream REST contract supplement remains explicitly planned, not an implemented OpenAPI claim.
# Protected report-result filtering (#871 / API #741)

- Created isolated worktree at b6f33da (PR #868 stack), branch b02/protected-report-filter.
- Read repository guidance and pinned gvmd gmp.c independent `_and_report_id` restriction and manage_filter_utils single-character relations.
- New additive helper interface written early to /workspace/reviews/api-727-742/upstream-filter-interface.md; returns Result<String, ReportResultsFilterError> (always nonempty scope+window), no existing error/request/facade shape changes.
- Implementing strict fragment boundary and bounded mock OR/report restriction tests. No live gvmd qualification claimed.

- Implemented `compose_report_results_filter(&EntityId, Option<&str>, Option<&str>, Pagination) -> Result<String, ReportResultsFilterError>` plus pinned source/bounded-model documentation.
- Revalidates EntityId; quote-aware strict boundary rejects scope and pagination overrides including gvmd underscore aliases, unsupported compound/inclusive operators and unclosed literals. No request/facade changes.
- Corrected bounded result mock to source-supported default OR / explicit AND groups, with protected report restriction evaluated independently before counts/paging.
- Verification: GMP filtering unit tests (23), result request tests (7), new strict composition tests (4), stateful result conformance (6), typed client result integration (6); fmt check and strict focused Clippy on all touched libraries/test targets passed. Broad all-target Clippy additionally attempted and blocked by pre-existing missing crate docs in agent_schedule_serde_test.rs; no unrelated file modified. Existing manifest unused-workspace-dependency warnings remain.
- Tests use /workspace/866-test-env with CARGO_TARGET_DIR=/workspace/.cache/upstream-filter-target. No live gvmd qualification.

## PR #872 exact-head security review
- Head 64b9d018 completed checks green so far; all-features, coverage and Geiger pending. No failed checks observed.
- Independent source review found strict/legacy quote mismatch: gvmd recognizes only boundary double quotes and no backslash escapes. Added regression demonstrating old helper accepted hidden `_and_report_id`; strict-only mask now follows pinned split_filter states, preserving legacy API behavior. New regressions cover both inputs, pagination, inclusive operators, embedded quotes, apostrophes and trailing backslashes.
- Verification: 40 focused tests passed (23 legacy filtering, 5 strict helper, 6 enabled mock, 6 typed client); fmt/diff checks and strict GMP library/helper-target Clippy passed. Original head CI and Security workflows both completed SUCCESS. No merge requested/performed.

## Issue #876 typed inventory-token validation
- Reject empty/self-closing/whitespace-only successful token payloads in the owning GMP parser with redacted InvalidValue; preserve existing decoding and opaque nonempty values.
- Six GMP token tests and four all-feature typed-client token tests passed; strict workspace/all-target/all-feature Clippy and fmt check passed.
- Based on fa990ad (PR #872 protected-filter accepted tip); incremental PR targets b02/protected-report-filter to retain that helper without duplicating its diff. No merge authorized or performed.

# Worklog: rust-gvm #890

- Created isolated worktree from origin/main at 43fa1c9; original checkout untouched.
- Verified authenticated GitHub identity hive-bumblebee and read issue/project guidance.
- Added optional file-search write configuration to the existing shared encoder; read-back explicitly deferred.
- Verification and PR publication pending.

- Initial focused test blocked by default rustc 1.85.1 (project requires 1.89+); checking installed toolchains.
- Reused installed workspace GNU toolchain (Rust 1.100.1) via explicit RUSTUP_TOOLCHAIN; no host/toolchain changes.
- Focused exact-wire matrix passed for both commands; default workspace suite passed, including typed-client regressions.
- All-feature tests and strict Clippy running. Documentation explicitly records omitted section/list versus clear and defers read-back.
- Strict all-target/all-feature Clippy passed. First all-feature run hit an environment-only TLS CLI failure: no external `kill` executable. Retrying with a temporary PATH adapter calling the shell builtin, without source changes.
- Python integration initially lacked python-gvm; installed repository hash-locked requirements into an isolated temporary venv and reran.
- Final verification passed: default workspace 1,114 tests; all-feature workspace 1,752 tests (one existing ignored doctest in each), strict Clippy, formatting, diff whitespace checks, and 28 Python integration PASS checks (Unix/TLS/mTLS).
- Final scope: shared write model/encoder, client config re-export, exact-wire test matrix, public examples/deferred-read-back documentation, and this worklog. Preparing issue-linked PR without merging.

## PR #891 security follow-up: RUSTSEC-2026-0620
- User requested a separate minimal dependency fix commit on the existing PR, without security bypasses or merging.
- Advisory requires curve25519-dalek >=5.1.0. Targeted update from 5.0.0 to 5.1.0; no manifest constraint changes.
- Reviewing full published crate delta for genuine Cargo Vet audit coverage; all-feature regression and security verification in progress.
- Final lockfile diff contains only curve25519-dalek version/checksum; discarded Cargo's unrelated tempfile dependency-edge rewrite and verified the resulting lockfile with --locked.
- Local all-feature suite: 1,752 passed, one pre-existing ignored doctest. Used the same temporary shell kill utility adapter needed by prior TLS CLI tests in this sandbox.
- Formatting and strict all-target/all-feature Clippy passed. Cargo Audit reports no vulnerabilities (four pre-existing informational warnings remain under unchanged policy).
- Cargo Vet correctly blocks the new version pending a safe-to-deploy delta audit; review in progress, with no new exemptions or policy changes.
- Complete published-crate delta independently reviewed; recorded safe-to-deploy delta audit, preserving existing baseline exemption and all security policy. Upstream AVX512 134 tests, serial/u32 7 tests, and two dedicated IFMA regressions passed.

## Issue #898 JWT lifecycle
- Verified authenticated GitHub issue and python-gvm PR1417; inspecting gvmd origin/main a393e779f contract, including pre-auth refresh and session-only revocation.
- Implementing additive typed lifecycle, redacted response fields, bounded stateful mock and tests. Password API unchanged.
- Verified JWT builds can report 22.7; added optional pre-auth capability state instead of mandatory help (which gvmd rejects before authentication). Replay revokes the full refresh session; old access JWTs remain valid until expiry.
- Focused client lifecycle + both surface inventories passed (9 tests), including pre-auth expiry, replay, connection state and wire redaction. Adding bounds and capability/error regressions before full checks.
- Independent review found a mock capacity-failure authentication-state bug; corrected issuance+authentication atomically under one store lock and added capacity, expired-consumed replay, and positive discovery regressions.
- Default suite initially found new-test construction and generated support-matrix count drift; fixed both before rerun.
- Default workspace suite passed: 1,119 tests, one pre-existing ignored doctest. All-feature positive-discovery regression exposed the mock's bounded help list missing new commands; added refresh/logout advertisements and pre-auth mock version check.
- All-feature workspace suite passed: 1,762 tests, one pre-existing ignored doctest. Used a task-scoped external kill adapter for existing TLS CLI tests; no project behavior/security bypass. Strict Clippy identified test-module item ordering; relocated declarations without semantic changes.
- Final strict all-target/all-feature Clippy passed; default workspace rerun passed after declaration ordering and help fixes. Formatting and diff whitespace checks passed. Canonical ledger now has 1,049 rows; 272 typed facades are enforced (269 execute delegates plus three frozen ticket paths).
- Final exact-tree all-feature rerun passed (1,762 tests, one existing ignored doctest). All checks complete; no live gvmd endpoint available/used. Logs retained outside generated build output at /workspace/reports/jwt-898. Preparing issue-linked PR; no merge and no rust-gvm-api edits.

## PR #899 dependency security follow-up
- Confirmed exact-head Cargo Audit and Cargo Deny failures: p521 RUSTSEC-2026-0662 and serde_json RUSTSEC-2026-0649/0650/0659. Updating only patched dependency versions; no exemptions or policy weakening. Full crate-delta review and verification pending.

- Minimal patch requires p521 0.14.1 plus its ecdsa/elliptic-curve transitive patches; serde_json 1.0.157 fixes all three JSON advisories. Restored unrelated tempfile dependency-edge churn. Reviewed full JSON source delta; independent crypto review running. All-feature tests, strict Clippy, upstream JSON regressions and security checks running with task-scoped build outputs.
- Independent complete crypto deltas reviewed with four independent regression tests; recorded narrow safe-to-deploy delta audits, retaining predecessor exemptions unchanged. JSON delta retains safe-to-run criterion. Refreshed only the existing configured Google/Mozilla import evidence needed for JSON/itoa/zmij trust chains; locked vet succeeds without new trust roots or exemptions.
- Security verification: Cargo Audit passes (eight informational warnings allowed by unchanged policy); Cargo Deny passes advisories/bans/licenses/sources; Cargo Vet --locked passes. All-feature workspace suite: 1,762 passed, one existing ignored doctest. Upstream JSON all-feature suite: 273 passed, one ignored. Strict all-target/all-feature Clippy and fmt/diff checks passed. Initial local linker/tool-component failures corrected in task tooling, not project configuration. Default-feature rerun: 1,119 passed, one existing ignored doctest.
- Migration notes explicitly document affected P-521 long-prehash key rotation/history caveat. Full review artifacts and logs preserved at /workspace/reports/jwt-898/security. No API public-interface changes in this follow-up; no rust-gvm-api edits or merge.


## 2026-12-14 — issue #904 optional refresh renewal

- Implemented `RefreshTokenRequest.renew: Option<bool>` with constructor omission,
  typed XML, client docs, and mock dispatch/store/token deadline propagation.
- Verified live authenticated gvmd main cfa7ecbb2bc4412021004884d2ef22296a963e45:
  strict 0/1 input, default renewal, expiry rejection before deadline selection.
- Added all-mode XML/escaping/redaction/validation and clock-advanced client
  lifecycle tests for rotation, pre-auth/state preservation, replay and expiry.
- Validation in progress; logs retained outside build outputs in
  `/workspace/reports/refresh-renew-904/`.
- Final local verification passed: 1,766 all-feature workspace tests (one existing
  ignored doctest), focused GMP/client/mock suites, strict all-target/all-feature
  Clippy, formatting and whitespace checks. Cargo Audit passes with eight existing
  allowed warnings; locked Cargo Vet passes with unchanged security policy.
- Independent review found no actionable findings. No live gvmd endpoint used;
  server contract is source-verified. Preparing PR; API repository untouched.
