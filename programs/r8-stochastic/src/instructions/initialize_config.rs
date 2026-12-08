//! `initialize_config(protocol_authority, operator)` — creates the singleton
//! `Config` PDA, signed by the program's UPGRADE AUTHORITY as named in its
//! `ProgramData`, whose address is checked by derivation, never accepted by
//! shape (ADR-0002 §3; r8-contracts' `initialize_protocol_config`). Once only:
//! Anchor's `init` fails a second call before this handler's body runs.

use anchor_lang::prelude::*;
use anchor_lang::solana_program::bpf_loader_upgradeable;

use crate::constants::CONFIG_SEED;
use crate::errors::R8StochasticError;
use crate::events::ConfigInitialized;
use crate::state::Config;

#[derive(Accounts)]
#[event_cpi]
pub struct InitializeConfig<'info> {
    /// The new `Config` account, at the PDA `["config"]`.
    #[account(
        init,
        payer = payer,
        space = Config::LEN,
        seeds = [CONFIG_SEED],
        bump,
    )]
    pub config: Account<'info, Config>,

    /// This program's `ProgramData` account: the PDA of the program id under
    /// the BPF Loader Upgradeable program.
    #[account(
        seeds = [crate::ID.as_ref()],
        bump,
        seeds::program = bpf_loader_upgradeable::ID,
    )]
    pub program_data: Account<'info, ProgramData>,

    /// The program's upgrade authority. Must equal the upgrade authority in
    /// `program_data` (`NotUpgradeAuthority`).
    // Checked in the body, so the rejection is a named `R8StochasticError` rather
    // than a bare framework constraint failure.
    pub upgrade_authority: Signer<'info>,

    /// Pays the rent of `config`.
    #[account(mut)]
    pub payer: Signer<'info>,

    /// The system program.
    pub system_program: Program<'info, System>,
}

pub fn handle_initialize_config(
    ctx: Context<InitializeConfig>,
    protocol_authority: Pubkey,
    operator: Pubkey,
) -> Result<()> {
    require!(
        ctx.remaining_accounts.is_empty(),
        R8StochasticError::RemainingAccountsNotEmpty
    );
    // A `None` authority yields `Pubkey::default()`, which no signer can equal.
    require_keys_eq!(
        ctx.accounts
            .program_data
            .upgrade_authority_address
            .unwrap_or_default(),
        ctx.accounts.upgrade_authority.key(),
        R8StochasticError::NotUpgradeAuthority
    );
    require_keys_neq!(
        protocol_authority,
        Pubkey::default(),
        R8StochasticError::ZeroKey
    );
    require_keys_neq!(operator, Pubkey::default(), R8StochasticError::ZeroKey);

    let now = Clock::get()?.unix_timestamp;
    let config = &mut ctx.accounts.config;
    config.protocol_authority = protocol_authority;
    config.operator = operator;
    config.paused = false;
    config.root = [0u8; 32];
    config.root_published_at = now;
    config.bump = ctx.bumps.config;

    emit_cpi!(ConfigInitialized {
        protocol_authority,
        operator,
        initialized_at: now,
    });
    Ok(())
}
