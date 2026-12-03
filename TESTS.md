# Test record

Machine: Apple M1, 8 GiB, macOS 26.3. Date: 2026-12-03.

## Passed

- Rust unit tests and `cargo clippy -- -D warnings`.
- Real engine with the 0.8B model: direct answer, thinking cap, Answer now, Stop keeps the partial answer.
- In the real window: launch, live answer, chats kept after restart, bold and bullets, Settings, close and reopen, sidebar open and collapsed.

Model memory needs come from `llama-fit-params -fitp on` (llama.cpp v1.1.0).

## Not verified

- First-run download and resume inside the app.
- Sustained memory pressure, crash recovery, and stepping down models.
- Thinking display and Answer now in the window; sidebar hover; Cmd+B.
- The 4B model, Windows, Intel Macs, other computers, and user tests.
- Signing, notarization, name, and trademark search.

## Known problems

- The window once went missing while the app ran. Not reproduced.
- The 0.8B model gives weak answers.
