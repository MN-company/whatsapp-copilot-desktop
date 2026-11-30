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

The new CI workflow compiles the fork and publishes a source-specific web prerelease only after core tests and bundle checks. The current Vercel deployment remains the upstream baseline until a verified fork bundle is deployed. Calls, incoming AI answer, calendar setup, schedules, contact automations, persistent memory, and activity center remain unimplemented.

## Release gates
1. Pin compatible upstream/library revisions, build untouched upstream and fork on macOS ARM64.
2. Discover backend version and API contract, authenticate remote mode and assert single session ownership.
3. Wire native composer and test every outbound pathway for private commands, including unknown commands.
4. Implement provider setup and rule controls with fail-closed permissions; use mock services in CI.
5. Connect call/activity controls to backend; no real calls, messages, or calendar writes in automated tests.
6. Verify account isolation, credential redaction, reconnect, event ordering, upstream license notices, and signing/notarization for macOS distribution. Unofficial protocol risks remain; no anti-ban guarantee.


## Scoped native services branch

The client includes first-party backend connection settings, account identity handshake, a native call objective form, call status/end and uncertain-request reconciliation, explicit per-chat draft/approved-response modes, recurring daily time windows, provider status and an activity readout. These are implemented in source on feature/native-services, not released.

The server-side adapter is developed separately in the existing backend repository. It must be deployed and provisioned with a **separate** dedicated token and owner identity and a single exact HTTPS origin; the operator or MCP token is not accepted. Writes remain disabled until a distinct server flag is enabled. No credentials in public source or browser storage. The existing production backend remains unchanged.

Acceptance gates: full desktop and WASM builds; fixture-based UI tests (including existing drafts and chat/account switching); no-call identity and provider checks against an isolated backend; negative CORS/auth/account tests; policy window enforcement including DST and overnight; no unintended sends or calls. Only then publish a verified client artifact. Calendar writes, incoming AI call answer, persistent semantic memory and full MCP parity are not delivered by this branch.
