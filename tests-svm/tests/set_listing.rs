//! `set_listing`: the protocol authority closes a listing to deposits and reopens
//! it.

use anchor_lang::error::ErrorCode as AnchorErrorCode;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::perturb::*;
use tests_svm::world::World;

const DECIMALS: u8 = 6;

/// Sends `set_listing(deposits_open)` as the protocol authority and returns the
/// event it emitted.
fn set(world: &mut World, mint: &Key, deposits_open: bool) -> ListingSet {
    let instruction = set_listing_ix(&world.protocol_authority.pubkey(), mint, deposits_open);
    let meta = succeeded(world.send_as_protocol_authority(instruction));
    find_event::<ListingSet>(&inner_instruction_data(&meta)).expect("ListingSet was emitted")
}

/// Case 17.
#[test]
fn a_listing_is_closed_and_reopened() {
    let mut world = World::initialized();
    let mint = world.listed_classic_mint(DECIMALS);
    let before = world.listing(&mint);

    let event = set(&mut world, &mint, false);
    assert_eq!(event.mint, mint);
    assert!(!event.deposits_open);
    let closed = world.listing(&mint);
    assert!(!closed.deposits_open);
    assert_eq!(closed.mint, before.mint);
    assert_eq!(closed.token_program, before.token_program);
    assert_eq!(closed.bump, before.bump);
    assert_eq!(closed.vault_bump, before.vault_bump);

    let event = set(&mut world, &mint, true);
    assert_eq!(event.mint, mint);
    assert!(event.deposits_open);
    assert!(world.listing(&mint).deposits_open);
}

/// Case 18. A stranger and the operator.
#[test]
fn a_signer_that_is_not_the_protocol_authority_is_refused() {
    let mut world = World::initialized();
    let mint = world.listed_classic_mint(DECIMALS);
    for signer in [Keypair::new(), world.operator.insecure_clone()] {
        expect_rejected(
            &mut world.svm,
            &world.payer,
            &[&signer],
            set_listing_ix(&signer.pubkey(), &mint, false),
            program_code(R8StochasticError::NotProtocolAuthority),
            &[listing_address(&mint), config_address()],
        );
    }
}

/// Case 19. The listing address of a mint never listed holds no account.
#[test]
fn an_unlisted_mint_is_refused() {
    let mut world = World::initialized();
    let mint = put_classic_mint(&mut world.svm, DECIMALS);
    let protocol_authority = world.protocol_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&protocol_authority],
        set_listing_ix(&protocol_authority.pubkey(), &mint, false),
        anchor_code(AnchorErrorCode::AccountNotInitialized),
        &[listing_address(&mint)],
    );
}

/// Case 20.
#[test]
fn a_listing_is_set_while_paused() {
    let mut world = World::initialized();
    let mint = world.listed_classic_mint(DECIMALS);
    succeeded(
        world.send_as_protocol_authority(set_paused_ix(&world.protocol_authority.pubkey(), true)),
    );
    set(&mut world, &mint, false);
    assert!(!world.listing(&mint).deposits_open);
    set(&mut world, &mint, true);
    assert!(world.listing(&mint).deposits_open);
}

/// Case 34, `set_listing`.
#[test]
fn set_listing_refuses_a_remaining_account() {
    let mut world = World::initialized();
    let mint = world.listed_classic_mint(DECIMALS);
    let protocol_authority = world.protocol_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&protocol_authority],
        with_remaining_account(set_listing_ix(&protocol_authority.pubkey(), &mint, false)),
        program_code(R8StochasticError::RemainingAccountsNotEmpty),
        &[listing_address(&mint)],
    );
}
