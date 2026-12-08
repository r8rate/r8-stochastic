//! The protocol authority's controls: the pause, its own replacement, and the
//! operator's. The operator signs none of them (SECURITY.md property 4).

use solana_instruction::Instruction;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::perturb::*;
use tests_svm::world::World;

/// `instruction` as built for `signer`, signed by it, refused as
/// `NotProtocolAuthority` with the config untouched.
fn refused_for(world: &mut World, signer: &Keypair, instruction: Instruction) {
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[signer],
        instruction,
        program_code(R8StochasticError::NotProtocolAuthority),
        &[config_address()],
    );
}

/// A stranger and the operator.
fn not_protocol_authorities(world: &World) -> [Keypair; 2] {
    [Keypair::new(), world.operator.insecure_clone()]
}

/// Case 31. True, true again (idempotent), then false; each emits.
#[test]
fn the_protocol_authority_sets_the_pause() {
    let mut world = World::initialized();
    let protocol_authority = world.protocol_authority.pubkey();
    for paused in [true, true, false] {
        let meta =
            succeeded(world.send_as_protocol_authority(set_paused_ix(&protocol_authority, paused)));
        assert_eq!(world.config().paused, paused);
        let event =
            find_event::<PausedSet>(&inner_instruction_data(&meta)).expect("PausedSet was emitted");
        assert_eq!(event.paused, paused);
    }
}

/// Case 31, the refusals.
#[test]
fn only_the_protocol_authority_sets_the_pause() {
    let mut world = World::initialized();
    for signer in not_protocol_authorities(&world) {
        refused_for(&mut world, &signer, set_paused_ix(&signer.pubkey(), true));
    }
}

/// Case 32. After the rotation the old key is refused and the new one acts.
#[test]
fn the_protocol_authority_is_replaced_in_one_step() {
    let mut world = World::initialized();
    let previous = world.protocol_authority.insecure_clone();
    let successor = Keypair::new();

    let meta = succeeded(world.send_as_protocol_authority(set_protocol_authority_ix(
        &previous.pubkey(),
        &successor.pubkey(),
    )));
    assert_eq!(world.config().protocol_authority, successor.pubkey());
    let event = find_event::<ProtocolAuthoritySet>(&inner_instruction_data(&meta))
        .expect("ProtocolAuthoritySet was emitted");
    assert_eq!(event.previous, previous.pubkey());
    assert_eq!(event.protocol_authority, successor.pubkey());

    refused_for(
        &mut world,
        &previous,
        set_paused_ix(&previous.pubkey(), true),
    );
    succeeded(world.send_as(&successor, set_paused_ix(&successor.pubkey(), true)));
    assert!(world.config().paused);
}

/// Case 32, the refusals.
#[test]
fn only_the_protocol_authority_replaces_the_protocol_authority() {
    let mut world = World::initialized();
    for signer in not_protocol_authorities(&world) {
        refused_for(
            &mut world,
            &signer,
            set_protocol_authority_ix(&signer.pubkey(), &signer.pubkey()),
        );
    }
}

/// Case 33.
#[test]
fn the_protocol_authority_replaces_the_operator() {
    let mut world = World::initialized();
    let previous = world.operator.pubkey();
    let operator = Key::new_unique();

    let meta = succeeded(world.send_as_protocol_authority(set_operator_ix(
        &world.protocol_authority.pubkey(),
        &operator,
    )));
    assert_eq!(world.config().operator, operator);
    let event =
        find_event::<OperatorSet>(&inner_instruction_data(&meta)).expect("OperatorSet was emitted");
    assert_eq!(event.previous, previous);
    assert_eq!(event.operator, operator);
}

/// Case 33, the refusals.
#[test]
fn only_the_protocol_authority_replaces_the_operator() {
    let mut world = World::initialized();
    for signer in not_protocol_authorities(&world) {
        refused_for(
            &mut world,
            &signer,
            set_operator_ix(&signer.pubkey(), &signer.pubkey()),
        );
    }
}

/// ADR-0002 §6: the protocol authority cannot name the zero key to either role;
/// the config is unchanged.
#[test]
fn a_zero_successor_or_operator_is_refused() {
    let mut world = World::initialized();
    let protocol_authority = world.protocol_authority.insecure_clone();
    let key = protocol_authority.pubkey();
    for instruction in [
        set_protocol_authority_ix(&key, &Key::default()),
        set_operator_ix(&key, &Key::default()),
    ] {
        expect_rejected(
            &mut world.svm,
            &world.payer,
            &[&protocol_authority],
            instruction,
            program_code(R8StochasticError::ZeroKey),
            &[config_address()],
        );
    }
    assert_eq!(world.config().protocol_authority, key);
    assert_eq!(world.config().operator, world.operator.pubkey());
}

/// A signer that is not the protocol authority meets `NotProtocolAuthority` before the
/// zero key is looked at.
#[test]
fn a_non_protocol_authority_with_a_zero_key_gets_not_protocol_authority() {
    let mut world = World::initialized();
    for signer in not_protocol_authorities(&world) {
        refused_for(
            &mut world,
            &signer,
            set_protocol_authority_ix(&signer.pubkey(), &Key::default()),
        );
        refused_for(
            &mut world,
            &signer,
            set_operator_ix(&signer.pubkey(), &Key::default()),
        );
    }
}

/// `instruction`, built for the protocol authority, with one undeclared account.
fn refused_with_a_remaining_account(world: &mut World, instruction: Instruction) {
    let protocol_authority = world.protocol_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&protocol_authority],
        with_remaining_account(instruction),
        program_code(R8StochasticError::RemainingAccountsNotEmpty),
        &[config_address()],
    );
}

/// Case 34, `set_paused`.
#[test]
fn set_paused_refuses_a_remaining_account() {
    let mut world = World::initialized();
    let instruction = set_paused_ix(&world.protocol_authority.pubkey(), true);
    refused_with_a_remaining_account(&mut world, instruction);
}

/// Case 34, `set_protocol_authority`.
#[test]
fn set_protocol_authority_refuses_a_remaining_account() {
    let mut world = World::initialized();
    let instruction =
        set_protocol_authority_ix(&world.protocol_authority.pubkey(), &Key::new_unique());
    refused_with_a_remaining_account(&mut world, instruction);
}

/// Case 34, `set_operator`.
#[test]
fn set_operator_refuses_a_remaining_account() {
    let mut world = World::initialized();
    let instruction = set_operator_ix(&world.protocol_authority.pubkey(), &Key::new_unique());
    refused_with_a_remaining_account(&mut world, instruction);
}
