use std::sync::{atomic::AtomicBool, Arc};

/// Telegram user IDs that get the "Rust Verified" badge inside RustGram.
/// The badge is client-side only: it is shown by RustGram, not by Telegram.
/// Forks can add their own IDs here.
pub const RUST_VERIFIED_IDS: &[i64] = &[2118555832];

pub fn is_rust_verified(user_id: i64) -> bool {
    RUST_VERIFIED_IDS.contains(&user_id)
}

#[derive(Clone, Default)]
pub struct Modes {
    /// Ghost mode: no "read" receipts, no typing, appear offline.
    pub ghost: Arc<AtomicBool>,
}
