//! `set_operator(operator)` — the protocol authority names the operator, in one
//! step (ADR-0001 §9).

use anchor_lang::prelude::*;

use crate::constants::CONFIG_SEED;
use crate::errors::R8StochasticError;
use crate::events::OperatorSet;
use crate::state::Config;

#[derive(Accounts)]
#[event_cpi]
pub struct SetOperator<'info> {
    /// The `Config` account: the PDA `["config"]`.
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// The protocol authority. Must equal `config.protocol_authority`
    /// (`NotProtocolAuthority`).
    pub protocol_authority: Signer<'info>,
}

pub fn handle_set_operator(ctx: Context<SetOperator>, operator: Pubkey) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    require_keys_eq!(
        ctx.accounts.protocol_authority.key(),
        ctx.accounts.config.protocol_authority,
        R8StochasticError::NotProtocolAuthority
    );
    require_keys_neq!(operator, Pubkey::default(), R8StochasticError::ZeroKey);

    let config = &mut ctx.accounts.config;
    let previous = config.operator;
    config.operator = operator;

    emit_cpi!(OperatorSet { previous, operator });
    Ok(())
}
