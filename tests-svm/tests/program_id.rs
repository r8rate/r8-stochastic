//! **The `devnet` cfg is load-bearing.** The default build declares the
//! mainnet-arm id, and Anchor's entrypoint refuses to run at any other
//! address: the same `.so` deployed at the devnet id fails every instruction
//! with 4100 `DeclaredProgramIdMismatch`, before any account is read.
//!
//! `Anchor.toml` repeats both ids. `declare_id!` is the authority; these cases
//! hold the duplicates to it.

use std::str::FromStr;

use anchor_lang::error::ErrorCode as AnchorErrorCode;
use anchor_lang::InstructionData;
use solana_instruction::Instruction;
use tests_svm::client::*;
use tests_svm::harness::*;

/// The `r8_stochastic = "…"` value under `[programs.<cluster>]` in `Anchor.toml`.
fn anchor_toml_id(cluster: &str) -> Key {
    let toml = anchor_toml();
    let header = format!("[programs.{cluster}]");
    let section = toml
        .split_once(&header)
        .unwrap_or_else(|| panic!("Anchor.toml has no {header}"))
        .1;
    let value = section
        .lines()
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| line.strip_prefix("r8_stochastic = "))
        .unwrap_or_else(|| panic!("{header} names no r8_stochastic"));
    Key::from_str(value.trim().trim_matches('"')).expect("a base58 address")
}

/// `initialize_config` with no accounts: at its own id the program gets past
/// the id check and fails on the missing accounts instead, which is the
/// control.
fn bare_instruction_at(program_id: Key) -> Instruction {
    Instruction {
        program_id,
        accounts: vec![],
        data: r8_stochastic::instruction::InitializeConfig {
            protocol_authority: Key::default(),
            operator: Key::default(),
        }
        .data(),
    }
}

#[test]
fn anchor_toml_repeats_the_declared_ids() {
    assert_eq!(anchor_toml_id("localnet"), PROGRAM_ID);
    assert_eq!(anchor_toml_id("mainnet"), PROGRAM_ID);
    assert_ne!(anchor_toml_id("devnet"), PROGRAM_ID);
}

#[test]
fn the_default_build_at_the_devnet_address_fails_every_instruction_with_4100() {
    assert_eq!(AnchorErrorCode::DeclaredProgramIdMismatch as u32, 4100);
    let devnet = anchor_toml_id("devnet");
    assert_ne!(PROGRAM_ID, devnet, "this suite links the DEFAULT build");

    // Control: the built `.so` at the id it declares passes the id check.
    let mut svm = new_svm();
    let payer = funded_keypair(&mut svm);
    let control = failed(send(&mut svm, &[bare_instruction_at(PROGRAM_ID)], &payer));
    assert_eq!(
        error_code(&control),
        Some(AnchorErrorCode::AccountNotEnoughKeys as u32),
        "{:?}",
        control.meta.logs
    );

    // The same `.so` at the devnet id.
    let mut svm = LiteSVM::new();
    svm.add_program_from_file(devnet, program_so())
        .expect("load r8_stochastic.so at the devnet id");
    let payer = funded_keypair(&mut svm);
    assert_code(send(&mut svm, &[bare_instruction_at(devnet)], &payer), 4100);
}
