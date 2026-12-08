//! `set_protocol_authority(protocol_authority)` — the sitting protocol authority names its
//! successor, in one step (ADR-0001 §9).

use anchor_lang::prelude::*;

use crate::constants::CONFIG_SEED;
use crate::errors::R8StochasticError;
use crate::events::ProtocolAuthoritySet;
use crate::state::Config;

#[derive(Accounts)]
#[event_cpi]
pub struct SetProtocolAuthority<'info> {
    /// The `Config` account: the PDA `["config"]`.
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// The sitting protocol authority. Must equal `config.protocol_authority`
    /// (`NotProtocolAuthority`).
    pub protocol_authority: Signer<'info>,
}

pub fn handle_set_protocol_authority(
    ctx: Context<SetProtocolAuthority>,
    protocol_authority: Pubkey,
) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    require_keys_eq!(
        ctx.accounts.protocol_authority.key(),
        ctx.accounts.config.protocol_authority,
        R8StochasticError::NotProtocolAuthority
    );
    require_keys_neq!(
        protocol_authority,
        Pubkey::default(),
        R8StochasticError::ZeroKey
    );

    let config = &mut ctx.accounts.config;
    let previous = config.protocol_authority;
    config.protocol_authority = protocol_authority;

    emit_cpi!(ProtocolAuthoritySet {
        previous,
        protocol_authority,
    });
    Ok(())
}
