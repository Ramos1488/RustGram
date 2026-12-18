# RustGram

Fast, open-source Telegram desktop client written in Rust (egui + [grammers](https://github.com/Lonami/grammers), MTProto). Works through the regular Telegram servers.

## Features (v0.1)
- Login: phone, code, 2FA
- Chat list, history, sending and receiving messages
- 👻 **Ghost mode**: no read receipts, no typing, appears offline
- 🎥 **Streamer mode**: hides names, phone number and message text (text shows on hover)
- ✔ **Rust Verified**: badge shown inside RustGram for IDs in `src/settings.rs` (client-side only, not an official Telegram verification)

## Build
1. Get `api_id` / `api_hash` at https://my.telegram.org
2. Set `RUSTGRAM_API_ID` and `RUSTGRAM_API_HASH`
3. `cargo run --release`

The `.exe` is built by GitHub Actions: push a tag like `v0.1.0` and download `rustgram.exe` from Releases.

## License
MIT. RustGram is an independent client and is not affiliated with Telegram.
