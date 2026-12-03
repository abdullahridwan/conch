# Local AI for everyone: vision and build plan

Last updated: 2026-12-02. No product name has been chosen. Code identifiers use `localai` until then; it must not ship as the public name.

## How to use this file

Part 1 says what we are building. Part 2 says how, one step at a time.

If you are a model building this:

1. Read Part 1 and "Rules for the builder" before writing code.
2. Do the steps in order. Do not start a step until the previous step's **Done when** list passes.
3. Do not add features, settings, or dependencies that are not listed.
4. If a step fails, report the exact error. Do not skip it or fake the result.
5. Items marked **TEST** are assumptions. Measure them and record the result in `TESTS.md`.

---

# Part 1: Product vision

## The idea

**Private AI that lives on your computer. Nothing to figure out.**

Open the app, type, and get an answer. No account, no ads, no usage limits, and no internet after setup.

We are not promising that a small local model is as capable as Claude or ChatGPT. We are promising that it is private, free to use, and effortless.

## Who it is for

Everyday people, especially students and people hesitant about AI. They do not know what RAM, tokens, a GPU, or a model is, and should never need to.

## The product rule

**If the user has to make a technical decision, that is our bug.**

| Decision | Who makes it |
|---|---|
| Which model and size | App |
| GPU or CPU | App |
| How much memory and context | App |
| Whether to think | App |
| How to recover from a crash | App |
| What to ask, delete, or share | User |

## What is wrong with the alternatives

### First-hand experience

The founder tried Ollama, picked a model, and the computer became nearly unusable, with pixels glitching on screen. They deleted Ollama immediately.

The model, the computer, and the cause were not recorded, so **we cannot say Ollama caused it**. Memory or graphics overload is a plausible explanation, not a confirmed one. Either way, this is the experience our app must prevent: a person picked an option they were offered, and their computer suffered for it.

### What goes wrong

| Product | Problem for our user | Evidence |
|---|---|---|
| Ollama | User chooses a model without knowing what is safe | Founder experience |
| Ollama | Can split a model between CPU and GPU, which may be slow | [Ollama FAQ](https://github.com/ollama/ollama/blob/main/docs/faq.mdx) documents the split |
| LM Studio, Jan | Model names such as `Q4_K_M` confuse newcomers | [Search found reviewer reports, including this Jan review](https://dev.to/jovan_chan_9500711396d4e6/jan-ai-review-2026-13ei); **unverified** |
| Jan | Looks unattractive and unfriendly | Founder opinion |
| Hermes Agent | Built for power users; looks unfriendly | Founder opinion |
| Reasoning models | About 30 seconds of visible thinking before an answer | Founder experience |
| Local AI on Macs generally | Running out of shared GPU memory has been reported to crash the whole machine | [mlx-lm issue 883](https://github.com/ml-explore/mlx-lm/issues/883), a different tool on different hardware |

### What we do differently

- The user never sees a model list.
- Only models we tested can run.
- The app checks memory before loading a model and while it runs.
- If the computer is under pressure, our app gives way.
- Raw thinking never spills into the chat.

## Safety promise

**Our app must never make the computer unusable.** When speed, quality, and computer safety conflict, safety wins. Giving no answer is better than freezing someone's computer.

## Thinking

Hiding thinking does not make it faster, so we do both: think less, and hide what is left.

1. **Off by default.** Most everyday questions get a direct answer.
2. **On only when it helps,** such as math or multi-step problems. The app decides. Simple rules are enough for the MVP.
3. **Hidden while it happens.**
   - First 2 seconds: the moving logo
   - After 2 seconds: "Thinking it through"
   - After 10 seconds: "Still working on this", plus **Answer now**
4. **Collapsed afterward.** "Thought for 12 seconds", closed by default, opens on click.
5. **Capped.** At about 20 seconds on a typical supported computer, it stops thinking and answers.
6. **Always stoppable.** Stop works instantly, and a new message can interrupt it.

Never:

- Show fake progress, invented steps, or made-up percentages.
- Show raw reasoning by default.
- Generate AI summaries of the thinking.

The time limits are starting points to test with five users.

## Failures fix themselves

| Problem | App does | User sees |
|---|---|---|
| Model is too heavy | Uses a smaller one | A reply |
| Engine crashes | Restarts and retries once | A slight pause |
| Download drops | Resumes | Progress continues |
| Disk is nearly full | Picks a smaller model | Normal setup |
| Long chat | Trims the oldest messages sent to the model; keeps them on screen | Nothing |
| Computer under pressure | Stops, frees memory, retries smaller | A pause |
| Nothing can run safely | Stops | "This computer can't run the app safely yet." |
| No internet on first open | Waits and retries | "Connect to Wi-Fi once to finish." |

Never hide data loss. Never send chats to the cloud.

## MVP

Included:

- One window: chat history on the left, chat on the right
- New chat, send, stop, delete chat
- Automatic model choice and download
- Hidden, capped thinking
- Chats stored only on the computer
- A settings screen with exactly two items: appearance (System, Light, Dark) and delete all chats

Not included: accounts, model picker, cloud, files, voice, images, tools, web search, plugins, smart model routing, telemetry.

## Look and feel

Friendly through ease, serious through restraint. Flat colors, no gradients, no mascot or emoji.

| Use | Value |
|---|---|
| Frame and sidebar | `#CBD9F3` |
| Accent: Send, progress | `#FA3E63` |
| Text | `#1B2A4A` |
| User message | `#FFE8ED` |
| Input background | `#EEF3FC` |
| Chat panel | `#FFFFFF` |
| Corners | Panel 26 px, input 30 px, sidebar rows 14 px |
| Type | System font |
| Motion | 120 to 240 ms, transform and opacity only |

Dark colors are not designed yet. Until they are, hide the appearance setting and ship light mode only.

Do not put small white text on `#FA3E63`; its contrast with white is 3.5:1. Respect the reduced-motion setting.

Logo: three circles in a row. The first is split into three bands, the second into two, and the third is whole. Many decisions become one simple thing. It has had no trademark clearance.

Design reference: [private design canvas](https://claude.ai/artifact/SfdN7upiSG7w2c6uja4Tdd).

## Targets

| Measure | Target |
|---|---|
| Click to visible response | Under 100 ms |
| First answer word, model loaded, thinking off | Under 2 seconds on an 8 GB laptop |
| Thinking | About 20 seconds maximum |
| Computer freezes or graphics glitches | Zero |
| Technical words shown | Zero |

These are targets, not measurements.

## Research question

**Can a system choose the best local AI setup for an ordinary computer as well as an expert can?**

Compare our automatic choice with an expert's on speed, answer quality, and stability. Novelty is unverified. Routing between several small models is later work, because they compete for the same memory.

---

# Part 2: Implementation

## Decision: llama.cpp or Ollama?

**Bundle llama.cpp inside the app.** The user installs one app. They do not install Ollama, Python, drivers, or a terminal tool.

| | llama.cpp | Ollama |
|---|---|---|
| License | MIT | MIT |
| Fits inside our app | One `llama-server` program we start and stop | Its own app and background server |
| Control over memory and thinking | Direct, per launch and per request | Another layer in between |
| Ending thinking early | Documented API | Not checked |
| Easier for us | More setup | Less setup |
| Easier for the user | Yes | Only if already installed, or if we bundle its larger runtime |

We have not benchmarked them against each other, so **do not claim llama.cpp is faster**. We chose it for control and a one-step install.

## Verified facts

Checked 2026-12-02:

- Tauri stable on crates.io: 2.13.0.
- Tauri [sidecars](https://v2.tauri.app/develop/sidecar/) bundle programs with the app. Filenames must end in the target triple.
- The latest llama.cpp release was [v1.1.0](https://github.com/ggml-org/llama.cpp/releases/tag/v1.1.0). It is MIT licensed, and static builds use `-DBUILD_SHARED_LIBS=OFF`.
- The [llama-server documentation](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) describes per-request `chat_template_kwargs` and `reasoning_control`, and `POST /v1/chat/completions/control` with action `reasoning_end`.
- `--fit` defaults to on, but **the same documentation says host CPU memory is assumed to be unlimited**. It will not protect the computer by itself, and it changes only settings we leave unset.
- [Qwen3.5-4B](https://huggingface.co/Qwen/Qwen3.5-4B), 2B, and 0.8B are Apache 2.0. The 4B thinks by default and can be told not to.

The documentation was read from the main branch. **TEST** that v1.1.0 has every flag and endpoint used here.

### Candidate models

All are Q4_K_M files from the third-party `unsloth` repositories. Pin these exact revisions and hashes.

| ID | Repository and file | Revision | Bytes | SHA-256 |
|---|---|---|---|---|
| `large` | `unsloth/Qwen3.5-4B-GGUF` / `Qwen3.5-4B-Q4_K_M.gguf` | `e87f176479d0855a907a41277aca2f8ee7a09523` | 2740937888 | `00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4` |
| `medium` | `unsloth/Qwen3.5-2B-GGUF` / `Qwen3.5-2B-Q4_K_M.gguf` | `f6d5376be1edb4d416d56da11e5397a961aca8ae` | 1280835840 | `aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223` |
| `small` | `unsloth/Qwen3.5-0.8B-GGUF` / `Qwen3.5-0.8B-Q4_K_M.gguf` | `6ab461498e2023f6e3c1baea90a8f0fe38ab64d0` | 532517120 | `bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517` |

URL pattern: `https://huggingface.co/{repository}/resolve/{revision}/{file}`

**TEST** answer quality. If `small` is not useful, remove it rather than ship bad answers.

## Stack

| Part | Choice |
|---|---|
| App | Tauri 2 and Rust |
| Screen | TypeScript, HTML, and CSS with Vite; no UI framework |
| Engine | Bundled `llama-server` |
| Chats | SQLite through `rusqlite` with `bundled` |
| HTTP | `reqwest` with streaming |
| Hardware facts | `sysinfo` |

Build for the development Mac first, then Windows.

## Rules for the builder

1. All engine, file, network, and database work is in Rust. The screen only calls Tauri commands and listens for events.
2. The engine listens only on `127.0.0.1`, on a free port, with a new random API key each launch.
3. Never log chat text or thinking text.
4. Only one generation at a time.
5. Pin dependency versions and commit the lockfiles.
6. Render model output as text. Never insert it as HTML.
7. Errors shown to users come only from the list in Step 11.
8. Do not test overload by exhausting a real computer's memory. Use simulated readings.

## File layout

```text
localai/
  index.html
  src/
    main.ts          screen setup and events
    api.ts           typed Tauri calls
    chat.ts          chat rendering
    styles.css
  src-tauri/
    tauri.conf.json
    capabilities/default.json
    binaries/        llama-server sidecar
    src/
      main.rs
      lib.rs         app setup, commands, shutdown
      state.rs       shared state
      hardware.rs    memory and disk readings
      policy.rs      model choice; pure functions
      models.rs      pinned model list
      download.rs    resume and verify
      engine.rs      start, health, stop
      guard.rs       live safety checks
      chat.rs        requests and streaming
      thinking.rs    when to think; timers
      store.rs       SQLite
      errors.rs      user-facing messages
  TESTS.md
```

## Step 1: Create the app

1. Run `npm create tauri-app@latest` and choose name `localai`, TypeScript, npm, Vanilla.
2. Set one window: 1280 by 800, minimum 720 by 520.
3. Add Rust crates: `tauri-plugin-shell`, `tokio`, `reqwest` (feature `stream`), `serde`, `serde_json`, `sysinfo`, `rusqlite` (feature `bundled`), `sha2`, `uuid`, `futures-util`, `thiserror`, `tokio-util`.
4. Give the screen only `core:default`. Do not grant it shell permissions; Rust starts the engine.
5. Set a content security policy with no remote scripts or connections. Allow Tauri IPC.

**Done when**

- [ ] `npm run tauri dev` opens the window.
- [ ] `npm run build`, `cargo check`, and `cargo clippy -- -D warnings` pass.

## Step 2: Prove the engine

Do this before building screens. It decides whether the plan works.

1. Build the pinned engine:

```bash
git clone --branch v1.1.0 --depth 1 https://github.com/ggml-org/llama.cpp
```

```bash
cmake -S llama.cpp -B llama.cpp/build -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DCMAKE_BUILD_TYPE=Release
```

```bash
cmake --build llama.cpp/build --target llama-server --config Release -j 4
```

2. Run `otool -L` on the Mac binary. It must not depend on files outside macOS.
3. Run it with `--help` and check every flag used in Step 6.
4. Using `small`, start it by hand with the Step 6 arguments.
5. Send one request with thinking off. Confirm there is no reasoning output.
6. Send one with thinking on and `reasoning_control: true`. Read the streamed `id`, call the control endpoint, and confirm an answer follows.
7. Repeat 5 and 6 with `medium` and `large` only on a computer that Step 4's policy says can hold them.

**Done when**

- [ ] The engine runs as one self-contained program.
- [ ] Thinking off works for every model we keep.
- [ ] Ending thinking early works, or `TESTS.md` says it does not and Step 8's fallback is the plan.

If the static build fails, report it. Do not ask users to install libraries.

## Step 3: Bundle the engine

1. Get the target with `rustc --print host-tuple`.
2. Copy the program to `src-tauri/binaries/llama-server-{target}` (add `.exe` on Windows).
3. Add to `tauri.conf.json`:

```json
{ "bundle": { "externalBin": ["binaries/llama-server"] } }
```

4. Start it from Rust with `app.shell().sidecar("llama-server")`.
5. Include the llama.cpp MIT license and Qwen Apache 2.0 license in the app.

**Done when**

- [ ] A packaged build starts the bundled engine on a Mac without developer tools.

## Step 4: Choose a safe model

Write `policy.rs` as pure functions with unit tests.

```text
GIB          = 1024^3
reserve      = max(4 GiB, 40% of total memory)
hard_limit   = total memory - reserve
need(model)  = model file size + 1.75 GiB

eligible if:
  need <= hard_limit
  need <= available memory now - 1.5 GiB
  before download: free disk >= file size + 2 GiB

choose the largest eligible model
if none is eligible, return Unsupported
```

Two separate choices:

- **At install:** use total memory and disk only, so a busy moment does not force a poor permanent choice.
- **At every load:** also check available memory. If the installed model fails, try a smaller downloaded one. If there is none, download the next smaller one when disk allows.

Ignore the user's GPU when estimating memory. This is deliberately cautious. **TEST** the constants on real computers.

Expected install choices, by total memory:

| Memory | Result |
|---|---|
| 4 GiB | Unsupported |
| 8 GiB | `medium` |
| 16 GiB | `large` |
| 32 GiB | `large` |

**Done when**

- [ ] Unit tests cover every row, low disk, low available memory, and zero readings.
- [ ] No failed reading can cause a larger model to be chosen.

## Step 5: Download

1. Save to the Tauri app data folder as `{id}.gguf.part`.
2. Resume with an HTTP `Range` header. If the server returns 200 instead of 206, start over.
3. Retry after 1, 2, 4, 8, then every 15 seconds. Continue until success or app close.
4. Check byte count and SHA-256. Rename to `{id}.gguf` only if both match. Otherwise delete the part file and retry once from zero.
5. Emit `setup_progress` with bytes done and total. Use real bytes only.
6. Save the first question locally and answer it when ready.

**Done when**

- [ ] Closing mid-download and reopening resumes.
- [ ] A changed byte is rejected.
- [ ] A question typed during setup is answered afterward.

## Step 6: Run the engine

Start it with:

```text
-m {model path}
--host 127.0.0.1
--port {free port}
--api-key {random key}
-c {4096 under 12 GiB memory, otherwise 8192}
-np 1
-ngl auto
-fit on
-t {max(1, physical cores / 2)}
--no-ui
--reasoning-format deepseek
--reasoning-budget 2048
--sleep-idle-seconds 600
```

1. Poll `GET /health` every 200 ms, for at most 90 seconds. Use the guard from Step 7 during loading.
2. Start it at low process priority where the OS allows. **TEST** this.
3. On an unexpected exit, restart once at the same size, then once smaller, then stop.
4. Kill it on app exit. Save the process ID, and on next launch clean up only a process confirmed to be our own engine.

The API key on the command line can be visible to other programs on the same account. Use `--api-key-file` with owner-only permissions if **TEST** confirms it works.

**Done when**

- [ ] Requests without the key fail.
- [ ] Quitting or force-quitting leaves no engine after the next launch.
- [ ] Killing the engine recovers without a technical message.

## Step 7: Protect the computer

Build this before the chat screen.

1. Read memory every second while loading or generating, and every 10 seconds when idle.
2. Use these starting limits:

| Level | Available memory | Action |
|---|---|---|
| Normal | Above 15% and above 1.5 GiB | Continue |
| Caution | Below either | Start no new thinking |
| Critical | Below 8% or below 0.75 GiB, two readings in a row | Stop generation and kill the engine |

3. After Critical, wait until Normal for 10 seconds. Then load the next smaller model and retry the message once.
4. After two Critical events in one session, do not restart until the user sends another message. Keep the smaller model for that session.
5. Write `running=true` before loading and clear it on clean exit. If it is still set at launch, assume a crash and use the next smaller model.
6. Kill the engine if loading takes over 90 seconds or the first word takes over 60.

macOS "available memory" is approximate, and memory readings may miss graphics problems. **TEST** on at least one 8 GB Mac and one 8 GB Windows laptop before calling the app safe.

**Done when**

- [ ] Tests with simulated readings cover every level and transition.
- [ ] Critical kills the engine within 3 seconds in simulation.
- [ ] A previous crash causes a smaller choice.

## Step 8: Chat and thinking

### Request

Send `POST /v1/chat/completions`:

```json
{
  "messages": [],
  "stream": true,
  "max_tokens": 4096,
  "temperature": 0.7,
  "top_p": 0.8,
  "top_k": 20,
  "presence_penalty": 1.5,
  "chat_template_kwargs": { "enable_thinking": false },
  "reasoning_control": false
}
```

These sampling values come from the Qwen3.5-4B card for non-thinking use. With thinking, use `temperature` 1.0, `top_p` 0.95, and set both thinking fields to true.

System message: `You are a helpful assistant. Answer clearly and briefly. Say when you are not sure.`

Trim the oldest complete turns to fit the context, always keeping the system message and latest user message. Reserve room for the answer, and reduce `max_tokens` if needed. Never send old thinking back.

### When to think

`should_think(text, memory_level)` returns true only when memory is Normal and one of these matches, ignoring case:

- Two or more numbers plus `+`, `*`, `/`, `=`, `%`, "calculate", "how many", or "how much"
- "solve", "prove", "equation", "probability"
- "step by step", "work through"
- "compare" plus two or more conditions joined by "and", "but", or commas
- "plan" or "schedule" plus two or more numbers or dates

Otherwise false. Keep the rules in one function with tests.

### Streaming

- `reasoning_content` goes to the thinking buffer. Never emit it to the normal answer.
- `content` goes to the answer.
- Batch screen updates to about 30 per second.
- The thinking timer starts at request start, so waiting is never hidden from the user.

### Ending thinking

1. The cap is 20 seconds from the first reasoning piece. **Answer now** does the same thing on demand.
2. Send:

```json
{ "id": "the streamed completion id", "action": "reasoning_end" }
```

to `/v1/chat/completions/control`, with the API key.

3. If `success` is false or no answer begins in 3 seconds, cancel and resend with thinking off.
4. The 2048-token budget is a second limit.

### Stop

1. Stop uses a cancellation token and drops the HTTP stream. The screen changes immediately.
2. Confirm the engine stopped working. If it has not after 2 seconds, restart it.
3. Sending a new message while one is running stops the old one first.
4. Keep partial answers. Mark them stopped.
5. Use a generation ID on every event, and ignore events from old generations.

**Done when**

- [ ] "What can I cook with eggs?" does not think.
- [ ] "Solve 3x + 7 = 22" does.
- [ ] Reasoning never appears in the answer.
- [ ] The cap, Answer now, and fallback all lead to an answer.
- [ ] Stop and interrupt work during loading, thinking, and answering.

## Step 9: Store chats

Use SQLite in the app data folder, with foreign keys and WAL on:

```sql
CREATE TABLE chats (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE messages (
  id TEXT PRIMARY KEY,
  chat_id TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user','assistant')),
  content TEXT NOT NULL,
  thinking TEXT,
  thinking_ms INTEGER,
  status TEXT NOT NULL CHECK (status IN ('complete','streaming','stopped','failed')),
  created_at INTEGER NOT NULL
);
CREATE INDEX messages_by_chat ON messages(chat_id, created_at);
```

Save the user message before generating. Save partial answers every second. On launch, change `streaming` to `stopped`. The title is the first 40 characters of the first message; do not use AI.

Thinking is stored so the collapsed line can open. It is deleted with the chat.

**Done when**

- [ ] Force-quitting loses at most about one second of answer.
- [ ] Deleting a chat deletes its messages and thinking.

## Step 10: Commands and events

Commands:

| Command | Input | Output |
|---|---|---|
| `get_status` | none | setup, loading, ready, busy, or unsupported |
| `list_chats` | none | chats |
| `get_messages` | chat ID | messages without thinking text |
| `get_thinking` | message ID | text |
| `send_message` | optional chat ID, text | chat ID, generation ID |
| `stop` | generation ID | none |
| `answer_now` | generation ID | none |
| `delete_chat` | chat ID | none |
| `delete_all_chats` | none | none |

Events, each with a generation ID where relevant: `setup_progress`, `status_changed`, `thinking_started`, `answer_delta`, `message_finished`, `message_failed`.

Limit a message to 8,000 characters. Reject empty text. Validate IDs in Rust.

**Done when**

- [ ] Types match in Rust and TypeScript.
- [ ] No event contains raw thinking.

## Step 11: Screen

Match the design canvas.

1. Sidebar: New chat, chat list, logo, settings.
2. Chat: messages, message box, one Send button that becomes Stop.
3. Deleting a chat or all chats asks for confirmation.
4. Enter sends. Shift+Enter adds a line.
5. Follow the thinking text and timing in Part 1 exactly.
6. "Thought for N seconds" is a button, closed by default. Load its text only when opened.
7. Auto-scroll only if the user is already at the bottom.
8. All controls work by keyboard, have labels, and are at least 44 px.

Allowed messages:

| Case | Text |
|---|---|
| Setup | "Getting ready. This only happens once." |
| Offline setup | "Connect to Wi-Fi once to finish." |
| Disk full | "Free up some space on this computer to finish." |
| Unsupported | "This computer can't run the app safely yet." |
| Answer failed | "Something went wrong. Try again." |
| Chat too large | "That message is too long. Try a shorter one." |
| Delete | "Delete this chat? This can't be undone." |
| Delete all | "Delete all chats? This can't be undone." |

**Done when**

- [ ] None of these appear in the screen text: model, RAM, token, GPU, context, engine, server.
- [ ] The app works with reduced motion and by keyboard.

## Step 12: Test with people

Automated:

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

```bash
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

```bash
npm run build
```

By hand, on an 8 GB Mac and an 8 GB Windows laptop with a browser open, record:

- Time to first word, five tries
- Lowest available memory
- Any lag, glitch, freeze, or heat complaint
- Thinking time and whether the cap worked

Then give five non-technical people ten everyday tasks without help. Record tasks finished, places they got stuck, whether they waited through thinking, and whether they would use it again.

**Done when**

- [ ] Zero freezes or graphics glitches.
- [ ] Everyone gets a first answer without help.
- [ ] At least three of five would use it again. If not, revisit the model or audience before adding features.

## Step 13: Release

1. Choose the final name and replace `localai` and the app identifier.
2. Complete a trademark search for name and logo.
3. Sign and notarize the Mac app. Sign the Windows app. These need the owner's accounts.
4. Run Steps 2, 3, 7, and 12 again on Windows. Decide between CPU and Vulkan engine builds from test results.
5. Recheck licenses and model hashes.
6. Add signed updates only after the base app is stable. Keep the previous version available for rollback.

## Open questions

| Question | Settled by |
|---|---|
| Does v1.1.0 support every flag here? | Step 2 |
| Does the static engine build run alone? | Steps 2 and 3 |
| Are answers from these models good enough? | Step 12 |
| Are the memory limits right? | Steps 7 and 12 |
| Is 20 seconds the right cap? | Step 12 |
| Product name | Owner |
| Dark colors | Owner and designer |
