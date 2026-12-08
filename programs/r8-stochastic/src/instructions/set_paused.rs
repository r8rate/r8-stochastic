//! `set_paused(paused)` — the protocol authority sets the pause. Idempotent. A
//! pause stops deposits (and, later, withdrawals under a live root); it stops
//! no protocol-authority instruction (ADR-0002 §2).

use anchor_lang::prelude::*;

use crate::constants::CONFIG_SEED;
use crate::errors::R8StochasticError;
use crate::events::PausedSet;
use crate::state::Config;

#[derive(Accounts)]
#[event_cpi]
pub struct SetPaused<'info> {
    /// The `Config` account: the PDA `["config"]`.
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// The protocol authority. Must equal `config.protocol_authority`
    /// (`NotProtocolAuthority`).
    pub protocol_authority: Signer<'info>,
}

pub fn handle_set_paused(ctx: Context<SetPaused>, paused: bool) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    require_keys_eq!(
        ctx.accounts.protocol_authority.key(),
        ctx.accounts.config.protocol_authority,
        R8StochasticError::NotProtocolAuthority
    );

    ctx.accounts.config.paused = paused;

    emit_cpi!(PausedSet { paused });
    Ok(())
}
