//! The program's client, in Rust: address derivation, instruction builders,
//! decoders, and the token fixtures the cases plant.
//!
//! `litesvm` 0.16 and `anchor-lang` 1.1.2 share one `Address`, so `Pubkey`,
//! `AccountMeta` and `Instruction` are the same types on both sides. The ids
//! this module needs are taken from ANCHOR.

use anchor_lang::solana_program::program_option::COption;
use anchor_lang::solana_program::program_pack::Pack;
use anchor_lang::{
    AccountDeserialize, AnchorDeserialize, Discriminator, InstructionData, ToAccountMetas,
};
use anchor_spl::token_2022::spl_token_2022::extension::transfer_fee::TransferFeeConfig;
use anchor_spl::token_2022::spl_token_2022::extension::{
    BaseStateWithExtensions, StateWithExtensions,
};
use solana_instruction::Instruction;
use solana_pubkey::Pubkey;

pub use anchor_spl::token_2022::spl_token_2022::extension::ExtensionType;
pub use r8_stochastic::errors::R8StochasticError;
pub use r8_stochastic::events::{
    ConfigInitialized, Deposited, ListingAdded, ListingSet, OperatorSet, PausedSet,
    ProtocolAuthoritySet, RootPublished, Withdrawn,
};
pub use r8_stochastic::state::{Config, Listing, PaidRecord};

/// The program's own id — derived from the program crate's `r8_stochastic::ID`
/// rather than printed a second time as a literal. The one remaining gap — a
/// `.so` on disk built from a different configuration than this crate — is
/// what [`crate::harness::assert_built_configuration`] closes.
pub const PROGRAM_ID: Pubkey = r8_stochastic::ID;

pub const SYSTEM_PROGRAM_ID: Pubkey = anchor_lang::system_program::ID;

/// Classic SPL Token.
pub const TOKEN_PROGRAM_ID: Pubkey = anchor_spl::token::ID;

/// Token-2022.
pub const TOKEN_2022_PROGRAM_ID: Pubkey = anchor_spl::token_2022::ID;

/// The associated token account program, which `LiteSVM::new()` bundles.
pub const ASSOCIATED_TOKEN_PROGRAM_ID: Pubkey = anchor_spl::associated_token::ID;

/// The seed of the PDA `#[event_cpi]` adds to every instruction that emits.
const EVENT_AUTHORITY_SEED: &[u8] = b"__event_authority";

fn pda(seeds: &[&[u8]]) -> (Pubkey, u8) {
    Pubkey::find_program_address(seeds, &PROGRAM_ID)
}

pub fn event_authority() -> Pubkey {
    pda(&[EVENT_AUTHORITY_SEED]).0
}

/// The `Config` PDA and its canonical bump: seeds `["config"]`. Derived here,
/// not read off the account, so a case asserts the stored bump instead of
/// restating it.
pub fn config_address_and_bump() -> (Pubkey, u8) {
    pda(&[r8_stochastic::constants::CONFIG_SEED])
}

pub fn config_address() -> Pubkey {
    config_address_and_bump().0
}

/// A mint's `Listing` PDA and bump: seeds `["listing", mint]`.
pub fn listing_address_and_bump(mint: &Pubkey) -> (Pubkey, u8) {
    pda(&[r8_stochastic::constants::LISTING_SEED, mint.as_ref()])
}

pub fn listing_address(mint: &Pubkey) -> Pubkey {
    listing_address_and_bump(mint).0
}

/// A mint's Vault token account PDA and bump: seeds `["vault", mint]`.
pub fn vault_address_and_bump(mint: &Pubkey) -> (Pubkey, u8) {
    pda(&[r8_stochastic::constants::VAULT_SEED, mint.as_ref()])
}

pub fn vault_address(mint: &Pubkey) -> Pubkey {
    vault_address_and_bump(mint).0
}

/// A receiver's paid record in a mint, a PDA: seeds `["paid", receiver, mint]`.
pub fn paid_record_address(receiver: &Pubkey, mint: &Pubkey) -> Pubkey {
    pda(&[
        r8_stochastic::constants::PAID_SEED,
        receiver.as_ref(),
        mint.as_ref(),
    ])
    .0
}

/// `owner`'s associated token account in `mint` under `token_program`.
pub fn associated_token_address(owner: &Pubkey, mint: &Pubkey, token_program: &Pubkey) -> Pubkey {
    anchor_spl::associated_token::get_associated_token_address_with_program_id(
        owner,
        mint,
        token_program,
    )
}

pub fn bpf_loader_upgradeable_id() -> Pubkey {
    anchor_lang::solana_program::bpf_loader_upgradeable::ID
}

/// The `ProgramData` PDA every upgradeable program has — Anchor's own
/// derivation helper, so this crate cannot drift from what
/// `initialize_config`'s `seeds`/`seeds::program` constraint checks.
pub fn program_data_address(program_id: &Pubkey) -> Pubkey {
    anchor_lang::solana_program::bpf_loader_upgradeable::get_program_data_address(program_id)
}

/// A `ProgramData` header's bytes, bincode-encoded exactly as the BPF Loader
/// Upgradeable writes one: `Account<'info, ProgramData>` accepts nothing else.
pub fn program_data_bytes(upgrade_authority: Option<Pubkey>) -> Vec<u8> {
    let state =
        anchor_lang::solana_program::bpf_loader_upgradeable::UpgradeableLoaderState::ProgramData {
            slot: 0,
            upgrade_authority_address: upgrade_authority,
        };
    bincode::serialize(&state).expect("bincode-encode UpgradeableLoaderState::ProgramData")
}

fn instruction(accounts: impl ToAccountMetas, data: Vec<u8>) -> Instruction {
    Instruction {
        program_id: PROGRAM_ID,
        data,
        accounts: accounts.to_account_metas(None),
    }
}

/// `initialize_config(protocol_authority, operator)`. `upgrade_authority` and
/// `payer` both sign.
pub struct InitializeConfigParams {
    pub program_data: Pubkey,
    pub upgrade_authority: Pubkey,
    pub payer: Pubkey,
    pub protocol_authority: Pubkey,
    pub operator: Pubkey,
}

pub fn initialize_config_ix(params: &InitializeConfigParams) -> Instruction {
    let accounts = r8_stochastic::accounts::InitializeConfig {
        config: config_address(),
        program_data: params.program_data,
        upgrade_authority: params.upgrade_authority,
        payer: params.payer,
        system_program: SYSTEM_PROGRAM_ID,
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    let data = r8_stochastic::instruction::InitializeConfig {
        protocol_authority: params.protocol_authority,
        operator: params.operator,
    };
    instruction(accounts, data.data())
}

/// `add_listing()` for `mint` under `token_program`. `protocol_authority` and
/// `payer` both sign.
pub struct AddListingParams {
    pub protocol_authority: Pubkey,
    pub payer: Pubkey,
    pub mint: Pubkey,
    pub token_program: Pubkey,
}

pub fn add_listing_ix(params: &AddListingParams) -> Instruction {
    let accounts = r8_stochastic::accounts::AddListing {
        config: config_address(),
        protocol_authority: params.protocol_authority,
        payer: params.payer,
        mint: params.mint,
        listing: listing_address(&params.mint),
        vault: vault_address(&params.mint),
        token_program: params.token_program,
        system_program: SYSTEM_PROGRAM_ID,
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    instruction(accounts, r8_stochastic::instruction::AddListing {}.data())
}

/// `set_listing(deposits_open)` over the listing of `mint`.
pub fn set_listing_ix(
    protocol_authority: &Pubkey,
    mint: &Pubkey,
    deposits_open: bool,
) -> Instruction {
    let accounts = r8_stochastic::accounts::SetListing {
        config: config_address(),
        protocol_authority: *protocol_authority,
        listing: listing_address(mint),
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    instruction(
        accounts,
        r8_stochastic::instruction::SetListing { deposits_open }.data(),
    )
}

/// `deposit(receiver, amount)` of `mint` out of `source`. `depositor` signs.
pub struct DepositParams {
    pub mint: Pubkey,
    pub depositor: Pubkey,
    pub source: Pubkey,
    pub token_program: Pubkey,
    pub receiver: Pubkey,
    pub amount: u64,
}

pub fn deposit_ix(params: &DepositParams) -> Instruction {
    let accounts = r8_stochastic::accounts::Deposit {
        config: config_address(),
        listing: listing_address(&params.mint),
        mint: params.mint,
        vault: vault_address(&params.mint),
        depositor: params.depositor,
        source: params.source,
        token_program: params.token_program,
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    let data = r8_stochastic::instruction::Deposit {
        receiver: params.receiver,
        amount: params.amount,
    };
    instruction(accounts, data.data())
}

pub fn set_paused_ix(protocol_authority: &Pubkey, paused: bool) -> Instruction {
    let accounts = r8_stochastic::accounts::SetPaused {
        config: config_address(),
        protocol_authority: *protocol_authority,
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    instruction(
        accounts,
        r8_stochastic::instruction::SetPaused { paused }.data(),
    )
}

pub fn set_protocol_authority_ix(protocol_authority: &Pubkey, successor: &Pubkey) -> Instruction {
    let accounts = r8_stochastic::accounts::SetProtocolAuthority {
        config: config_address(),
        protocol_authority: *protocol_authority,
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    let data = r8_stochastic::instruction::SetProtocolAuthority {
        protocol_authority: *successor,
    };
    instruction(accounts, data.data())
}

pub fn set_operator_ix(protocol_authority: &Pubkey, operator: &Pubkey) -> Instruction {
    let accounts = r8_stochastic::accounts::SetOperator {
        config: config_address(),
        protocol_authority: *protocol_authority,
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    let data = r8_stochastic::instruction::SetOperator {
        operator: *operator,
    };
    instruction(accounts, data.data())
}

pub fn publish_root_ix(operator: &Pubkey, root: [u8; 32]) -> Instruction {
    let accounts = r8_stochastic::accounts::PublishRoot {
        config: config_address(),
        operator: *operator,
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    instruction(
        accounts,
        r8_stochastic::instruction::PublishRoot { root }.data(),
    )
}

/// `withdraw(balance, released, proof, expected_root)` of `receiver`'s entry in
/// `mint`, to the receiver's associated token account under `token_program`.
/// `sender` signs.
pub struct WithdrawParams {
    pub receiver: Pubkey,
    pub mint: Pubkey,
    pub sender: Pubkey,
    pub token_program: Pubkey,
    pub balance: u64,
    pub released: u64,
    pub proof: Vec<[u8; 32]>,
    pub expected_root: [u8; 32],
}

pub fn withdraw_ix(params: &WithdrawParams) -> Instruction {
    let accounts = r8_stochastic::accounts::Withdraw {
        config: config_address(),
        listing: listing_address(&params.mint),
        mint: params.mint,
        vault: vault_address(&params.mint),
        receiver: params.receiver,
        receiver_token_account: associated_token_address(
            &params.receiver,
            &params.mint,
            &params.token_program,
        ),
        paid_record: paid_record_address(&params.receiver, &params.mint),
        sender: params.sender,
        token_program: params.token_program,
        associated_token_program: ASSOCIATED_TOKEN_PROGRAM_ID,
        system_program: SYSTEM_PROGRAM_ID,
        event_authority: event_authority(),
        program: PROGRAM_ID,
    };
    let data = r8_stochastic::instruction::Withdraw {
        balance: params.balance,
        released: params.released,
        proof: params.proof.clone(),
        expected_root: params.expected_root,
    };
    instruction(accounts, data.data())
}

pub fn decode_config(data: &[u8]) -> Config {
    Config::try_deserialize(&mut &data[..]).expect("decode Config")
}

pub fn decode_listing(data: &[u8]) -> Listing {
    Listing::try_deserialize(&mut &data[..]).expect("decode Listing")
}

pub fn decode_paid_record(data: &[u8]) -> PaidRecord {
    PaidRecord::try_deserialize(&mut &data[..]).expect("decode PaidRecord")
}

/// `emit_cpi!` payloads arrive as inner-instruction data on a self-CPI, not as
/// a log line.
///
/// Wire shape: `[8-byte self-CPI tag][8-byte event discriminator][borsh]`.
pub fn decode_event<E: Discriminator + AnchorDeserialize>(data: &[u8]) -> Option<E> {
    let tag = anchor_lang::event::EVENT_IX_TAG_LE;
    if data.len() < tag.len() + E::DISCRIMINATOR.len() {
        return None;
    }
    let (prefix, rest) = data.split_at(tag.len());
    if prefix != tag {
        return None;
    }
    let (discriminator, payload) = rest.split_at(E::DISCRIMINATOR.len());
    if discriminator != E::DISCRIMINATOR {
        return None;
    }
    Some(E::deserialize(&mut &payload[..]).expect("decode event payload"))
}

/// The first event of type `E` in a transaction's inner instructions.
pub fn find_event<E: Discriminator + AnchorDeserialize>(datas: &[Vec<u8>]) -> Option<E> {
    datas.iter().find_map(|data| decode_event::<E>(data))
}

/// The on-the-wire numeric code of a program error variant — read from the
/// enum, never retyped, so a renumbering moves every assertion at once.
pub fn program_code(error: R8StochasticError) -> u32 {
    u32::from(error)
}

/// The framework codes the cases pin by name.
pub fn anchor_code(error: anchor_lang::error::ErrorCode) -> u32 {
    error as u32
}

/// `SystemError::AccountAlreadyInUse` — what `init` meets at an address that
/// is already allocated, surfaced by the System program as custom code 0.
pub const ACCOUNT_ALREADY_IN_USE: u32 = 0;

// ── token fixtures ──────────────────────────────────────────────────────────
//
// A Token-2022 mint, written by hand (r8-contracts' fixtures):
//
//   0..82     the classic mint base — byte-identical under both programs
//   82..165   zero padding to a token account's length
//   165       the account-type tag, 1 = Mint
//   166..     TLV entries: type u16 LE, length u16 LE, value
//
// The extension discriminants and value lengths come from the crate; every
// TLV byte is written here, so the program's reader is what the cases prove.

/// The classic mint layout, and the prefix of every Token-2022 mint.
pub const MINT_BASE_LEN: usize = anchor_spl::token::spl_token::state::Mint::LEN;
/// A classic token account's length, where a Token-2022 extended state's
/// account-type tag sits.
pub const BASE_ACCOUNT_LEN: usize = anchor_spl::token::spl_token::state::Account::LEN;
const ACCOUNT_TYPE_MINT: u8 = 1;
/// The account-type byte plus the TLV header (`type: u16`, `length: u16`).
const TLV_HEADER_LEN: usize = 1 + 4;

/// A mint's 82-byte base, initialised, with no authority.
pub fn mint_data(decimals: u8) -> Vec<u8> {
    let mint = anchor_spl::token::spl_token::state::Mint {
        mint_authority: COption::None,
        supply: 0,
        decimals,
        is_initialized: true,
        freeze_authority: COption::None,
    };
    let mut data = vec![0u8; MINT_BASE_LEN];
    anchor_spl::token::spl_token::state::Mint::pack_into_slice(&mint, &mut data);
    data
}

/// A classic token account's 165 bytes, initialised.
pub fn token_account_data(mint: &Pubkey, owner: &Pubkey, amount: u64) -> Vec<u8> {
    let account = anchor_spl::token::spl_token::state::Account {
        mint: *mint,
        owner: *owner,
        amount,
        delegate: COption::None,
        state: anchor_spl::token::spl_token::state::AccountState::Initialized,
        is_native: COption::None,
        delegated_amount: 0,
        close_authority: COption::None,
    };
    let mut data = vec![0u8; BASE_ACCOUNT_LEN];
    anchor_spl::token::spl_token::state::Account::pack_into_slice(&account, &mut data);
    data
}

/// One sized extension's value length: a mint carrying exactly that extension
/// is `BASE_ACCOUNT_LEN + 1 + 4 + value`.
pub fn extension_value_len(extension: ExtensionType) -> usize {
    ExtensionType::try_calculate_account_len::<anchor_spl::token_2022::spl_token_2022::state::Mint>(
        &[extension],
    )
    .expect("a sized extension")
        - BASE_ACCOUNT_LEN
        - TLV_HEADER_LEN
}

/// A TLV entry whose value is all zeroes.
pub fn zeroed_extension(extension: ExtensionType) -> (u16, Vec<u8>) {
    (
        u16::from(extension),
        vec![0u8; extension_value_len(extension)],
    )
}

/// A transfer fee of `basis_points` on both epochs, uncapped: the maximum fee
/// is `u64::MAX`. The value is two 32-byte authorities, `withheld_amount` (8),
/// then the older and the newer `TransferFee` (epoch 8, maximum_fee 8, bps 2).
pub fn transfer_fee_config(basis_points: u16) -> (u16, Vec<u8>) {
    let (kind, mut value) = zeroed_extension(ExtensionType::TransferFeeConfig);
    let mut at = 32 + 32 + 8;
    for _ in 0..2 {
        value[at + 8..at + 16].copy_from_slice(&u64::MAX.to_le_bytes());
        value[at + 16..at + 18].copy_from_slice(&basis_points.to_le_bytes());
        at += 18;
    }
    (kind, value)
}

/// The hook slot: an authority (32) and a program id (32), the authority
/// unset.
pub fn transfer_hook(program: Option<Pubkey>) -> (u16, Vec<u8>) {
    let (kind, mut value) = zeroed_extension(ExtensionType::TransferHook);
    if let Some(program) = program {
        value[32..64].copy_from_slice(&program.to_bytes());
    }
    (kind, value)
}

/// `AccountState`: 1 = Initialized (admitted), 2 = Frozen (refused).
pub const ACCOUNT_STATE_INITIALIZED: u8 = 1;
pub const ACCOUNT_STATE_FROZEN: u8 = 2;

pub fn default_account_state(state: u8) -> (u16, Vec<u8>) {
    (u16::from(ExtensionType::DefaultAccountState), vec![state])
}

/// An authority (32) and the `paused` flag (1).
pub fn pausable(paused: bool) -> (u16, Vec<u8>) {
    let (kind, mut value) = zeroed_extension(ExtensionType::Pausable);
    *value.last_mut().expect("a non-empty value") = u8::from(paused);
    (kind, value)
}

/// A Token-2022 mint written by hand: the base, padding to 165, the
/// account-type tag, then one TLV entry per `(type, value)` pair. The bytes
/// must be a mint Token-2022 itself accepts: `mint` is an `InterfaceAccount`,
/// whose loader unpacks through the token program's own reader.
pub fn token_2022_mint_data(decimals: u8, entries: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut data = mint_data(decimals);
    data.resize(BASE_ACCOUNT_LEN, 0);
    data.push(ACCOUNT_TYPE_MINT);
    for (extension, value) in entries {
        data.extend_from_slice(&extension.to_le_bytes());
        data.extend_from_slice(&(u16::try_from(value.len()).expect("a TLV length")).to_le_bytes());
        data.extend_from_slice(value);
    }
    data
}

/// The account extensions a token account of this Token-2022 mint must carry,
/// and the length that dictates — the crate's own mapping, never a hand list.
pub fn required_account_len(mint_data: &[u8]) -> usize {
    let mint = StateWithExtensions::<anchor_spl::token_2022::spl_token_2022::state::Mint>::unpack(
        mint_data,
    )
    .expect("the fixture is a mint Token-2022 accepts");
    let required = ExtensionType::get_required_init_account_extensions(
        &mint.get_extension_types().expect("the TLV region walks"),
    );
    ExtensionType::try_calculate_account_len::<
        anchor_spl::token_2022::spl_token_2022::state::Account,
    >(&required)
    .expect("a sized account")
}

/// A Token-2022 token account's extension types, read off its bytes.
pub fn account_extensions(data: &[u8]) -> Vec<ExtensionType> {
    StateWithExtensions::<anchor_spl::token_2022::spl_token_2022::state::Account>::unpack(data)
        .expect("a Token-2022 token account")
        .get_extension_types()
        .expect("the TLV region walks")
}

/// What Token-2022 withholds from a transfer of `amount` of this mint at
/// `epoch`: its own `calculate_epoch_fee` on the mint's decoded config.
pub fn transfer_fee(mint_data: &[u8], epoch: u64, amount: u64) -> u64 {
    StateWithExtensions::<anchor_spl::token_2022::spl_token_2022::state::Mint>::unpack(mint_data)
        .expect("a Token-2022 mint")
        .get_extension::<TransferFeeConfig>()
        .expect("a TransferFeeConfig")
        .calculate_epoch_fee(epoch, amount)
        .expect("a fee")
}

/// The 165-byte base both token programs share: a balance, a mint, an owner.
pub fn decode_token_account(data: &[u8]) -> anchor_spl::token::spl_token::state::Account {
    anchor_spl::token::spl_token::state::Account::unpack(&data[..BASE_ACCOUNT_LEN])
        .expect("decode a token account")
}

/// `create_account` from the System program.
pub fn create_account_ix(
    payer: &Pubkey,
    new_account: &Pubkey,
    lamports: u64,
    space: usize,
    owner: &Pubkey,
) -> Instruction {
    anchor_lang::solana_program::system_instruction::create_account(
        payer,
        new_account,
        lamports,
        space as u64,
        owner,
    )
}

/// `InitializeAccount3` addressed to a CHOSEN token program; the wire format
/// is the same under both.
pub fn initialize_account3_ix(
    token_program: &Pubkey,
    account: &Pubkey,
    mint: &Pubkey,
    owner: &Pubkey,
) -> Instruction {
    let mut instruction = anchor_spl::token::spl_token::instruction::initialize_account3(
        &TOKEN_PROGRAM_ID,
        account,
        mint,
        owner,
    )
    .expect("build initialize_account3");
    instruction.program_id = *token_program;
    instruction
}
