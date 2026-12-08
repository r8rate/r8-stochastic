//! Seeds and the one time constant.

/// The `Config` PDA: `["config"]`.
pub const CONFIG_SEED: &[u8] = b"config";

/// A mint's `Listing` PDA: `["listing", mint]`.
pub const LISTING_SEED: &[u8] = b"listing";

/// A mint's Vault token account, a PDA: `["vault", mint]`.
pub const VAULT_SEED: &[u8] = b"vault";

/// A receiver's paid record in one mint, a PDA: `["paid", receiver, mint]`.
pub const PAID_SEED: &[u8] = b"paid";

/// The age past which a balance root is stale, in seconds of
/// `Clock::unix_timestamp` (ADR-0001 §6, ADR-0002 §4). A constant: it changes
/// only by an upgrade.
pub const WEEK_SECONDS: i64 = 7 * 86_400;
