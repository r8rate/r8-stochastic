//! `withdraw(balance, released, proof, expected_root)` — anyone sends a
//! receiver's entry and its proof against the current root, and the Vault pays
//! `released − paid` to the receiver's associated token account in the entry's
//! mint (ADR-0001 §4–§5, ADR-0005); under a stale root it pays
//! `(released + balance) − paid` (ADR-0001 §6, ADR-0006). The paid record and
//! that token account are created on the first withdrawal, at the sender's
//! expense.

use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{
    transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked,
};

use crate::balance_root;
use crate::constants::{CONFIG_SEED, LISTING_SEED, PAID_SEED, VAULT_SEED};
use crate::errors::R8StochasticError;
use crate::events::Withdrawn;
use crate::state::{Config, Listing, PaidRecord};

#[derive(Accounts)]
#[event_cpi]
pub struct Withdraw<'info> {
    /// The `Config` account, read-only: the PDA `["config"]`.
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// The mint's listing, at the PDA `["listing", mint]`. A mint never
    /// listed fails here, before anything reads the Vault (ADR-0005 §5).
    #[account(seeds = [LISTING_SEED, mint.key().as_ref()], bump = listing.bump)]
    pub listing: Account<'info, Listing>,

    /// The entry's mint.
    pub mint: InterfaceAccount<'info, Mint>,

    /// The mint's Vault token account, at the PDA `["vault", mint]`.
    #[account(
        mut,
        seeds = [VAULT_SEED, mint.key().as_ref()],
        bump = listing.vault_bump,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    /// The entry's receiver: any wallet.
    /// CHECK: bound by the proof's leaf and by `receiver_token_account`'s seeds.
    pub receiver: UncheckedAccount<'info>,

    /// The receiver's associated token account in `mint`, under the listing's
    /// token program; created if missing. No other destination is accepted
    /// (ADR-0005 §3).
    #[account(
        init_if_needed,
        payer = sender,
        associated_token::mint = mint,
        associated_token::authority = receiver,
        associated_token::token_program = token_program,
    )]
    pub receiver_token_account: InterfaceAccount<'info, TokenAccount>,

    /// What the Vault has paid the receiver in `mint`, at the PDA
    /// `["paid", receiver, mint]`; created if missing, never closed
    /// (ADR-0005 §2).
    #[account(
        init_if_needed,
        payer = sender,
        space = PaidRecord::LEN,
        seeds = [PAID_SEED, receiver.key().as_ref(), mint.key().as_ref()],
        bump,
    )]
    pub paid_record: Account<'info, PaidRecord>,

    /// Sends the entry and pays the rent of what is created. Anyone.
    #[account(mut)]
    pub sender: Signer<'info>,

    /// The listing's token program.
    #[account(address = listing.token_program)]
    pub token_program: Interface<'info, TokenInterface>,

    /// The associated token account program.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// The system program.
    pub system_program: Program<'info, System>,
}

pub fn handle_withdraw(
    ctx: Context<Withdraw>,
    balance: u64,
    released: u64,
    proof: Vec<[u8; 32]>,
    expected_root: [u8; 32],
) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    let config = &ctx.accounts.config;
    require!(
        expected_root == config.root,
        R8StochasticError::RootReplaced
    );
    let receiver = ctx.accounts.receiver.key();
    let mint = ctx.accounts.mint.key();
    let leaf = balance_root::entry_leaf(&receiver, &mint, balance, released);
    require!(
        balance_root::proves(&leaf, &proof, &config.root),
        R8StochasticError::InvalidProof
    );
    // Under a stale root the pause does not refuse (ADR-0002 §2).
    let stale = config.root_is_stale(Clock::get()?.unix_timestamp);
    require!(stale || !config.paused, R8StochasticError::Paused);
    // Under a stale root the balance is paid as well (ADR-0006 §1).
    let total = if stale {
        released
            .checked_add(balance)
            .ok_or(R8StochasticError::PayoutOverflow)?
    } else {
        released
    };
    let amount = total
        .checked_sub(ctx.accounts.paid_record.paid)
        .ok_or(R8StochasticError::ReleasedBelowPaid)?;
    require!(amount > 0, R8StochasticError::NothingToWithdraw);

    let config_bump = [config.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[CONFIG_SEED, &config_bump]];
    transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.key(),
            TransferChecked {
                from: ctx.accounts.vault.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.receiver_token_account.to_account_info(),
                authority: config.to_account_info(),
            },
            signer_seeds,
        ),
        amount,
        ctx.accounts.mint.decimals,
    )?;
    // `paid` counts what left the Vault; a transfer fee falls on the receiver
    // (ADR-0005 §4).
    ctx.accounts.paid_record.paid = total;

    emit_cpi!(Withdrawn {
        receiver,
        mint,
        amount,
        total_paid: total,
    });
    Ok(())
}
