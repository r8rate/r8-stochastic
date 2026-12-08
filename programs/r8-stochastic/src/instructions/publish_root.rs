//! `publish_root(root)` — the operator publishes a balance root, replacing
//! the one before and restarting the week (ADR-0001 §3, §6; ADR-0004).

use anchor_lang::prelude::*;

use crate::constants::CONFIG_SEED;
use crate::errors::R8StochasticError;
use crate::events::RootPublished;
use crate::state::Config;

#[derive(Accounts)]
#[event_cpi]
pub struct PublishRoot<'info> {
    /// The `Config` account: the PDA `["config"]`.
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// The operator. Must equal `config.operator` (`NotOperator`).
    pub operator: Signer<'info>,
}

pub fn handle_publish_root(ctx: Context<PublishRoot>, root: [u8; 32]) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    require_keys_eq!(
        ctx.accounts.operator.key(),
        ctx.accounts.config.operator,
        R8StochasticError::NotOperator
    );
    require!(root != [0u8; 32], R8StochasticError::ZeroRoot);
    let now = Clock::get()?.unix_timestamp;
    require!(
        !ctx.accounts.config.root_is_stale(now),
        R8StochasticError::RootStale
    );

    let config = &mut ctx.accounts.config;
    let previous = config.root;
    config.root = root;
    config.root_published_at = now;

    emit_cpi!(RootPublished {
        root,
        previous,
        published_at: now,
    });
    Ok(())
}
