# Import adapter boundaries implementation plan

Goal: common holds stable per-platform/domain data; import adapts changing source tools without persistence; store owns database operations.

- [x] Add trait-adapter contract regression (red), then restore separate QqExtractor / WeChatExtractor and dev adapters.
- [x] Remove store from import runtime dependencies/errors; examples explicitly orchestrate extract -> Store.
- [x] Split common platform definitions by import/user/chat/message; move platform-neutral domain records from store to common, keep SQLx read projections in store.
- [x] Document rationale and update acquisition instructions; run affected tests, Clippy and independent review.

No database schema/data changes, no client extraction or network required. Work on main, preserve existing edits, no commits.


Verification: original missing-trait contract failed, then independent adapter and JSON integration passed. Common/import/store and agent/desktop tests passed; strict Clippy for common/import/store/agent all-targets, formatting and patch checks passed. Independent architecture review found no defect. No schema or live material changes.

Ruling: pure Observation/Action/Profile records move to common; SQLx query projections remain Store. Current extraction is synchronous local parsing, with blocking-task guidance for async consumers. Existing CLI arguments and serialized data remain stable.
