# Conch

Private AI that lives on your computer.

A Tauri and Rust desktop app that bundles llama.cpp, picks a model that fits the computer, and keeps chats local. Built and tried on one Apple Silicon Mac so far.

## Download

Get the latest `.dmg` from [Releases](https://github.com/abdullahridwan/conch/releases/latest), open it and drag Conch into Applications. Needs a Mac with Apple Silicon (M1 or newer). The app is signed and notarized by Apple.

## Build

Needs Rust 1.92 or newer, Node, and cmake.

```bash
npm install
```

```bash
./scripts/build-engine.sh
```

```bash
npm run tauri build -- --bundles app
```

The app downloads its model on first open. See `LOCAL-AI-APP.md` for the plan and `TESTS.md` for what is and is not verified. Where they differ from the code (model sizing, memory limits, settings), the code is newer.
