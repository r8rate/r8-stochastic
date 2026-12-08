//! `set_listing(deposits_open)` — the protocol authority opens or closes a listing
//! to deposits. A closed listing can reopen. Not stopped by the pause.

use anchor_lang::prelude::*;

use crate::constants::{CONFIG_SEED, LISTING_SEED};
use crate::errors::R8StochasticError;
use crate::events::ListingSet;
use crate::state::{Config, Listing};

#[derive(Accounts)]
#[event_cpi]
pub struct SetListing<'info> {
    /// The `Config` account, read-only: the PDA `["config"]`.
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// The protocol authority. Must equal `config.protocol_authority`
    /// (`NotProtocolAuthority`).
    pub protocol_authority: Signer<'info>,

    /// The listing, at the PDA `["listing", listing.mint]`.
    #[account(
        mut,
        seeds = [LISTING_SEED, listing.mint.as_ref()],
        bump = listing.bump,
    )]
    pub listing: Account<'info, Listing>,
}

pub fn handle_set_listing(ctx: Context<SetListing>, deposits_open: bool) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    require_keys_eq!(
        ctx.accounts.protocol_authority.key(),
        ctx.accounts.config.protocol_authority,
        R8StochasticError::NotProtocolAuthority
    );

    let listing = &mut ctx.accounts.listing;
    listing.deposits_open = deposits_open;

    emit_cpi!(ListingSet {
        mint: listing.mint,
        deposits_open,
    });
    Ok(())
}
