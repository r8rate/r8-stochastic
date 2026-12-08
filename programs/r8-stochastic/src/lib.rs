//! The smart contract of r8-stochastic: it holds receivers' money in the Vault
//! (ADR-0001, ADR-0002). Tables, rounds and the market-maker math stay on the
//! server; nothing here knows them.
//!
//! This slice is the Vault's intake, its controls and its payout:
//!
//! - `initialize_config` — the upgrade authority creates the `Config` once,
//!   naming the protocol authority and the operator; the week of ADR-0001 §6 runs
//!   from it until the first balance root.
//! - `add_listing`, `set_listing` — the protocol authority lists a mint, under
//!   either token program, and opens or closes it to deposits.
//! - `deposit` — anyone deposits for any receiver; the event carries what the
//!   Vault received.
//! - `set_paused`, `set_protocol_authority`, `set_operator` — the protocol authority's
//!   controls.
//! - `publish_root` — the operator publishes a balance root (ADR-0004).
//! - `withdraw` — anyone sends a receiver's entry and its proof, and the Vault
//!   pays `released − paid` to the receiver's associated token account
//!   (ADR-0005), and `(released + balance) − paid` under a stale root
//!   (ADR-0006).

use anchor_lang::prelude::*;

pub mod balance_root;
pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod security;
pub mod state;

pub use instructions::*;

// Two addresses, one per build: the default build carries the id a mainnet
// deploy would answer at; `--features devnet` carries the devnet one. A binary
// at the other cluster's address fails every instruction with 4100
// `DeclaredProgramIdMismatch`. Both ids are the owner's (ADR-0008, Anchor.toml).
#[cfg(not(feature = "devnet"))]
declare_id!("9QgzNNyDtxtjdB526LPimHFyzHbHA495wwR4h1K2nSN7");
#[cfg(feature = "devnet")]
declare_id!("GLEn8B6uvXEZ7bbY2qARSDafjmqD52SJVUNy3BvPaJjt");

#[program]
pub mod r8_stochastic {
    use super::*;

    /// Creates the one `Config` account, at the PDA `["config"]`: the
    /// protocol authority and the operator as given, not paused, a zero root, and
    /// `root_published_at` set to now, so the week of ADR-0001 §6 runs from
    /// initialisation until the first root. Runs once: a second call fails
    /// because the account exists.
    ///
    /// Signers: `upgrade_authority`, which must be the upgrade authority in
    /// this program's `ProgramData` (ADR-0002 §3), and `payer` (rent).
    ///
    /// Arguments: `protocol_authority`, `operator` — the two roles.
    ///
    /// Errors: `RemainingAccountsNotEmpty`, `NotUpgradeAuthority`, `ZeroKey`.
    /// Emits `ConfigInitialized`.
    pub fn initialize_config(
        ctx: Context<InitializeConfig>,
        protocol_authority: Pubkey,
        operator: Pubkey,
    ) -> Result<()> {
        handle_initialize_config(ctx, protocol_authority, operator)
    }

    /// Lists a mint: creates its `Listing` at `["listing", mint]`, open to
    /// deposits, and its Vault token account at `["vault", mint]` under the
    /// mint's own token program, owned by the `Config` PDA. A classic mint is
    /// admitted; a Token-2022 mint by r8-contracts' rules (ADR-0002 §1). Not
    /// stopped by the pause. A second listing of the same mint fails because
    /// the account exists.
    ///
    /// Signers: `protocol_authority`, and `payer` (rent).
    ///
    /// No arguments.
    ///
    /// Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`,
    /// `MintNotAMint`, `MintExtensionRefused`. Emits `ListingAdded`.
    pub fn add_listing(ctx: Context<AddListing>) -> Result<()> {
        handle_add_listing(ctx)
    }

    /// Opens or closes a listing to deposits; a closed listing can reopen.
    /// Withdrawals are never closed. Not stopped by the pause.
    ///
    /// Signers: `protocol_authority`.
    ///
    /// Arguments: `deposits_open`.
    ///
    /// Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`. Emits
    /// `ListingSet`.
    pub fn set_listing(ctx: Context<SetListing>, deposits_open: bool) -> Result<()> {
        handle_set_listing(ctx, deposits_open)
    }

    /// Moves `amount` from the depositor's token account into the mint's
    /// Vault for `receiver`, with `transfer_checked`. The receiver is credited
    /// with what the Vault received — its balance after less its balance
    /// before — so a transfer fee falls on the receiver (ADR-0001 §7). Refused
    /// while paused, while the listing is closed, and under a stale root
    /// (ADR-0002 §5).
    ///
    /// Signers: `depositor`, anyone.
    ///
    /// Arguments: `receiver` — whom the deposit is for; `amount` — what leaves
    /// the depositor's account.
    ///
    /// Errors, in this order: `RemainingAccountsNotEmpty`, `ZeroAmount`,
    /// `Paused`, `DepositsClosed`, `RootStale`, then `NothingReceived`.
    /// Emits `Deposited`.
    pub fn deposit(ctx: Context<Deposit>, receiver: Pubkey, amount: u64) -> Result<()> {
        handle_deposit(ctx, receiver, amount)
    }

    /// Sets the pause. Idempotent. A pause stops deposits, and nothing the
    /// protocol authority does (ADR-0002 §2).
    ///
    /// Signers: `protocol_authority`.
    ///
    /// Arguments: `paused`.
    ///
    /// Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`. Emits
    /// `PausedSet`.
    pub fn set_paused(ctx: Context<SetPaused>, paused: bool) -> Result<()> {
        handle_set_paused(ctx, paused)
    }

    /// Replaces the protocol authority, in one step (ADR-0001 §9).
    ///
    /// Signers: `protocol_authority`, the sitting one.
    ///
    /// Arguments: `protocol_authority` — the successor.
    ///
    /// Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`, `ZeroKey`.
    /// Emits `ProtocolAuthoritySet`.
    pub fn set_protocol_authority(
        ctx: Context<SetProtocolAuthority>,
        protocol_authority: Pubkey,
    ) -> Result<()> {
        handle_set_protocol_authority(ctx, protocol_authority)
    }

    /// Replaces the operator, in one step (ADR-0001 §9).
    ///
    /// Signers: `protocol_authority`.
    ///
    /// Arguments: `operator` — the new operator.
    ///
    /// Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`, `ZeroKey`.
    /// Emits `OperatorSet`.
    pub fn set_operator(ctx: Context<SetOperator>, operator: Pubkey) -> Result<()> {
        handle_set_operator(ctx, operator)
    }

    /// Publishes a balance root: replaces `config.root` and sets
    /// `root_published_at` to now, restarting the week of ADR-0001 §6. The
    /// same root again is allowed and moves the time (ADR-0004 §3). Not
    /// stopped by the pause (ADR-0002 §2).
    ///
    /// Signers: `operator`.
    ///
    /// Arguments: `root` — the 32-byte root (ADR-0003).
    ///
    /// Errors, in this order: `RemainingAccountsNotEmpty`, `NotOperator`,
    /// `ZeroRoot`, `RootStale` (the current root is stale). Emits
    /// `RootPublished`.
    pub fn publish_root(ctx: Context<PublishRoot>, root: [u8; 32]) -> Result<()> {
        handle_publish_root(ctx, root)
    }

    /// Pays a receiver's entry: proves `(receiver, mint, balance, released)`
    /// against the current root, then moves `released − paid` from the mint's
    /// Vault to the receiver's associated token account in that mint, and sets
    /// the paid record to `released`. Under a stale root the total is
    /// `released + balance` in place of `released` (ADR-0006). The token
    /// account and the paid record at `["paid", receiver, mint]` are created if
    /// missing, the sender paying the rent. Stopped by the pause under a live
    /// root only (ADR-0002 §2). A mint never listed fails on its missing
    /// `Listing` (ADR-0005).
    ///
    /// Signers: `sender`, anyone.
    ///
    /// Arguments: `balance`, `released` — the entry's amounts; `proof` — its
    /// siblings (ADR-0003 §3); `expected_root` — the root the proof was built
    /// against.
    ///
    /// Errors, in this order: `RemainingAccountsNotEmpty`, `RootReplaced`,
    /// `InvalidProof`, `Paused`, `PayoutOverflow`, `ReleasedBelowPaid`, then
    /// `NothingToWithdraw`. Emits `Withdrawn`.
    pub fn withdraw(
        ctx: Context<Withdraw>,
        balance: u64,
        released: u64,
        proof: Vec<[u8; 32]>,
        expected_root: [u8; 32],
    ) -> Result<()> {
        handle_withdraw(ctx, balance, released, proof, expected_root)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "test assertion: a panic here IS the test failing."
)]
mod program_id_tests {
    use std::str::FromStr;

    use anchor_lang::prelude::Pubkey;

    /// The cfg arm that compiled is the one this build is named for.
    #[test]
    fn the_build_declares_its_clusters_program_id() {
        #[cfg(not(feature = "devnet"))]
        let expected = "9QgzNNyDtxtjdB526LPimHFyzHbHA495wwR4h1K2nSN7";
        #[cfg(feature = "devnet")]
        let expected = "GLEn8B6uvXEZ7bbY2qARSDafjmqD52SJVUNy3BvPaJjt";
        assert_eq!(crate::ID, Pubkey::from_str(expected).unwrap());
    }
}
