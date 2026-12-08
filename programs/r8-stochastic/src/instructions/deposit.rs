//! `deposit(receiver, amount)` — anyone moves `amount` of a listed mint into
//! its Vault for any receiver (ADR-0001 §7). The receiver is credited with what
//! the Vault received, measured on the Vault's own balance, so a mint's
//! transfer fee falls on the receiver. No record per receiver is kept.

use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked,
};

use crate::constants::{CONFIG_SEED, LISTING_SEED, VAULT_SEED};
use crate::errors::R8StochasticError;
use crate::events::Deposited;
use crate::state::{Config, Listing};

#[derive(Accounts)]
#[event_cpi]
pub struct Deposit<'info> {
    /// The `Config` account, read-only: the PDA `["config"]`.
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// The mint's listing, at the PDA `["listing", mint]`.
    #[account(seeds = [LISTING_SEED, mint.key().as_ref()], bump = listing.bump)]
    pub listing: Account<'info, Listing>,

    /// The listed mint.
    pub mint: InterfaceAccount<'info, Mint>,

    /// The mint's Vault token account, at the PDA `["vault", mint]`.
    #[account(
        mut,
        seeds = [VAULT_SEED, mint.key().as_ref()],
        bump = listing.vault_bump,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    /// Signs the transfer out of `source`. Anyone.
    pub depositor: Signer<'info>,

    /// The depositor's token account the deposit leaves from.
    #[account(mut)]
    pub source: InterfaceAccount<'info, TokenAccount>,

    /// The listing's token program.
    #[account(address = listing.token_program)]
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_deposit(ctx: Context<Deposit>, receiver: Pubkey, amount: u64) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    require!(amount > 0, R8StochasticError::ZeroAmount);
    require!(!ctx.accounts.config.paused, R8StochasticError::Paused);
    require!(
        ctx.accounts.listing.deposits_open,
        R8StochasticError::DepositsClosed
    );
    require!(
        !ctx.accounts
            .config
            .root_is_stale(Clock::get()?.unix_timestamp),
        R8StochasticError::RootStale
    );

    let before = ctx.accounts.vault.amount;
    transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.key(),
            TransferChecked {
                from: ctx.accounts.source.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
                authority: ctx.accounts.depositor.to_account_info(),
            },
        ),
        amount,
        ctx.accounts.mint.decimals,
    )?;
    ctx.accounts.vault.reload()?;
    // A balance that did not grow — a fee of the whole amount — credits
    // nothing, and so is refused.
    let received = ctx
        .accounts
        .vault
        .amount
        .checked_sub(before)
        .filter(|received| *received > 0)
        .ok_or(R8StochasticError::NothingReceived)?;

    emit_cpi!(Deposited {
        receiver,
        mint: ctx.accounts.mint.key(),
        depositor: ctx.accounts.depositor.key(),
        received,
    });
    Ok(())
}
