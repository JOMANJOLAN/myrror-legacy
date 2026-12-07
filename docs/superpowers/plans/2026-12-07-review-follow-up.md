# 2026-12-07 review follow-up plan

Scope: current 25-file user annotations/formatting, commits b5225dc and 4aa6208, and the stale QQ task suggestion. Preserve all existing edits; no commit or private data access.

- [x] File-only settings: user explicitly confirmed target/log/API key read from config, remove CLI and environment overrides except MYRROR_HOME; synchronize frontend/backend/tests/docs. Old private providers config must be edited by user, never silently read or migrated.
- [x] History/rail: fix duplicate content keys, invisible-event pages, pagination/reload races, send-refresh ambiguity and asynchronous scroll restoration with regressions.
- [x] QQ: add fictional source-to-normalized mapping coverage, clarify existing nickname/groupcard/owner mapping vs unresolved contact names/remarks. Do not guess source fields or read actual client files.
- [x] Explain source-to-store steps, format msg_type Rust docs as Markdown tables, complete remaining requested field comments.
- [x] Update stale follow-up statuses and record decisions, run affected checks and independent reviews.

Discussion boundary: reliable QQ friend remarks/private nicknames need a verified source/tool mapping; no speculative fallback. MCP boxed source errors are intentional type erasure with preserved error chains, not a reason to change error design.

Independent work delegated under dispatching-parallel-agents skill: configuration boundary (core agent), UI history/rail (UI agent), QQ/annotations/docs (root). Shared package scripts are root-owned.

Results and remaining design choices: [workspace review](../../workspace-review-2026-12-07.md). No commit or push performed.
