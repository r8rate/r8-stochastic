//! The one flat error enum.
//!
//! **Variant ORDER is the code assignment**: the first variant is Anchor's
//! default base, 6000. Codes are append-only AFTER the first deploy — never
//! renumber, reorder or reuse. Nothing is deployed yet.

use anchor_lang::prelude::*;

#[error_code]
pub enum R8StochasticError {
    /// Every instruction declares all the accounts it reads; a transaction
    /// that passes more is refused.
    #[msg("remaining accounts are not accepted")]
    RemainingAccountsNotEmpty,
    /// `initialize_config` was not signed by the upgrade authority named in
    /// the program's `ProgramData` (ADR-0002 §3).
    #[msg("signer is not the program's upgrade authority")]
    NotUpgradeAuthority,
    /// a protocol-authority instruction was not signed by `config.protocol_authority`.
    #[msg("signer is not the protocol authority")]
    NotProtocolAuthority,
    /// The account passed as a Token-2022 mint is not one: the multisig
    /// length, or an account-type byte other than Mint.
    #[msg("account is not a mint")]
    MintNotAMint,
    /// A Token-2022 mint carries an extension the listing refuses, or its
    /// extension region cannot be read (ADR-0002 §1).
    #[msg("mint carries an extension the listing refuses")]
    MintExtensionRefused,
    /// The smart contract is paused.
    #[msg("paused")]
    Paused,
    /// The mint's listing is closed to deposits.
    #[msg("listing is closed to deposits")]
    DepositsClosed,
    /// The balance root is stale: a deposit could never be released
    /// (ADR-0002 §5).
    #[msg("balance root is stale")]
    RootStale,
    /// A deposit of zero.
    #[msg("amount is zero")]
    ZeroAmount,
    /// The Vault's balance did not grow across the transfer.
    #[msg("vault received nothing")]
    NothingReceived,
    /// The protocol authority or the operator named is `Pubkey::default()`
    /// (ADR-0002 §6).
    #[msg("a role cannot be the zero key")]
    ZeroKey,
    /// `publish_root` was not signed by `config.operator`.
    #[msg("signer is not the operator")]
    NotOperator,
    /// `publish_root` was given a root of zero, the state before the first
    /// root (ADR-0004 §2).
    #[msg("a root cannot be zero")]
    ZeroRoot,
    /// `withdraw`'s `expected_root` is not the current root: the transaction
    /// was built for a replaced root (ADR-0005 §6).
    #[msg("the root the withdrawal was built for has been replaced")]
    RootReplaced,
    /// The entry and its proof do not fold to the current root (ADR-0005 §6,
    /// ADR-0003 §3).
    #[msg("the entry does not prove against the root")]
    InvalidProof,
    /// The entry's `released` — under a stale root, `released + balance` — is
    /// below what the Vault has already paid the receiver in that mint
    /// (ADR-0005 §6, ADR-0006 §3).
    #[msg("released is below what has been paid")]
    ReleasedBelowPaid,
    /// The payout, `released − paid` — under a stale root,
    /// `(released + balance) − paid` — is zero (ADR-0005 §6, ADR-0006 §3).
    #[msg("nothing to withdraw")]
    NothingToWithdraw,
    /// Under a stale root, the entry's `released + balance` overflows `u64`
    /// (ADR-0006 §2).
    #[msg("released plus balance overflows")]
    PayoutOverflow,
}
