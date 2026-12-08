//! Accounts: the one `Config`, one `Listing` per listed mint, and one
//! `PaidRecord` per receiver and mint.

use anchor_lang::prelude::*;

use crate::constants::WEEK_SECONDS;

/// The smart contract's settings, one at the PDA `["config"]`.
/// `initialize_config` creates it.
#[account]
pub struct Config {
    /// Lists mints, names the operator, pauses, and replaces itself.
    pub protocol_authority: Pubkey,
    /// Publishes balance roots.
    pub operator: Pubkey,
    /// Stops deposits, and withdrawals under a live root.
    pub paused: bool,
    /// The latest balance root; zero until the first is published.
    pub root: [u8; 32],
    /// `Clock::unix_timestamp` when `root` was published, or when the config
    /// was initialised if no root has been.
    pub root_published_at: i64,
    /// Canonical bump of the PDA.
    pub bump: u8,
}

impl Config {
    pub const LEN: usize = 8 // discriminator
        + 32                 // protocol_authority
        + 32                 // operator
        + 1                  // paused
        + 32                 // root
        + 8                  // root_published_at
        + 1; // bump

    /// The root is stale when MORE than `WEEK_SECONDS` have passed since it
    /// was published; exactly one week is still live (ADR-0002 §4).
    pub fn root_is_stale(&self, now: i64) -> bool {
        now.saturating_sub(self.root_published_at) > WEEK_SECONDS
    }
}

/// The protocol authority's admission of one mint, at the PDA `["listing", mint]`.
/// `add_listing` creates it together with the mint's Vault token account.
#[account]
pub struct Listing {
    /// The listed mint.
    pub mint: Pubkey,
    /// The mint's owner: classic SPL Token or Token-2022.
    pub token_program: Pubkey,
    /// Whether `deposit` accepts this mint.
    pub deposits_open: bool,
    /// Canonical bump of this PDA.
    pub bump: u8,
    /// Canonical bump of the Vault token account's PDA `["vault", mint]`.
    pub vault_bump: u8,
}

impl Listing {
    pub const LEN: usize = 8 // discriminator
        + 32                 // mint
        + 32                 // token_program
        + 1                  // deposits_open
        + 1                  // bump
        + 1; // vault_bump
}

/// What the Vault has paid one receiver in one mint, at the PDA
/// `["paid", receiver, mint]`. The first `withdraw` creates it; nothing closes
/// it, so a withdrawal pays an entry once (ADR-0005 §2).
#[account]
pub struct PaidRecord {
    /// Everything that has left the Vault to this receiver in this mint
    /// (ADR-0005 §4).
    pub paid: u64,
}

impl PaidRecord {
    pub const LEN: usize = 8 // discriminator
        + 8; // paid
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test assertions: a panic here IS the test failing."
)]
mod tests {
    use super::*;

    /// Size and field order, both written out, so a reorder or a resize fails
    /// here first.
    #[test]
    fn config_len_and_field_order() {
        assert_eq!(Config::LEN, 114);

        let config = Config {
            protocol_authority: Pubkey::new_from_array([0x11; 32]),
            operator: Pubkey::new_from_array([0x22; 32]),
            paused: true,
            root: [0x33; 32],
            root_published_at: 0x0102_0304_0506_0708,
            bump: 0xAB,
        };
        let mut bytes = Vec::new();
        config.try_serialize(&mut bytes).expect("serialize");

        assert_eq!(bytes.len(), Config::LEN);
        assert_eq!(&bytes[0..8], Config::DISCRIMINATOR);
        assert_eq!(&bytes[8..40], config.protocol_authority.as_ref());
        assert_eq!(&bytes[40..72], config.operator.as_ref());
        assert_eq!(bytes[72], 1);
        assert_eq!(&bytes[73..105], &config.root);
        assert_eq!(&bytes[105..113], &config.root_published_at.to_le_bytes());
        assert_eq!(bytes[113], config.bump);
    }

    #[test]
    fn listing_len_and_field_order() {
        assert_eq!(Listing::LEN, 75);

        let listing = Listing {
            mint: Pubkey::new_from_array([0x11; 32]),
            token_program: Pubkey::new_from_array([0x22; 32]),
            deposits_open: true,
            bump: 0xAB,
            vault_bump: 0xCD,
        };
        let mut bytes = Vec::new();
        listing.try_serialize(&mut bytes).expect("serialize");

        assert_eq!(bytes.len(), Listing::LEN);
        assert_eq!(&bytes[0..8], Listing::DISCRIMINATOR);
        assert_eq!(&bytes[8..40], listing.mint.as_ref());
        assert_eq!(&bytes[40..72], listing.token_program.as_ref());
        assert_eq!(bytes[72], 1);
        assert_eq!(bytes[73], listing.bump);
        assert_eq!(bytes[74], listing.vault_bump);
    }

    #[test]
    fn paid_record_len_and_field_order() {
        assert_eq!(PaidRecord::LEN, 16);

        let record = PaidRecord {
            paid: 0x0102_0304_0506_0708,
        };
        let mut bytes = Vec::new();
        record.try_serialize(&mut bytes).expect("serialize");

        assert_eq!(bytes.len(), PaidRecord::LEN);
        assert_eq!(&bytes[0..8], PaidRecord::DISCRIMINATOR);
        assert_eq!(&bytes[8..16], &record.paid.to_le_bytes());
    }

    /// Exactly one week after publication the root is live; one second more
    /// and it is stale. A clock behind the publication time is live.
    #[test]
    fn a_root_is_stale_strictly_after_one_week() {
        let config = Config {
            protocol_authority: Pubkey::default(),
            operator: Pubkey::default(),
            paused: false,
            root: [0; 32],
            root_published_at: 1_000,
            bump: 0,
        };
        assert!(!config.root_is_stale(1_000));
        assert!(!config.root_is_stale(1_000 + WEEK_SECONDS));
        assert!(config.root_is_stale(1_000 + WEEK_SECONDS + 1));
        assert!(!config.root_is_stale(0));
        assert!(config.root_is_stale(i64::MAX));
    }
}
