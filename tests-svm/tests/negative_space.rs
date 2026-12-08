//! What the instructions refuse at the account layer — a missing signature,
//! an account at the wrong address, a foreign account where `init` would
//! create one, another event authority — each with its exact error code and
//! with proof that the refusal moved nothing.

use anchor_lang::error::ErrorCode as AnchorErrorCode;
use solana_instruction::Instruction;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::perturb::*;
use tests_svm::world::{Depositor, World};

const DECIMALS: u8 = 6;
const ROOT: [u8; 32] = [7; 32];

/// An initialised world with one listed classic mint and a depositor of it.
fn listed() -> (World, Depositor) {
    let mut world = World::initialized();
    let mint = world.listed_classic_mint(DECIMALS);
    let depositor = Depositor::new(&mut world, &mint, 1_000);
    (world, depositor)
}

/// A withdrawal in `mint` sent by `sender` for a fresh receiver, and `watched`
/// with what it could move added: the sender, and the receiver's associated
/// token account and paid record it would create. No root proves it: every
/// case here fails before the proof.
fn withdraw_by(sender: &Key, mint: &Key, watched: &[Key]) -> (Instruction, Vec<Key>) {
    let receiver = Key::new_unique();
    let instruction = withdraw_ix(&WithdrawParams {
        receiver,
        mint: *mint,
        sender: *sender,
        token_program: TOKEN_PROGRAM_ID,
        balance: 1,
        released: 1,
        proof: vec![],
        expected_root: [0u8; 32],
    });
    let mut watched = watched.to_vec();
    watched.extend([
        *sender,
        associated_token_address(&receiver, mint, &TOKEN_PROGRAM_ID),
        paid_record_address(&receiver, mint),
    ]);
    (instruction, watched)
}

#[test]
fn an_upgrade_authority_that_did_not_sign_is_refused() {
    let mut world = World::deployed();
    let instruction = unsign(world.initialize_ix(), world.upgrade_authority.pubkey());
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[],
        instruction,
        anchor_code(AnchorErrorCode::AccountNotSigner),
        &[config_address()],
    );
}

#[test]
fn an_protocol_authority_a_depositor_or_a_sender_that_did_not_sign_is_refused() {
    let (mut world, depositor) = listed();
    let protocol_authority = world.protocol_authority.pubkey();
    let operator = world.operator.pubkey();
    let fresh_mint = put_classic_mint(&mut world.svm, DECIMALS);
    let instructions = [
        unsign(
            world.add_listing_ix_as(&world.protocol_authority, &fresh_mint),
            protocol_authority,
        ),
        unsign(
            set_listing_ix(&protocol_authority, &depositor.mint, false),
            protocol_authority,
        ),
        unsign(set_paused_ix(&protocol_authority, true), protocol_authority),
        unsign(
            set_protocol_authority_ix(&protocol_authority, &Key::new_unique()),
            protocol_authority,
        ),
        unsign(
            set_operator_ix(&protocol_authority, &Key::new_unique()),
            protocol_authority,
        ),
        unsign(
            depositor.deposit_ix(&world, &Key::new_unique(), 1),
            depositor.keypair.pubkey(),
        ),
        unsign(publish_root_ix(&operator, ROOT), operator),
    ];
    let watched = [
        config_address(),
        listing_address(&depositor.mint),
        vault_address(&depositor.mint),
        depositor.source,
        listing_address(&fresh_mint),
        vault_address(&fresh_mint),
    ];
    let sender = funded_keypair(&mut world.svm);
    let (withdraw, withdraw_watched) = withdraw_by(&sender.pubkey(), &depositor.mint, &watched);
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[],
        unsign(withdraw, sender.pubkey()),
        anchor_code(AnchorErrorCode::AccountNotSigner),
        &withdraw_watched,
    );
    for instruction in instructions {
        expect_rejected(
            &mut world.svm,
            &world.payer,
            &[],
            instruction,
            anchor_code(AnchorErrorCode::AccountNotSigner),
            &watched,
        );
    }
}

#[test]
fn a_config_at_another_address_is_refused() {
    let mut world = World::deployed();
    let elsewhere = Key::new_unique();
    let instruction = substitute(world.initialize_ix(), config_address(), elsewhere);
    let upgrade_authority = world.upgrade_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&upgrade_authority],
        instruction,
        anchor_code(AnchorErrorCode::ConstraintSeeds),
        &[config_address(), elsewhere],
    );
    assert!(!account_exists(&world.svm, &elsewhere));
}

/// A copy of the real `Config`, owned by this program, naming an impostor as
/// protocol authority, at an address that is not the PDA.
#[test]
fn a_forged_config_is_refused() {
    let mut world = World::initialized();
    let impostor = Keypair::new();
    let forged = plant_copy(&mut world.svm, &config_address(), |account| {
        account.data[8..40].copy_from_slice(&impostor.pubkey().to_bytes());
    });
    assert_eq!(
        decode_config(&account_data(&world.svm, &forged).expect("planted")).protocol_authority,
        impostor.pubkey()
    );
    let instruction = substitute(
        set_paused_ix(&impostor.pubkey(), true),
        config_address(),
        forged,
    );
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&impostor],
        instruction,
        anchor_code(AnchorErrorCode::ConstraintSeeds),
        &[config_address(), forged],
    );
}

/// A copy of a real `Listing`, owned by this program, at an address that is
/// not its PDA.
#[test]
fn a_forged_listing_is_refused() {
    let (mut world, depositor) = listed();
    let forged = plant_copy(&mut world.svm, &listing_address(&depositor.mint), |_| {});
    let protocol_authority = world.protocol_authority.insecure_clone();
    let instruction = substitute(
        set_listing_ix(&protocol_authority.pubkey(), &depositor.mint, false),
        listing_address(&depositor.mint),
        forged,
    );
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&protocol_authority],
        instruction,
        anchor_code(AnchorErrorCode::ConstraintSeeds),
        &[listing_address(&depositor.mint), forged],
    );
}

/// An account some other program owns, planted at the config PDA: `init` does
/// not adopt it.
#[test]
fn a_foreign_account_at_the_config_address_is_not_adopted() {
    let mut world = World::deployed();
    let foreign_owner = Key::new_unique();
    put_account_at(
        &mut world.svm,
        config_address(),
        vec![0u8; Config::LEN],
        foreign_owner,
    );
    let instruction = world.initialize_ix();
    let upgrade_authority = world.upgrade_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&upgrade_authority],
        instruction,
        ACCOUNT_ALREADY_IN_USE,
        &[config_address()],
    );
    assert_eq!(
        account_owner(&world.svm, &config_address()),
        Some(foreign_owner)
    );
}

/// `#[event_cpi]` pins its PDA by address, so this is `ConstraintAddress`
/// (2012), not `ConstraintSeeds`. Measured: the check runs after `init`'s
/// create, and the failure rolls that create back. Every instruction.
#[test]
fn another_event_authority_is_refused() {
    let mut world = World::deployed();
    let upgrade_authority = world.upgrade_authority.insecure_clone();
    let instruction = substitute(world.initialize_ix(), event_authority(), Key::new_unique());
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&upgrade_authority],
        instruction,
        anchor_code(AnchorErrorCode::ConstraintAddress),
        &[config_address()],
    );

    let (mut world, depositor) = listed();
    let protocol_authority = world.protocol_authority.insecure_clone();
    let key = protocol_authority.pubkey();
    let fresh_mint = put_classic_mint(&mut world.svm, DECIMALS);
    let signed_by_protocol_authority: [Instruction; 5] = [
        world.add_listing_ix_as(&protocol_authority, &fresh_mint),
        set_listing_ix(&key, &depositor.mint, false),
        set_paused_ix(&key, true),
        set_protocol_authority_ix(&key, &Key::new_unique()),
        set_operator_ix(&key, &Key::new_unique()),
    ];
    let watched = [
        config_address(),
        listing_address(&depositor.mint),
        vault_address(&depositor.mint),
        depositor.source,
        listing_address(&fresh_mint),
        vault_address(&fresh_mint),
    ];
    for instruction in signed_by_protocol_authority {
        expect_rejected(
            &mut world.svm,
            &world.payer,
            &[&protocol_authority],
            substitute(instruction, event_authority(), Key::new_unique()),
            anchor_code(AnchorErrorCode::ConstraintAddress),
            &watched,
        );
    }
    let deposit = depositor.deposit_ix(&world, &Key::new_unique(), 1);
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&depositor.keypair],
        substitute(deposit, event_authority(), Key::new_unique()),
        anchor_code(AnchorErrorCode::ConstraintAddress),
        &watched,
    );
    let operator = world.operator.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&operator],
        substitute(
            publish_root_ix(&operator.pubkey(), ROOT),
            event_authority(),
            Key::new_unique(),
        ),
        anchor_code(AnchorErrorCode::ConstraintAddress),
        &watched,
    );
    // The check runs after `init_if_needed` has created the token account and
    // the paid record; the failure rolls both back.
    let sender = funded_keypair(&mut world.svm);
    let (withdraw, withdraw_watched) = withdraw_by(&sender.pubkey(), &depositor.mint, &watched);
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&sender],
        substitute(withdraw, event_authority(), Key::new_unique()),
        anchor_code(AnchorErrorCode::ConstraintAddress),
        &withdraw_watched,
    );
}
