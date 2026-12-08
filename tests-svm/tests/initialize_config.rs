//! `initialize_config`: only the upgrade authority named in the program's own
//! `ProgramData` creates the `Config`, once (ADR-0002 §3).

use anchor_lang::error::ErrorCode as AnchorErrorCode;
use solana_instruction::Instruction;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::perturb::*;
use tests_svm::world::World;

/// Case 1. The clock is moved first, so `root_published_at` equal to it is not
/// a zero that happens to match.
#[test]
fn the_upgrade_authority_initialises_and_the_week_starts_now() {
    let mut world = World::deployed();
    let now = unix_timestamp(&world.svm) + 1_000_003;
    set_unix_timestamp(&mut world.svm, now);
    let (address, bump) = config_address_and_bump();

    let meta = succeeded(world.initialize());

    assert_eq!(account_owner(&world.svm, &address), Some(PROGRAM_ID));
    assert!(is_rent_exempt(&world.svm, &address));
    let data = account_data(&world.svm, &address).expect("the config exists");
    assert_eq!(data.len(), Config::LEN);
    let config = decode_config(&data);
    assert_eq!(config.protocol_authority, world.protocol_authority.pubkey());
    assert_eq!(config.operator, world.operator.pubkey());
    assert!(!config.paused);
    assert_eq!(config.root, [0u8; 32]);
    assert_eq!(config.root_published_at, unix_timestamp(&world.svm));
    assert_eq!(config.root_published_at, now);
    assert_eq!(config.bump, bump);

    let event = find_event::<ConfigInitialized>(&inner_instruction_data(&meta))
        .expect("ConfigInitialized was emitted");
    assert_eq!(event.protocol_authority, world.protocol_authority.pubkey());
    assert_eq!(event.operator, world.operator.pubkey());
    assert_eq!(event.initialized_at, now);
}

/// Case 2. A stranger, the protocol-authority-to-be and the operator-to-be each
/// sign in the upgrade authority's slot; and a `ProgramData` naming no
/// authority admits nobody.
#[test]
fn any_signer_but_the_upgrade_authority_is_refused() {
    let mut world = World::deployed();
    let stranger = Keypair::new();
    for signer in [
        &stranger,
        &world.protocol_authority.insecure_clone(),
        &world.operator.insecure_clone(),
    ] {
        let instruction = initialize_config_ix(&InitializeConfigParams {
            program_data: program_data_address(&PROGRAM_ID),
            upgrade_authority: signer.pubkey(),
            payer: world.payer.pubkey(),
            protocol_authority: world.protocol_authority.pubkey(),
            operator: world.operator.pubkey(),
        });
        expect_rejected(
            &mut world.svm,
            &world.payer,
            &[signer],
            instruction,
            program_code(R8StochasticError::NotUpgradeAuthority),
            &[config_address()],
        );
    }
    assert!(!account_exists(&world.svm, &config_address()));

    put_program_data(&mut world.svm, &PROGRAM_ID, None);
    let instruction = world.initialize_ix();
    let upgrade_authority = world.upgrade_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&upgrade_authority],
        instruction,
        program_code(R8StochasticError::NotUpgradeAuthority),
        &[config_address()],
    );
}

/// Case 3. A `ProgramData` that is not this program's: correctly shaped,
/// owned by the loader and naming the signer, but not at the address derived
/// from this program id — r8-contracts observes `ConstraintSeeds` for the
/// same case. Both a forged account and another program's real `ProgramData`.
#[test]
fn a_program_data_of_another_program_is_refused() {
    let mut world = World::deployed();
    let signer = world.upgrade_authority.insecure_clone();

    let forged = put_account(
        &mut world.svm,
        program_data_bytes(Some(signer.pubkey())),
        bpf_loader_upgradeable_id(),
    );
    let other_program = Key::new_unique();
    world
        .svm
        .add_program_from_file(other_program, program_so())
        .expect("load the .so at another id");
    let other = put_program_data(&mut world.svm, &other_program, Some(signer.pubkey()));

    for program_data in [forged, other] {
        let instruction = substitute(
            world.initialize_ix(),
            program_data_address(&PROGRAM_ID),
            program_data,
        );
        expect_rejected(
            &mut world.svm,
            &world.payer,
            &[&signer],
            instruction,
            anchor_code(AnchorErrorCode::ConstraintSeeds),
            &[config_address(), program_data],
        );
    }
    assert!(!account_exists(&world.svm, &config_address()));
}

/// Case 4. Anchor's `init` meets the existing account: System error 0, and
/// the first roles stay.
#[test]
fn a_second_initialisation_is_refused() {
    let mut world = World::initialized();
    let usurper = Keypair::new();
    let instruction = initialize_config_ix(&InitializeConfigParams {
        program_data: program_data_address(&PROGRAM_ID),
        upgrade_authority: world.upgrade_authority.pubkey(),
        payer: world.payer.pubkey(),
        protocol_authority: usurper.pubkey(),
        operator: usurper.pubkey(),
    });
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
        world.config().protocol_authority,
        world.protocol_authority.pubkey()
    );
}

/// Case 5.
#[test]
fn initialize_config_refuses_a_remaining_account() {
    let mut world = World::deployed();
    let instruction = with_remaining_account(world.initialize_ix());
    let upgrade_authority = world.upgrade_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&upgrade_authority],
        instruction,
        program_code(R8StochasticError::RemainingAccountsNotEmpty),
        &[config_address()],
    );
}

/// `initialize_config` by `signer`, naming these two roles.
fn initialize_ix_as(
    world: &World,
    signer: &Keypair,
    protocol_authority: Key,
    operator: Key,
) -> Instruction {
    initialize_config_ix(&InitializeConfigParams {
        program_data: program_data_address(&PROGRAM_ID),
        upgrade_authority: signer.pubkey(),
        payer: world.payer.pubkey(),
        protocol_authority,
        operator,
    })
}

/// ADR-0002 §6: neither role may be the zero key.
#[test]
fn a_zero_protocol_authority_or_operator_is_refused() {
    let mut world = World::deployed();
    let upgrade_authority = world.upgrade_authority.insecure_clone();
    for (protocol_authority, operator) in [
        (Key::default(), world.operator.pubkey()),
        (world.protocol_authority.pubkey(), Key::default()),
    ] {
        let instruction =
            initialize_ix_as(&world, &upgrade_authority, protocol_authority, operator);
        expect_rejected(
            &mut world.svm,
            &world.payer,
            &[&upgrade_authority],
            instruction,
            program_code(R8StochasticError::ZeroKey),
            &[config_address()],
        );
    }
    assert!(!account_exists(&world.svm, &config_address()));
}

/// A stranger always meets `NotUpgradeAuthority`, whatever the arguments.
#[test]
fn a_stranger_with_a_zero_protocol_authority_gets_not_upgrade_authority() {
    let mut world = World::deployed();
    let stranger = Keypair::new();
    let instruction = initialize_ix_as(&world, &stranger, Key::default(), world.operator.pubkey());
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&stranger],
        instruction,
        program_code(R8StochasticError::NotUpgradeAuthority),
        &[config_address()],
    );
}

/// The same instruction through a v0 message, the form wallets send.
#[test]
fn initialize_config_lands_as_a_v0_transaction() {
    let mut world = World::deployed();
    let instruction = world.initialize_ix();
    let (size, transaction) = signed_v0(
        &world.svm,
        &[instruction],
        &world.payer,
        &[&world.upgrade_authority],
        COMPUTE_UNIT_LIMIT,
        None,
        &[],
    );
    // The packet limit a transaction must fit: 1280-byte IPv6 minimum MTU less
    // 48 bytes of headers.
    assert!(size <= 1232, "{size} bytes");
    succeeded(send_v0(&mut world.svm, transaction));
    assert_eq!(
        world.config().protocol_authority,
        world.protocol_authority.pubkey()
    );
}
