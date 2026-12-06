# Releasing

Actions tab → **Release** → **Run workflow** → enter a version (e.g. `0.2.0`).

The workflow runs `fastlane mac release`, which bumps the version in `package.json`,
`tauri.conf.json`, `Cargo.toml` and `Cargo.lock`, commits to `main`, tags `vX.Y.Z`,
builds the llama.cpp engine and the app, signs and notarizes the DMG, and publishes a
GitHub release with the DMG attached.

Locally: `bundle exec fastlane mac release version:0.2.0` (add `skip_push:true` to stay local).

## Repo secrets (Settings → Secrets and variables → Actions)

| Secret | What |
| --- | --- |
| `APPLE_CERTIFICATE` | Developer ID Application cert exported as .p12, then `base64 -i cert.p12 \| pbcopy` |
| `APPLE_CERTIFICATE_PASSWORD` | Password you set when exporting the .p12 |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_API_ISSUER` | App Store Connect → Users and Access → Integrations → Issuer ID |
| `APPLE_API_KEY` | The API key's Key ID |
| `APPLE_API_KEY_P8` | Full contents of the `AuthKey_XXXX.p8` file |

Without the secrets the build still runs but produces an unsigned, un-notarized DMG.
If `main` is branch-protected, allow `github-actions[bot]` to push or the release commit will fail.
