//! `publish_root`: the operator alone publishes a balance root, which
//! replaces the one before and restarts the week (ADR-0004).

use litesvm::types::TransactionMetadata;
use r8_stochastic::constants::WEEK_SECONDS;
use solana_instruction::Instruction;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::perturb::*;
use tests_svm::world::{Depositor, World};

const ROOT: [u8; 32] = [7; 32];
const OTHER_ROOT: [u8; 32] = [9; 32];

/// The operator publishes `root`, and it succeeds.
fn publish(world: &mut World, root: [u8; 32]) -> TransactionMetadata {
    let operator = world.operator.insecure_clone();
    succeeded(world.send_as(&operator, publish_root_ix(&operator.pubkey(), root)))
}

/// `instruction`, signed by `signer`, refused with `code`, the config
/// untouched.
fn rejected(
    world: &mut World,
    signer: &Keypair,
    instruction: Instruction,
    code: R8StochasticError,
) {
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[signer],
        instruction,
        program_code(code),
        &[config_address()],
    );
}

/// The operator publishes `root`, refused with `code`.
fn publish_rejected(world: &mut World, root: [u8; 32], code: R8StochasticError) {
    let operator = world.operator.insecure_clone();
    let instruction = publish_root_ix(&operator.pubkey(), root);
    rejected(world, &operator, instruction, code);
}

/// A world whose clock stands `seconds` after initialisation.
fn world_after(seconds: i64) -> World {
    let mut world = World::initialized();
    let initialized_at = world.config().root_published_at;
    set_unix_timestamp(&mut world.svm, initialized_at + seconds);
    world
}

/// Case 1. The clock is moved off the initialisation time first.
#[test]
fn the_operator_publishes_a_root() {
    let mut world = world_after(1_003);
    let now = unix_timestamp(&world.svm);

    let meta = publish(&mut world, ROOT);

    let config = world.config();
    assert_eq!(config.root, ROOT);
    assert_eq!(config.root_published_at, now);
    let event = find_event::<RootPublished>(&inner_instruction_data(&meta))
        .expect("RootPublished was emitted");
    assert_eq!(event.root, ROOT);
    assert_eq!(event.previous, [0u8; 32]);
    assert_eq!(event.published_at, now);
}

/// Case 2.
#[test]
fn a_second_root_names_the_first_as_previous() {
    let mut world = world_after(1_000);
    publish(&mut world, ROOT);
    let meta = publish(&mut world, OTHER_ROOT);

    assert_eq!(world.config().root, OTHER_ROOT);
    let event = find_event::<RootPublished>(&inner_instruction_data(&meta))
        .expect("RootPublished was emitted");
    assert_eq!(event.root, OTHER_ROOT);
    assert_eq!(event.previous, ROOT);
}

/// Case 3. The heartbeat.
#[test]
fn the_same_root_again_moves_the_time() {
    let mut world = world_after(1_000);
    publish(&mut world, ROOT);
    let first = world.config().root_published_at;

    set_unix_timestamp(&mut world.svm, first + 12_345);
    let meta = publish(&mut world, ROOT);

    let config = world.config();
    assert_eq!(config.root, ROOT);
    assert_eq!(config.root_published_at, first + 12_345);
    let event = find_event::<RootPublished>(&inner_instruction_data(&meta))
        .expect("RootPublished was emitted");
    assert_eq!(event.root, ROOT);
    assert_eq!(event.previous, ROOT);
    assert_eq!(event.published_at, first + 12_345);
}

/// Case 4. Neither key stands in for the other (SECURITY.md property 4).
#[test]
fn only_the_operator_publishes() {
    let mut world = World::initialized();
    for signer in [Keypair::new(), world.protocol_authority.insecure_clone()] {
        let instruction = publish_root_ix(&signer.pubkey(), ROOT);
        rejected(
            &mut world,
            &signer,
            instruction,
            R8StochasticError::NotOperator,
        );
    }
}

/// Case 4, after `set_operator`.
#[test]
fn a_replaced_operator_is_refused_and_its_successor_publishes() {
    let mut world = World::initialized();
    let previous = world.operator.insecure_clone();
    let successor = Keypair::new();
    succeeded(world.send_as_protocol_authority(set_operator_ix(
        &world.protocol_authority.pubkey(),
        &successor.pubkey(),
    )));

    let instruction = publish_root_ix(&previous.pubkey(), ROOT);
    rejected(
        &mut world,
        &previous,
        instruction,
        R8StochasticError::NotOperator,
    );
    succeeded(world.send_as(&successor, publish_root_ix(&successor.pubkey(), ROOT)));
    assert_eq!(world.config().root, ROOT);
}

/// Case 5.
#[test]
fn a_zero_root_is_refused() {
    let mut world = World::initialized();
    publish_rejected(&mut world, [0u8; 32], R8StochasticError::ZeroRoot);
}

/// Case 6. Exactly one week after publication the root is live; one second
/// later it is stale.
#[test]
fn a_stale_root_is_not_replaced() {
    let mut world = world_after(0);
    let published_at = world.config().root_published_at;
    publish(&mut world, ROOT);

    set_unix_timestamp(&mut world.svm, published_at + WEEK_SECONDS);
    publish(&mut world, OTHER_ROOT);

    let mut world = world_after(0);
    publish(&mut world, ROOT);
    set_unix_timestamp(&mut world.svm, published_at + WEEK_SECONDS + 1);
    publish_rejected(&mut world, OTHER_ROOT, R8StochasticError::RootStale);
    assert_eq!(world.config().root, ROOT);
}

/// Case 6. With no root yet, the week runs from initialisation.
#[test]
fn staleness_runs_from_initialisation_when_no_root_was_published() {
    let mut world = world_after(WEEK_SECONDS);
    publish(&mut world, ROOT);

    let mut world = world_after(WEEK_SECONDS + 1);
    publish_rejected(&mut world, ROOT, R8StochasticError::RootStale);
}

/// Case 7. A publication restarts the week a deposit measures.
#[test]
fn publishing_resets_the_week() {
    let mut world = World::initialized();
    let mint = world.listed_classic_mint(6);
    let depositor = Depositor::new(&mut world, &mint, 10_000_000);
    let initialized_at = world.config().root_published_at;

    set_unix_timestamp(&mut world.svm, initialized_at + WEEK_SECONDS);
    publish(&mut world, ROOT);

    set_unix_timestamp(&mut world.svm, initialized_at + 2 * WEEK_SECONDS);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), 1_000_000);
    succeeded(depositor.send(&mut world, instruction));

    set_unix_timestamp(&mut world.svm, initialized_at + 2 * WEEK_SECONDS + 1);
    let instruction = depositor.deposit_ix(&world, &Key::new_unique(), 1_000_000);
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&depositor.keypair],
        instruction,
        program_code(R8StochasticError::RootStale),
        &[config_address(), vault_address(&mint), depositor.source],
    );
}

/// Case 8.
#[test]
fn a_root_is_published_while_paused() {
    let mut world = World::initialized();
    succeeded(
        world.send_as_protocol_authority(set_paused_ix(&world.protocol_authority.pubkey(), true)),
    );
    publish(&mut world, ROOT);
    let config = world.config();
    assert!(config.paused);
    assert_eq!(config.root, ROOT);
}

/// Case 9.
#[test]
fn publish_root_refuses_a_remaining_account() {
    let mut world = World::initialized();
    let operator = world.operator.insecure_clone();
    let instruction = with_remaining_account(publish_root_ix(&operator.pubkey(), ROOT));
    rejected(
        &mut world,
        &operator,
        instruction,
        R8StochasticError::RemainingAccountsNotEmpty,
    );
}

/// Case 10. The checks run in a fixed order: the signer before the root,
/// the root before the staleness.
#[test]
fn the_refusals_come_in_their_order() {
    let mut world = world_after(WEEK_SECONDS + 1);
    let stranger = Keypair::new();
    let instruction = publish_root_ix(&stranger.pubkey(), [0u8; 32]);
    rejected(
        &mut world,
        &stranger,
        instruction,
        R8StochasticError::NotOperator,
    );

    publish_rejected(&mut world, [0u8; 32], R8StochasticError::ZeroRoot);
}
