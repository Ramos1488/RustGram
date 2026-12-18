# RustGram

Fast, open-source Telegram desktop client written in Rust (egui + [grammers](https://github.com/Lonami/grammers), MTProto). Works through the regular Telegram servers.

## Features (v0.1)
- Login: phone, code, 2FA
- Chat list, history, sending and receiving messages
- 👻 **Ghost mode**: no read receipts, no typing, appears offline
- 🎥 **Streamer mode**: hides names, phone number and message text (text shows on hover)
- ✔ **Rust Verified**: badge shown inside RustGram for IDs in `src/settings.rs` (client-side only, not an official Telegram verification)

## Download
Grab `RustGram-windows.zip` from [Releases](../../releases), unzip, run `RustGram.exe`.

## Build from source
1. Get `api_id` / `api_hash` at https://my.telegram.org
2. Set `RUSTGRAM_API_ID` and `RUSTGRAM_API_HASH`
3. `cargo run --release`

## Releases (maintainers)
Add repository secrets `RUSTGRAM_API_ID` and `RUSTGRAM_API_HASH` (Settings → Secrets and variables → Actions). They are baked into the exe at build time.
Push a tag (`git tag v0.1.0 && git push origin v0.1.0`) and GitHub Actions publishes `RustGram-windows.zip` with the ready exe.

## License
MIT. RustGram is an independent client and is not affiliated with Telegram.
