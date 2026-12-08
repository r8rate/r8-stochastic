//! `deposit`: anyone deposits for any receiver, and the receiver is credited with
//! what the Vault received (ADR-0001 §7, ADR-0002 §5).

use anchor_lang::error::ErrorCode as AnchorErrorCode;
use r8_stochastic::constants::WEEK_SECONDS;
use solana_instruction::Instruction;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::perturb::*;
use tests_svm::world::{Depositor, World};

const DECIMALS: u8 = 6;
const BALANCE: u64 = 10_000_000;
const AMOUNT: u64 = 1_000_000;

/// A listed classic mint and a depositor holding `BALANCE` of it.
fn classic() -> (World, Depositor) {
    let mut world = World::initialized();
    let mint = world.listed_classic_mint(DECIMALS);
    let depositor = Depositor::new(&mut world, &mint, BALANCE);
    (world, depositor)
}

/// Every account a deposit could move.
fn watched(depositor: &Depositor) -> Vec<Key> {
    vec![
        config_address(),
        listing_address(&depositor.mint),
        depositor.mint,
        vault_address(&depositor.mint),
        depositor.source,
    ]
}

fn rejected(world: &mut World, depositor: &Depositor, instruction: Instruction, code: u32) {
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&depositor.keypair],
        instruction,
        code,
        &watched(depositor),
    );
}

fn pause(world: &mut World) {
    succeeded(
        world.send_as_protocol_authority(set_paused_ix(&world.protocol_authority.pubkey(), true)),
    );
}

fn close(world: &mut World, mint: &Key) {
    succeeded(world.send_as_protocol_authority(set_listing_ix(
        &world.protocol_authority.pubkey(),
        mint,
        false,
    )));
}

/// Case 21. The depositor is not the receiver.
#[test]
fn a_classic_deposit_credits_the_amount() {
    let (mut world, depositor) = classic();
    let receiver = Key::new_unique();
    let vault = vault_address(&depositor.mint);

    let instruction = depositor.deposit_ix(&world, &receiver, AMOUNT);
    let meta = succeeded(depositor.send(&mut world, instruction));

    assert_eq!(token_balance(&world.svm, &vault), AMOUNT);
    assert_eq!(
        token_balance(&world.svm, &depositor.source),
        BALANCE - AMOUNT
    );
    let event =
        find_event::<Deposited>(&inner_instruction_data(&meta)).expect("Deposited was emitted");
    assert_eq!(event.receiver, receiver);
    assert_ne!(event.receiver, depositor.keypair.pubkey());
    assert_eq!(event.mint, depositor.mint);
    assert_eq!(event.depositor, depositor.keypair.pubkey());
    assert_eq!(event.received, AMOUNT);
}

/// Case 22. The fee is Token-2022's own computation on the mint's config at
/// the current epoch; the event carries what the Vault received.
#[test]
fn a_transfer_fee_deposit_credits_what_the_vault_received() {
    let mut world = World::initialized();
    let data = token_2022_mint_data(DECIMALS, &[transfer_fee_config(250)]);
    let mint = world.listed_token_2022_mint(data.clone());
    let depositor = Depositor::new(&mut world, &mint, BALANCE);
    let receiver = Key::new_unique();
    let vault = vault_address(&mint);
    let fee = transfer_fee(&data, epoch(&world.svm), AMOUNT);
    assert!(fee > 0, "the case needs a fee");

    let instruction = depositor.deposit_ix(&world, &receiver, AMOUNT);
    let meta = succeeded(depositor.send(&mut world, instruction));

    assert_eq!(token_balance(&world.svm, &vault), AMOUNT - fee);
    assert_eq!(
        token_balance(&world.svm, &depositor.source),
        BALANCE - AMOUNT
    );
    let event =
        find_event::<Deposited>(&inner_instruction_data(&meta)).expect("Deposited was emitted");
    assert_eq!(event.receiver, receiver);
    assert_eq!(event.received, AMOUNT - fee);
}

/// Case 23.
#[test]
fn a_zero_amount_is_refused() {
    let (mut world, depositor) = classic();
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), 0);
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::ZeroAmount),
    );
}

/// Case 24.
#[test]
fn a_deposit_while_paused_is_refused() {
    let (mut world, depositor) = classic();
    pause(&mut world);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT);
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::Paused),
    );
}

/// Case 25.
#[test]
fn a_deposit_to_a_closed_listing_is_refused() {
    let (mut world, depositor) = classic();
    close(&mut world, &depositor.mint);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT);
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::DepositsClosed),
    );
}

/// Case 26. Exactly one week after initialisation the root is live; one
/// second later it is stale.
#[test]
fn a_deposit_under_a_stale_root_is_refused() {
    let (mut world, depositor) = classic();
    let published_at = world.config().root_published_at;

    set_unix_timestamp(&mut world.svm, published_at + WEEK_SECONDS);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT);
    succeeded(depositor.send(&mut world, instruction));

    set_unix_timestamp(&mut world.svm, published_at + WEEK_SECONDS + 1);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT);
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::RootStale),
    );
}

/// Case 27. A fee of 10 000 basis points, uncapped, withholds the whole
/// amount: the Vault's balance does not grow.
#[test]
fn a_deposit_the_vault_receives_nothing_of_is_refused() {
    let mut world = World::initialized();
    let data = token_2022_mint_data(DECIMALS, &[transfer_fee_config(10_000)]);
    let mint = world.listed_token_2022_mint(data.clone());
    let depositor = Depositor::new(&mut world, &mint, BALANCE);
    assert_eq!(transfer_fee(&data, epoch(&world.svm), AMOUNT), AMOUNT);

    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT);
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::NothingReceived),
    );
}

/// Case 28, the Vault: another listed mint's Vault in this mint's slot.
#[test]
fn another_mints_vault_is_refused() {
    let (mut world, depositor) = classic();
    let other = world.listed_classic_mint(DECIMALS);
    let instruction = substitute(
        depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT),
        vault_address(&depositor.mint),
        vault_address(&other),
    );
    rejected(
        &mut world,
        &depositor,
        instruction,
        anchor_code(AnchorErrorCode::ConstraintSeeds),
    );
}

/// Case 28, the token program: Token-2022 in a classic listing's slot.
#[test]
fn another_token_program_is_refused() {
    let (mut world, depositor) = classic();
    let instruction = substitute(
        depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT),
        TOKEN_PROGRAM_ID,
        TOKEN_2022_PROGRAM_ID,
    );
    rejected(
        &mut world,
        &depositor,
        instruction,
        anchor_code(AnchorErrorCode::ConstraintAddress),
    );
}

/// Case 28, the listing: another listed mint's listing in this mint's slot.
#[test]
fn another_mints_listing_is_refused() {
    let (mut world, depositor) = classic();
    let other = world.listed_classic_mint(DECIMALS);
    let instruction = substitute(
        depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT),
        listing_address(&depositor.mint),
        listing_address(&other),
    );
    rejected(
        &mut world,
        &depositor,
        instruction,
        anchor_code(AnchorErrorCode::ConstraintSeeds),
    );
}

/// Case 29, and case 34 for `deposit`.
#[test]
fn deposit_refuses_a_remaining_account() {
    let (mut world, depositor) = classic();
    let instruction =
        with_remaining_account(depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT));
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::RemainingAccountsNotEmpty),
    );
}

/// Case 30. The checks run in a fixed order: a zero amount before the pause,
/// the pause before a closed listing, a closed listing before a stale root.
#[test]
fn the_refusals_come_in_their_order() {
    let (mut world, depositor) = classic();
    pause(&mut world);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), 0);
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::ZeroAmount),
    );

    close(&mut world, &depositor.mint);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT);
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::Paused),
    );

    succeeded(
        world.send_as_protocol_authority(set_paused_ix(&world.protocol_authority.pubkey(), false)),
    );
    let published_at = world.config().root_published_at;
    set_unix_timestamp(&mut world.svm, published_at + WEEK_SECONDS + 1);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), AMOUNT);
    rejected(
        &mut world,
        &depositor,
        instruction,
        program_code(R8StochasticError::DepositsClosed),
    );
}
