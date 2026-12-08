//! Events, emitted with `emit_cpi!`: the payload travels as inner-instruction
//! data on a self-CPI, never as a log line. The log buffer is 10 KB and an
//! earlier instruction can fill it, which drops later `emit!` payloads.

use anchor_lang::prelude::*;

/// `initialize_config` created the `Config`. `initialized_at` is the
/// `Clock::unix_timestamp` the week of ADR-0001 §6 runs from.
#[event]
pub struct ConfigInitialized {
    pub protocol_authority: Pubkey,
    pub operator: Pubkey,
    pub initialized_at: i64,
}

/// `add_listing` listed a mint and created its Vault token account.
#[event]
pub struct ListingAdded {
    pub mint: Pubkey,
    pub token_program: Pubkey,
    pub vault: Pubkey,
}

/// `set_listing` opened or closed a listing to deposits.
#[event]
pub struct ListingSet {
    pub mint: Pubkey,
    pub deposits_open: bool,
}

/// `set_paused` set the pause.
#[event]
pub struct PausedSet {
    pub paused: bool,
}

/// `set_protocol_authority` replaced the protocol authority.
#[event]
pub struct ProtocolAuthoritySet {
    pub previous: Pubkey,
    pub protocol_authority: Pubkey,
}

/// `set_operator` replaced the operator.
#[event]
pub struct OperatorSet {
    pub previous: Pubkey,
    pub operator: Pubkey,
}

/// `deposit` credited `receiver` with what the Vault received: the growth of
/// the Vault's own balance, after any transfer fee of the mint.
#[event]
pub struct Deposited {
    pub receiver: Pubkey,
    pub mint: Pubkey,
    pub depositor: Pubkey,
    pub received: u64,
}

/// `publish_root` replaced the balance root. `published_at` is the
/// `Clock::unix_timestamp` the week of ADR-0001 §6 now runs from.
#[event]
pub struct RootPublished {
    pub root: [u8; 32],
    pub previous: [u8; 32],
    pub published_at: i64,
}

/// `withdraw` paid `amount` from the Vault to the receiver's associated token
/// account. `total_paid` is the receiver's total paid in that mint after it, so an
/// indexer that missed an event recovers from the next (ADR-0005 §7).
#[event]
pub struct Withdrawn {
    pub receiver: Pubkey,
    pub mint: Pubkey,
    pub amount: u64,
    pub total_paid: u64,
}
