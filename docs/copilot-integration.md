# WhatsApp Copilot Desktop

This fork preserves Oxidezap's MIT-licensed GPUI interface and its modular Rust workspace. Upstream: https://github.com/oxidezap/client. Copilot backend: https://github.com/MN-company/whatsapp-copilot.

## Session ownership
Local mode keeps the upstream daemon and SQLite. Remote mode must use the existing Copilot account session through authenticated, versioned RPC and event streaming; it must not start another linked-device login automatically. The upstream daemon's local browser bridge is not a public remote API. Do not expose it directly. Verify the backend's current deployed version and wire/API compatibility before implementation (public backend README describes V11).

## Native UI plan
- Settings: connection profile, WhatsApp pairing/state, Gemini API credentials/model, iCloud app-specific credentials and calendars, Google OAuth, diagnostics and disconnect. Store secrets in OS keychain or encrypted server storage, never repo/logs. Per-account isolation.
- Composer: call core::copilot_commands::parse before every send pathway; recognized commands and rejected inputs never call send. Native command palette; results live privately outside message timeline. Insert draft only by explicit action; actual send remains separate. Test Enter, click, paste, keyboard shortcuts, unknown commands, offline, attachments and quoted replies.
- Chat header: native automation menu with inherited/disabled/draft/auto settings, categories, schedules with explicit time zone, and pause. Server validates rules; default disabled.
- Call button: native goal popover, preview recipient and authorized tools, explicit start. Incoming answer with AI only when voice capability is confirmed. Show call status and summary from real events; never fake a result.
- Activity: native timeline of actual backend automation events, approvals and call results; no synthetic counts in production.
- Keep upstream widgets, typography, theme, chat layout and navigation. No DOM extension or floating overlay.

## Status
First-party implementation; no plugin ABI changes. The fork contains a native Settings → Copilot pane, per-session personal Gemini key and model, synthetic provider probe, private inline result view above the composer, and /ask /summary /reply /rewrite /translate commands. Ordinary loaded text only; no direct send operation in the assistant. The parser and prompt builder passed 16 isolated tests; nine RPC tests passed earlier. The complete application, HTTP transport, real provider requests and pairing still require verification.

The personal-key flow is a development fallback independent of the existing backend: no shared API key in the bundle, no key persisted in browser storage, no key in a URL. Explicit commands disclose up to 30 loaded text messages to Google Gemini. For a public hosted release, prefer a per-account authenticated server-side provider configuration. Direct browser CORS and provider behavior have not been qualified. The existing MCP adapter is not yet attached to the UI; do not assume the same WhatsApp identity is connected in local and remote sessions.

The new CI workflow compiles the fork and publishes a source-specific web prerelease only after core tests and bundle checks. The Vercel production alias now serves the integrated-services alpha built from commit 4e28d491e72e, not the upstream baseline. Actual calls, external calendar authorization, live provider qualification and pairing remain end-to-end gates.

## Release gates
1. Pin compatible upstream/library revisions, build untouched upstream and fork on macOS ARM64.
2. Discover backend version and API contract, authenticate remote mode and assert single session ownership.
3. Wire native composer and test every outbound pathway for private commands, including unknown commands.
4. Implement provider setup and rule controls with fail-closed permissions; use mock services in CI.
5. Connect call/activity controls to backend; no real calls, messages, or calendar writes in automated tests.
6. Verify account isolation, credential redaction, reconnect, event ordering, upstream license notices, and signing/notarization for macOS distribution. Unofficial protocol risks remain; no anti-ban guarantee.


## Scoped native services branch

The client includes first-party backend connection settings, account identity handshake, a native call objective form, call status/end and uncertain-request reconciliation, explicit per-chat draft/approved-response modes, recurring daily time windows, provider status and an activity readout. These are compiled and released in the integrated-services alpha. The client also provides private /recall and /stickers, server-side draft generation, incoming offer checks and explicit AI acceptance.

The server-side adapter is developed separately in the existing backend repository. It must be deployed and provisioned with a **separate** dedicated token and owner identity and a single exact HTTPS origin; the operator or MCP token is not accepted. Writes remain disabled until a distinct server flag is enabled. No credentials in public source or browser storage. The tested private RC6 backend revision b13e8bbaff1d was selected for the Railway staging service used by the existing account; deployment preserves the existing /data/v12 volume. Verify deployment completion, session identity and provider access before enabling operational use.

Acceptance gates: full desktop and WASM builds; fixture-based UI tests (including existing drafts and chat/account switching); no-call identity and provider checks against an isolated backend; negative CORS/auth/account tests; policy window enforcement including DST and overnight; no unintended sends or calls. Only then publish a verified client artifact. External calendar writes, single shared WhatsApp session ownership, full MCP behavioral parity and automated live provider qualification are not delivered by this branch. Incoming AI acceptance is wired to the exact offer and requires explicit confirmation. RC6 memory and sticker lookup are preview-only.


## Integrated alpha — 2026-12-01

- Web: https://whatsapp-copilot-client.vercel.app (build-info.json identifies the exact released commit). Release: https://github.com/MN-company/whatsapp-copilot-desktop/releases/tag/copilot-web-alpha-4e28d491e72e. 42 core tests and WASM asset validation succeeded. The archive is 22,207,462 bytes; it is checksum-pinned at deployment.
- Private RC6 backend: 54 tests passed, including five dedicated API tests; client transport is allowlisted, identity-bound, exact-origin CORS, distinct credentials, and no generic send path. Railway rollouts must be checked separately.
- Connect the client: first link your WhatsApp account. In Settings → Copilot services enter the HTTPS origin of your private backend and its **V12_CLIENT_TOKEN**, obtained privately from your own server configuration. Never use your MCP/operator token, share it in chat, or bundle it. Click Verify identity and connect. A separate local linked-device session is still needed; this is not remote-session mode. In the next source revision the verified origin and model are remembered without storing credentials; it must pass full build qualification before publication.
- iCloud and Google Calendar require actual account configuration/consent. Gemini Live synthetic probe must succeed before calling real contacts; the previous probe reported setup_failed. No real messages, calls or calendar writes were used as qualification tests.
- Native macOS ARM64 and Windows x64 builds, smoke-test workflow and first-frame/size measurement are in Actions. These do not imply signing/notarization or production readiness; inspect each result.
- Resource sample: Railway 24-hour backend peak RAM 128 MB, current 62.5 MB; peak CPU 0.083 cores; disk peak 145 MB. These are service observations across deployments, not loaded-client benchmarks. Record post-release baselines separately.
- For stickers, use explicit owner-approved exact source messages, retain original WebP, deduplicate by hash, use semantic search only when indexed. Never auto-send. The old ChatGPT connector schema may reject kind=sticker even when server discovery reports support; refresh the connector catalog. Do not retry failed downloads blindly.
