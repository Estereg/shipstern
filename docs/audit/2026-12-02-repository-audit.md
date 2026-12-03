# Repository audit — 2026-12-02

Scope: `solana-rpc/shipstern` (upstream) and `Estereg/shipstern` (fork / sync repo).
Baseline: upstream `main` = fork `main` = `f8ac370e` (#489).

## 1. Repositories and remotes

| Role | Repo | Notes |
|---|---|---|
| Upstream | `solana-rpc/shipstern` | default branch `main`, releases up to `v0.13.0` (2026-11-14) |
| Fork / sync | `Estereg/shipstern` | GitHub parent = `solana-rpc/shipstern`; issues disabled |
| Local clone | `origin` → upstream, `fork` → fork | |

No separate sync repository exists; the fork is the sync repo.

## 2. Sync state (upstream ↔ fork)

| Item | Result |
|---|---|
| `main` | identical (`f8ac370e`), 0 ahead / 0 behind |
| Tags | identical (23) |
| `.github/` workflows | identical |
| Releases | only upstream publishes releases (v0.9.0 … v0.13.0); fork has none, by design |

## 3. Pull requests

### Upstream (412 total: 91 open, 260 merged, 61 closed)

- **Open, ours (85):** all `MERGEABLE` against `main`; every head SHA has a green `CI` run (fork draft PRs or upstream runs). Pairwise conflicts between them (25 pairs) are resolved on the `prep/*` branches of the fork, all CI-green (see the integration log).
- **Open, others (6):** #490–#494 (senzenn, consolidations of some of our PRs; green CI, no review decision), #392 (Lusitaniae; we posted a fix for the account-link size bug).
- **Closed, ours (5):** #396 (dup of #394, pin kept by maintainer), #413 (wrong; loader requires 2 accounts), #419 / #454 (closed to keep the queue short, no behaviour impact), #442 (maintainer: reconnect not needed for now). All closures still valid.
- **Closed, others (56):** 1 still needed — #368 / issue #348, see §6. All others superseded by merged work or rejected for reasons that still hold.
- **Merged (260):** one revert (#163 by #166, intentional; re-landed in #170). No other merged change found lost on `main` (line-survival check over the last 120 merged PRs; low survival only for release bumps and later rewrites).
- **Full survival sweep (145 merged PRs with a squash commit and ≥5 substantive added lines):** every PR under 60 % survival is explained. 22 are generated parser crates removed on purpose by #168 (replaced by the proc-macro); #113/#91/#89/#125/#194 are logs, docs and version bumps since rewritten; #161/#168/#96/#87 were later refactored; #162 (bounded snapshot channel, now `mpsc::channel(channel_size)` at `solana-snapshot-source/src/lib.rs:276`), #199 (Processed commitment, `block-coordinator/src/source.rs:215`) and #159 (SPL-22 extensions, 29 `ExtensionType` arms) keep their behaviour in rewritten code. No merged change found lost.
- **Low-survival merged PRs traced (#242, #270, #285, #288):** #242/#270 losses are the vixen->shipstern rename and version bumps; #288's advisory ignores were dropped once the deps moved (advisories pass); #285's `effective_buffer_window_bytes` logic is intact (`jetstreamer-source/src/lib.rs:601-606`), only its unit test was removed on purpose by #341 ("trim redundant tests"), so the function has no direct test now.

### Fork (22 total, all closed)

Draft PRs used only to run CI on `prep/*` branches. Closed after the runs.

## 4. Issues (upstream: 76 total, 7 open, 69 closed)

### Open

| # | Status |
|---|---|
| #146 benchmark | help wanted, no maintainer response to volunteers; no PR |
| #209 MSRV | no `rust-version` declared anywhere; toolchain pinned to 1.97.1; no maintainer response |
| #318 jetstream-source not published | covered by our open #434 (`publish = false`) |
| #344 bank-aware coordinator | functionally fixed by #358; our comment (2026-11-22) suggests closing |
| #348 fixed-address tail slot | no open PR; #368 rejected (broke Token-2022). Design proposal posted 2026-12-02 |
| #349 unread filter updates | covered by our open #404 |
| #381 codama pin | maintainer: tracking only, do not open a PR |

### Closed with residual problems

| # | Finding | Coverage |
|---|---|---|
| #296 | closed 2026-11-22 by maintainer, fix not on `main` | our open #410 |
| #297 | closed 2026-11-22 by maintainer, fix not on `main` | our open #398 |
| #356 | closed COMPLETED, but `CoordinatorSource` still does not reconnect (`block-coordinator/src/source.rs:130`) | maintainer said not needed for now (#442 closed) |
| #110 | no programmatic shutdown handle on `Runtime` | #463 / #491 cover cancel-on-drop only |
| #107 | `stream.proto` `SubscribeUpdate` has only `parsed`; no slot/signature | none; feature request |
| #8, #6 | metrics are unlabeled counters; Associated Token parser never delivered | none; low priority |

All other closed issues verified as fixed on `main` (or correctly not planned).

## 5. Branches

### Fork (before → after cleanup: 265 → 114)

- 151 branches were byte-identical copies (same SHA) of existing upstream maintainer branches and held no fork work. Deleted from the fork on 2026-12-02; names + SHAs kept outside the repo for restore. All still exist upstream.
- Kept: `main`, 85 open-PR branches, 5 closed-PR branches (allow reopen), 22 `prep/*` / `integ/*` branches, `integration/all-open-prs`.

### Local clone

52 local-only branches (pre-split bundles `fix/*`, `split/*`, `local/*`, scratch). A line-level check against `main` plus all open-PR diffs found every change present, except:
- `split/bpf-initialize-buffer` — #413, intentionally dropped (wrong).
- `split/grpc-keepalive` — superseded by a different keepalive already on `main` (`yellowstone-grpc-source/src/lib.rs:337`).
- Other residual lines are earlier drafts of what open PRs #405, #410, #415, #428, #439 now carry.

Nothing local is at risk of being lost. Branches left in place (local-only, harmless).

## 6. Code checks on `main`

- `cargo deny check advisories` (root and `tests/proc-macro-events` lock, fresh DB): ok. `bans`: ok.
- `cargo deny check licenses` fails locally on unlicensed internal test crates; CI does not run the licenses check, so this is not a CI failure.
- TODO/FIXME: 12 markers. One worth noting: `spl-token-extensions-parser/src/accounts.rs:156` — `NativeExtensionData` cannot represent `PermissionedBurn`; the type is unused inside the workspace, and account parsing keeps raw bytes, so no runtime impact.
- #348: `render/instruction_parser.rs:469-509` binds an extra account into an omitted trailing fixed-address slot. A fix must accept known program substitutes (Tokenkeg ↔ Token-2022); proposal posted on the issue, PR offered.

### Docs and tests

- README "Official Sources" / parser tables cover every source and parser crate, but `shipstern-block-coordinator` (`CoordinatorSource`) is documented only in the CHANGELOG (no README row, no crate README). No open PR adds it. Left for the maintainer: it is an evolving component (#356 reconnect decision pending).
- Repo-root links in `CONTRIBUTING.md` (`/README.md`, `/examples`, …) resolve on GitHub; no broken relative links in Markdown.
- Crates without in-crate tests: `shipstern-bpf-loader-parser` (tested in `tests/bpf-loader-parser`), `shipstern-stream` (tests added by our open #401 / #416 / #478), `shipstern-parser` (only `error.rs`; nothing to test).
- `crates/parser/fixtures/`: 4 of 6 fixtures (24 KB) are not referenced anywhere (left over from the removed parser crates). Cosmetic; not worth a review slot.

### Closed PRs re-checked (#319, #338, #201, #174, #219, #223)

- #219, #223: superseded (`tests/proc-macro-events/tests/perpetuals.rs`; #224 replaced the converter types).
- #201: rejected on design; `message_index` stays caller-supplied.
- #174, #338: features not pursued.
- #319: walkthrough not pursued; the README resolver bug it flagged was still present -> fixed in #495.

### Test gaps (no open PR fills them)

- #348 has no regression test (none possible until a fix is agreed).
- Hand-written parsers lack malformed/truncated-input tests: `stake-pool-parser` accounts, `spl-token-extensions-parser` `account_parser::try_unpack`, `spl-token-parser` account/instruction parsers, `bpf-loader-parser` account/instruction parsers.

## 7. Actions taken (2026-12-02)

- Deleted 151 mirror branches from the fork (verified identical to upstream first).
- Comment on #348 with a fix design: https://github.com/solana-rpc/shipstern/issues/348#issuecomment-7341187616
- Opened #496: `YellowstoneGrpcConfig` / `FumaroleConfig` derived `Debug` and printed the `x_token`; the gRPC `x_token` arg showed the env value in `--help`. Redacted like `PreconfConfig`; new tests fail on main and pass with the fix.
- Opened #495: README custom-resolver example did not compile (missing `path` parameter; E0050/E0061). Old and new snippet compiled against `ambiguous_collision_group` to confirm.
- Earlier today: fix for #392 (comment), test offer on #494, review replies on #490.

### Code audit (security, concurrency, errors, memory, performance)

Clean, beyond open PRs: runtime buffer/semaphore and stop ordering, filter-update locking, kafka delivery/commit ordering, block-coordinator memory bounds (`max_pending_banks`, retention windows), yellowstone retry/idle logic, jetstreamer buffer drain, core prefilter arithmetic and key lookup, hand-written parser account indexing, proc-macro generated bounds checks.

Low-severity findings not fixed (design or user-triggered only):
- `kafka-sink` exposes blocking helpers (`ensure_schemas_registered` uses `reqwest::blocking`, `initialize_transactional_producer` sleeps) as public API with no warning; calling them inside a tokio runtime panics or blocks. Nothing in the repo calls them that way.
- `crates/stream` binds `[::]:3030` by default with no TLS, auth or connection cap.
- `yellowstone-grpc-source` default `max_decoding_message_size` is `usize::MAX` (trusted server).

### Update 12:13 UTC

senzenn force-pushed #490 (`9c66eec1`) and #494 (`1a66a4a9`). #490 no longer carries #472's bpf-loader builder test, so #472 stays a standalone open PR (21 of our PRs are now replaced by #490–#494, not 22). The withdraw-split comment now uses the wording suggested in our #490 review. CI on #494 green.

## 8. Pending / risks

- 85 open PRs wait on maintainer review; #490–#494 consolidate part of them. When they merge, update affected PRs from the `prep/*` branches and close the ones they replace.
- #348 waits on a maintainer answer before a PR.
- Upstream CI does not run automatically on fork PRs (needs approval); our validation relies on fork CI.
- `cargo deny` advisories pass only with 4 ignored RUSTSEC entries (Solana transitive deps).

## 9. Update 2026-12-03 02:15 UTC (full re-check)

- **Upstream `main` moved to `158a3540`**: #490 merged 2026-12-02 18:03 UTC. Fork `main` fast-forwarded to the same commit. Tags and workflows still identical.
- **Counts now:** upstream PRs 92 open / 261 merged; issues 7 open / 69 closed (no issue activity). Fork PRs: 24, all closed.
- **Replaced by #490, now closed by us:** #399, #411, #459, #465. Checked against `main` first: same behaviour and equivalent tests are there.
- **Our open PRs: 83.** 45 merge cleanly. 37 conflict in `CHANGELOG.md` only (#490 added lines in the same block). #486 conflicts in `confidential_transfer_fee.rs`; it is one of the PRs #494 replaces.
- **Maintainer PRs:** #494 (`3ce4368f`, green CI) and #493 mergeable; #491, #492 conflict with the new `main`. #392 conflicts too.
- **Maintainer note on #494 (2026-12-02 18:09 UTC):** will merge #494 as is, without the offered wrong-length test; for new bugs, open an issue first and agree on the fix before a PR.

Pending: the 37 CHANGELOG conflicts are not resolved yet. #491–#494 each touch the same CHANGELOG block, so resolving now would have to be repeated after each merge; do it once they land, together with the `prep/*` rebases.
