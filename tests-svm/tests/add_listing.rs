//! `add_listing`: the protocol authority lists a mint under either token program
//! and creates its Vault; a Token-2022 mint is admitted by r8-contracts'
//! rules (ADR-0002 §1).

use litesvm::types::TransactionMetadata;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::perturb::*;
use tests_svm::world::World;

const DECIMALS: u8 = 6;

/// The accounts an `add_listing` of `mint` would create.
fn created(mint: &Key) -> [Key; 2] {
    [listing_address(mint), vault_address(mint)]
}

/// The listing and the Vault of `mint` as `add_listing` must leave them.
fn assert_listed(world: &World, mint: &Key, token_program: &Key) {
    let (listing_key, listing_bump) = listing_address_and_bump(mint);
    let (vault, vault_bump) = vault_address_and_bump(mint);

    assert_eq!(account_owner(&world.svm, &listing_key), Some(PROGRAM_ID));
    assert!(is_rent_exempt(&world.svm, &listing_key));
    let listing = world.listing(mint);
    assert_eq!(listing.mint, *mint);
    assert_eq!(listing.token_program, *token_program);
    assert!(listing.deposits_open);
    assert_eq!(listing.bump, listing_bump);
    assert_eq!(listing.vault_bump, vault_bump);

    assert_eq!(account_owner(&world.svm, &vault), Some(*token_program));
    assert!(is_rent_exempt(&world.svm, &vault));
    let token_account = decode_token_account(&account_data(&world.svm, &vault).expect("vault"));
    assert_eq!(token_account.mint, *mint);
    assert_eq!(token_account.owner, config_address());
    assert_eq!(token_account.amount, 0);
}

fn assert_listing_added(meta: &TransactionMetadata, mint: &Key, token_program: &Key) {
    let event = find_event::<ListingAdded>(&inner_instruction_data(meta))
        .expect("ListingAdded was emitted");
    assert_eq!(event.mint, *mint);
    assert_eq!(event.token_program, *token_program);
    assert_eq!(event.vault, vault_address(mint));
}

/// Case 6.
#[test]
fn a_classic_mint_is_listed_with_its_vault() {
    let mut world = World::initialized();
    let mint = put_classic_mint(&mut world.svm, DECIMALS);

    let meta = succeeded(world.list(&mint));

    assert_listed(&world, &mint, &TOKEN_PROGRAM_ID);
    let vault = account_data(&world.svm, &vault_address(&mint)).expect("vault");
    assert_eq!(vault.len(), BASE_ACCOUNT_LEN);
    assert_listing_added(&meta, &mint, &TOKEN_PROGRAM_ID);
}

/// Case 7. The Vault carries `TransferFeeAmount` and the length the mint's
/// extension set requires, computed through the crate's own mapping.
#[test]
fn a_transfer_fee_mint_is_listed_with_a_vault_sized_for_it() {
    let mut world = World::initialized();
    let data = token_2022_mint_data(DECIMALS, &[transfer_fee_config(100)]);
    let mint = put_token_2022_mint(&mut world.svm, data.clone());

    let meta = succeeded(world.list(&mint));

    assert_listed(&world, &mint, &TOKEN_2022_PROGRAM_ID);
    let vault = account_data(&world.svm, &vault_address(&mint)).expect("vault");
    assert_eq!(vault.len(), required_account_len(&data));
    assert!(vault.len() > BASE_ACCOUNT_LEN);
    assert!(account_extensions(&vault).contains(&ExtensionType::TransferFeeAmount));
    assert_listing_added(&meta, &mint, &TOKEN_2022_PROGRAM_ID);
}

/// Case 8, and the two admitted states of the hook and the pause: a
/// permanent delegate (set), a hook slot naming no program, a pausable mint
/// that is not paused. Each is the protocol authority's review.
#[test]
fn the_reviewed_extensions_are_admitted() {
    let mut world = World::initialized();
    let (kind, mut delegate) = zeroed_extension(ExtensionType::PermanentDelegate);
    delegate.copy_from_slice(&Key::new_unique().to_bytes());

    for entry in [(kind, delegate), transfer_hook(None), pausable(false)] {
        let data = token_2022_mint_data(DECIMALS, &[entry]);
        let mint = put_token_2022_mint(&mut world.svm, data.clone());
        let meta = succeeded(world.list(&mint));
        assert_listed(&world, &mint, &TOKEN_2022_PROGRAM_ID);
        let vault = account_data(&world.svm, &vault_address(&mint)).expect("vault");
        assert_eq!(vault.len(), required_account_len(&data));
        assert_listing_added(&meta, &mint, &TOKEN_2022_PROGRAM_ID);
    }
}

/// Cases 9–12. Each of the four rows is refused, and nothing is created.
#[test]
fn the_four_rows_are_refused() {
    let mut world = World::initialized();
    for (label, entry) in [
        (
            "NonTransferable",
            zeroed_extension(ExtensionType::NonTransferable),
        ),
        (
            "TransferHook with a program",
            transfer_hook(Some(Key::new_unique())),
        ),
        (
            "DefaultAccountState Frozen",
            default_account_state(ACCOUNT_STATE_FROZEN),
        ),
        ("Pausable paused", pausable(true)),
    ] {
        let mint = put_token_2022_mint(&mut world.svm, token_2022_mint_data(DECIMALS, &[entry]));
        let instruction = world.add_listing_ix_as(&world.protocol_authority, &mint);
        let protocol_authority = world.protocol_authority.insecure_clone();
        let failure = expect_rejected(
            &mut world.svm,
            &world.payer,
            &[&protocol_authority],
            instruction,
            program_code(R8StochasticError::MintExtensionRefused),
            &created(&mint),
        );
        for address in created(&mint) {
            assert!(
                !account_exists(&world.svm, &address),
                "{label}: {address} was created; {:?}",
                failure.err
            );
        }
    }
}

/// A Token-2022 mint whose TLV region holds a type no Token-2022 release has
/// assigned. Measured, not assumed: Anchor's `init` of the Vault walks the
/// region to size the account BEFORE the handler's admission runs, and
/// fails there with a raw `InvalidAccountData`, not with
/// `MintExtensionRefused`. Nothing is created either way.
#[test]
fn an_unreadable_tlv_region_is_refused_before_the_handler() {
    let mut world = World::initialized();
    let mint = put_token_2022_mint(
        &mut world.svm,
        token_2022_mint_data(DECIMALS, &[(0xF00D, vec![0u8; 8])]),
    );
    let instruction = world.add_listing_ix_as(&world.protocol_authority, &mint);
    let failure = failed(world.send_as_protocol_authority(instruction));
    println!("unreadable TLV region: {:?}", failure.err);
    assert_eq!(error_code(&failure), None, "{:?}", failure.err);
    for address in created(&mint) {
        assert!(!account_exists(&world.svm, &address));
    }
}

/// Case 13. A Token-2022 token ACCOUNT, and an account of the multisig length,
/// presented as the mint. `mint` is an `InterfaceAccount<Mint>`, whose loader
/// unpacks through Token-2022's own reader and refuses both before the
/// handler body: the observed error is not a custom code (r8-contracts
/// observes the same at its listing).
#[test]
fn an_account_that_is_not_a_mint_is_refused_before_the_handler() {
    let mut world = World::initialized();
    let fee_mint = put_token_2022_mint(
        &mut world.svm,
        token_2022_mint_data(DECIMALS, &[transfer_fee_config(100)]),
    );
    let token_account = put_token_account(
        &mut world.svm,
        &world.payer.insecure_clone(),
        &fee_mint,
        &Key::new_unique(),
        0,
    );
    let mut multisig = token_2022_mint_data(DECIMALS, &[transfer_fee_config(100)]);
    multisig.resize(anchor_spl_multisig_len(), 0);
    let multisig = put_token_2022_mint(&mut world.svm, multisig);

    for (label, impostor) in [
        ("a token account", token_account),
        ("the multisig length", multisig),
    ] {
        let instruction = world.add_listing_ix_as(&world.protocol_authority, &impostor);
        let failure = failed(world.send_as_protocol_authority(instruction));
        println!("{label}: {:?}", failure.err);
        assert_eq!(error_code(&failure), None, "{label}: {:?}", failure.err);
        for address in created(&impostor) {
            assert!(!account_exists(&world.svm, &address), "{label}");
        }
    }
}

fn anchor_spl_multisig_len() -> usize {
    use anchor_lang::solana_program::program_pack::Pack;
    anchor_spl::token::spl_token::state::Multisig::LEN
}

/// Case 14. A stranger and the operator, each signing as the protocol authority.
#[test]
fn a_signer_that_is_not_the_protocol_authority_is_refused() {
    let mut world = World::initialized();
    let mint = put_classic_mint(&mut world.svm, DECIMALS);
    for signer in [Keypair::new(), world.operator.insecure_clone()] {
        let instruction = world.add_listing_ix_as(&signer, &mint);
        expect_rejected(
            &mut world.svm,
            &world.payer,
            &[&signer],
            instruction,
            program_code(R8StochasticError::NotProtocolAuthority),
            &created(&mint),
        );
    }
}

/// Case 15.
#[test]
fn the_same_mint_is_listed_once() {
    let mut world = World::initialized();
    let mint = world.listed_classic_mint(DECIMALS);
    let instruction = world.add_listing_ix_as(&world.protocol_authority, &mint);
    let protocol_authority = world.protocol_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&protocol_authority],
        instruction,
        ACCOUNT_ALREADY_IN_USE,
        &created(&mint),
    );
}

/// Case 16.
#[test]
fn a_mint_is_listed_while_paused() {
    let mut world = World::initialized();
    succeeded(
        world.send_as_protocol_authority(set_paused_ix(&world.protocol_authority.pubkey(), true)),
    );
    assert!(world.config().paused);
    let mint = put_classic_mint(&mut world.svm, DECIMALS);
    succeeded(world.list(&mint));
    assert_listed(&world, &mint, &TOKEN_PROGRAM_ID);
}

/// Case 34, `add_listing`.
#[test]
fn add_listing_refuses_a_remaining_account() {
    let mut world = World::initialized();
    let mint = put_classic_mint(&mut world.svm, DECIMALS);
    let instruction =
        with_remaining_account(world.add_listing_ix_as(&world.protocol_authority, &mint));
    let protocol_authority = world.protocol_authority.insecure_clone();
    expect_rejected(
        &mut world.svm,
        &world.payer,
        &[&protocol_authority],
        instruction,
        program_code(R8StochasticError::RemainingAccountsNotEmpty),
        &created(&mint),
    );
}
