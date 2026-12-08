//! `add_listing()` — the protocol authority lists one mint and creates its Vault
//! token account. The mint is judged here, once (`mint_admission`). A second
//! call on the same mint fails Anchor's `init`. Not stopped by the pause.

use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::constants::{CONFIG_SEED, LISTING_SEED, VAULT_SEED};
use crate::errors::R8StochasticError;
use crate::events::ListingAdded;
use crate::instructions::mint_admission::admit_mint;
use crate::state::{Config, Listing};

#[derive(Accounts)]
#[event_cpi]
pub struct AddListing<'info> {
    /// The `Config` account, read-only: the PDA `["config"]`.
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// The protocol authority. Must equal `config.protocol_authority`
    /// (`NotProtocolAuthority`).
    pub protocol_authority: Signer<'info>,

    /// Pays the rent of `listing` and `vault`.
    #[account(mut)]
    pub payer: Signer<'info>,

    /// The mint to list, owned by `token_program`. The program checks a
    /// Token-2022 mint's extensions (`MintNotAMint`, `MintExtensionRefused`).
    #[account(mint::token_program = token_program)]
    pub mint: InterfaceAccount<'info, Mint>,

    /// The new listing, at the PDA `["listing", mint]`.
    #[account(
        init,
        payer = payer,
        space = Listing::LEN,
        seeds = [LISTING_SEED, mint.key().as_ref()],
        bump,
    )]
    pub listing: Account<'info, Listing>,

    /// The mint's Vault token account, at the PDA `["vault", mint]`, with the
    /// `Config` PDA as its token authority. Anchor sizes it for the account
    /// extensions the mint requires.
    #[account(
        init,
        payer = payer,
        seeds = [VAULT_SEED, mint.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = config,
        token::token_program = token_program,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    /// The mint's owner: classic SPL Token or Token-2022.
    pub token_program: Interface<'info, TokenInterface>,

    /// The system program.
    pub system_program: Program<'info, System>,
}

pub fn handle_add_listing(ctx: Context<AddListing>) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    require_keys_eq!(
        ctx.accounts.protocol_authority.key(),
        ctx.accounts.config.protocol_authority,
        R8StochasticError::NotProtocolAuthority
    );

    admit_mint(&ctx.accounts.mint.to_account_info())?;

    let mint = ctx.accounts.mint.key();
    let token_program = ctx.accounts.token_program.key();
    let listing = &mut ctx.accounts.listing;
    listing.mint = mint;
    listing.token_program = token_program;
    listing.deposits_open = true;
    listing.bump = ctx.bumps.listing;
    listing.vault_bump = ctx.bumps.vault;

    emit_cpi!(ListingAdded {
        mint,
        token_program,
        vault: ctx.accounts.vault.key(),
    });
    Ok(())
}
