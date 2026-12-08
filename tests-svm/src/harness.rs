//! The machine: one `LiteSVM` per test, the built `.so`, and the
//! account/transaction accessors the cases read.

use std::path::PathBuf;

use anchor_lang::prelude::Clock;
use anchor_lang::solana_program::bpf_loader_upgradeable::UpgradeableLoaderState;

use litesvm::types::{FailedTransactionMetadata, TransactionMetadata};
pub use litesvm::LiteSVM;
use solana_account::Account;
use solana_compute_budget_interface::ComputeBudgetInstruction;
use solana_instruction::error::InstructionError;
use solana_instruction::Instruction;
pub use solana_keypair::Keypair;
use solana_message::{v0, AddressLookupTableAccount, Message, VersionedMessage};
use solana_native_token::LAMPORTS_PER_SOL;
use solana_pubkey::Pubkey;
pub use solana_pubkey::Pubkey as Key;
pub use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;
use solana_transaction::Transaction;
use solana_transaction_error::TransactionError;

use crate::client::{
    create_account_ix, decode_token_account, initialize_account3_ix, mint_data,
    program_data_address, program_data_bytes, required_account_len, token_account_data, PROGRAM_ID,
    TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
};

/// The harness prepends a compute-unit limit to every transaction. It is a
/// harness convention and not an on-chain rule: with it, an instruction above
/// the runtime's 200k default fails on its own gate rather than on the budget.
pub const COMPUTE_UNIT_LIMIT: u32 = 400_000;

fn repo_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repository root")
        .join(relative)
}

pub fn program_so() -> PathBuf {
    repo_path("target/deploy/r8_stochastic.so")
}

fn idl_path() -> PathBuf {
    repo_path("target/idl/r8_stochastic.json")
}

/// The repository's `Anchor.toml`, for the cases that hold its duplicated
/// program ids to `declare_id!`.
pub fn anchor_toml() -> String {
    std::fs::read_to_string(repo_path("Anchor.toml")).expect("read Anchor.toml")
}

/// **The build-configuration gate.** Two independent things have to agree for
/// a run to mean anything: `PROGRAM_ID`, which this crate compiles from
/// `r8_stochastic::ID` under its own feature set, and `target/deploy/r8_stochastic.so`,
/// which the last `scripts/build-program.sh` produced under whatever features
/// THAT invocation was given. Nothing links them — so building one configuration
/// and testing the other is a live mistake, and without this gate it surfaces
/// as every case failing with `DeclaredProgramIdMismatch` (4100) and no
/// statement of why.
///
/// Anchor writes the id it compiled into `target/idl/r8_stochastic.json` next to the
/// `.so` it wrote in the same run, so that one string identifies the
/// artifact's configuration. Comparing it here names the mismatch at the first
/// test.
pub fn assert_built_configuration() {
    let idl = std::fs::read_to_string(idl_path()).expect(
        "read target/idl/r8_stochastic.json — scripts/build-program.sh writes it beside \
         target/deploy/r8_stochastic.so, and without it there is nothing that says which \
         configuration the .so is",
    );
    let value: serde_json::Value = serde_json::from_str(&idl).expect("parse the IDL");
    let address = value["address"]
        .as_str()
        .expect("the IDL carries an address");
    assert_eq!(
        address,
        PROGRAM_ID.to_string(),
        "the .so in target/deploy is stale: its IDL declares {address}, this run expects \
         {PROGRAM_ID}. Rebuild — `scripts/build-program.sh`."
    );
}

/// A fresh SVM with the built `.so` at the id it declares, deployed under the
/// upgradeable loader, plus the classic SPL Token and the Token-2022 that
/// `LiteSVM::new()` bundles.
pub fn new_svm() -> LiteSVM {
    assert_built_configuration();
    let mut svm = LiteSVM::new();
    svm.add_program_from_file(PROGRAM_ID, program_so())
        .expect("load r8_stochastic.so");
    svm
}

pub fn funded_keypair(svm: &mut LiteSVM) -> Keypair {
    let keypair = Keypair::new();
    svm.airdrop(&keypair.pubkey(), 100 * LAMPORTS_PER_SOL)
        .expect("airdrop");
    keypair
}

/// Sets the upgrade authority in `program_id`'s `ProgramData`.
/// `LiteSVM::add_program_from_file` deploys under the upgradeable loader with
/// NO upgrade authority (`litesvm-0.16.0/src/lib.rs:1075`), so only the header
/// is rewritten and the program's code after it stays. Returns the address.
pub fn put_program_data(
    svm: &mut LiteSVM,
    program_id: &Pubkey,
    upgrade_authority: Option<Pubkey>,
) -> Pubkey {
    let address = program_data_address(program_id);
    let mut account = svm
        .get_account(&address)
        .expect("the loader wrote a ProgramData account");
    let header = program_data_bytes(upgrade_authority);
    account.data[..UpgradeableLoaderState::size_of_programdata_metadata()].fill(0);
    account.data[..header.len()].copy_from_slice(&header);
    svm.set_account(address, account)
        .expect("rewrite the ProgramData header");
    address
}

/// The `Clock` sysvar's `unix_timestamp` — what the week is measured on.
pub fn unix_timestamp(svm: &LiteSVM) -> i64 {
    svm.get_sysvar::<Clock>().unix_timestamp
}

/// Moves the `Clock` sysvar's `unix_timestamp`, nothing else.
pub fn set_unix_timestamp(svm: &mut LiteSVM, unix_timestamp: i64) {
    let mut clock = svm.get_sysvar::<Clock>();
    clock.unix_timestamp = unix_timestamp;
    svm.set_sysvar(&clock);
}

/// The `Clock` sysvar's epoch — what a transfer fee schedule is chosen by.
pub fn epoch(svm: &LiteSVM) -> u64 {
    svm.get_sysvar::<Clock>().epoch
}

/// A classic SPL Token mint, written directly.
pub fn put_classic_mint(svm: &mut LiteSVM, decimals: u8) -> Pubkey {
    put_account(svm, mint_data(decimals), TOKEN_PROGRAM_ID)
}

/// A Token-2022 mint from its raw bytes, written directly.
pub fn put_token_2022_mint(svm: &mut LiteSVM, data: Vec<u8>) -> Pubkey {
    put_account(svm, data, TOKEN_2022_PROGRAM_ID)
}

/// A token account holding `amount` of `mint`, owned by `owner`, under the
/// mint's own token program.
///
/// Classic: written directly. Token-2022: **created by the token program
/// itself**, so it carries exactly the account extensions the mint requires
/// (a fee mint's `TransferFeeAmount`); a hand-written 165-byte account would
/// be refused by the first transfer. The balance is then written into the
/// 64..72 window both programs share.
pub fn put_token_account(
    svm: &mut LiteSVM,
    payer: &Keypair,
    mint: &Pubkey,
    owner: &Pubkey,
    amount: u64,
) -> Pubkey {
    let token_program = account_owner(svm, mint).expect("the mint exists");
    if token_program == TOKEN_PROGRAM_ID {
        return put_account(
            svm,
            token_account_data(mint, owner, amount),
            TOKEN_PROGRAM_ID,
        );
    }
    let mint_bytes = account_data(svm, mint).expect("the mint exists");
    let space = required_account_len(&mint_bytes);
    let account = Keypair::new();
    let address = account.pubkey();
    let lamports = svm.minimum_balance_for_rent_exemption(space);
    succeeded(send_signed(
        svm,
        &[
            create_account_ix(&payer.pubkey(), &address, lamports, space, &token_program),
            initialize_account3_ix(&token_program, &address, mint, owner),
        ],
        payer,
        &[&account],
    ));
    let mut stored = svm.get_account(&address).expect("created");
    stored.data[64..72].copy_from_slice(&amount.to_le_bytes());
    svm.set_account(address, stored).expect("fund");
    address
}

/// A token account's balance, off the 165-byte base both programs share.
pub fn token_balance(svm: &LiteSVM, address: &Pubkey) -> u64 {
    decode_token_account(&account_data(svm, address).expect("token account exists")).amount
}

/// Any account, written straight into the SVM at a fresh rent-exempt address.
/// Hostile cases build accounts a real program would refuse to produce.
pub fn put_account(svm: &mut LiteSVM, data: Vec<u8>, owner: Pubkey) -> Pubkey {
    let address = Pubkey::new_unique();
    put_account_at(svm, address, data, owner);
    address
}

/// The same write at a CHOSEN address — how a case plants an account at a PDA
/// before the instruction that would create it runs.
pub fn put_account_at(svm: &mut LiteSVM, address: Pubkey, data: Vec<u8>, owner: Pubkey) {
    svm.set_account(
        address,
        Account {
            lamports: svm.minimum_balance_for_rent_exemption(data.len()),
            data,
            owner,
            executable: false,
            rent_epoch: 0,
        },
    )
    .expect("write the account");
}

/// The lamport-donation grief: a system-owned account with lamports and NO
/// data, written directly so that one lamport is constructible.
pub fn donate_lamports(svm: &mut LiteSVM, address: Pubkey, lamports: u64) {
    svm.set_account(
        address,
        Account {
            lamports,
            data: Vec::new(),
            owner: anchor_lang::system_program::ID,
            executable: false,
            rent_epoch: 0,
        },
    )
    .expect("donate");
}

pub type TxResult = Result<TransactionMetadata, FailedTransactionMetadata>;

pub fn send(svm: &mut LiteSVM, instructions: &[Instruction], payer: &Keypair) -> TxResult {
    send_signed(svm, instructions, payer, &[])
}

/// A legacy transaction with extra signers.
///
/// A reinit case sends the SAME instruction twice on purpose. Identical bytes
/// under an identical blockhash are one signature, and the transaction cache
/// would reject the repeat as already-processed — which is not the rejection
/// under test. Expiring the blockhash after every send avoids that.
pub fn send_signed(
    svm: &mut LiteSVM,
    instructions: &[Instruction],
    payer: &Keypair,
    extra_signers: &[&Keypair],
) -> TxResult {
    send_with_limit(svm, instructions, payer, extra_signers, COMPUTE_UNIT_LIMIT)
}

/// The same send at an explicit compute-unit limit; Solana's per-transaction
/// ceiling is 1 400 000.
pub fn send_with_limit(
    svm: &mut LiteSVM,
    instructions: &[Instruction],
    payer: &Keypair,
    extra_signers: &[&Keypair],
    limit: u32,
) -> TxResult {
    let mut all = vec![ComputeBudgetInstruction::set_compute_unit_limit(limit)];
    all.extend_from_slice(instructions);
    let message = Message::new(&all, Some(&payer.pubkey()));
    let mut signers: Vec<&Keypair> = vec![payer];
    signers.extend_from_slice(extra_signers);
    let transaction = Transaction::new(&signers, message, svm.latest_blockhash());
    let result = svm.send_transaction(transaction);
    svm.expire_blockhash();
    result
}

/// Signs the transaction the harness would send **as a v0 message** and
/// returns it alongside its serialized length, the compute-budget prepends
/// included. `tables` is zero or more address lookup tables to compress the
/// message's accounts through.
pub fn signed_v0(
    svm: &LiteSVM,
    instructions: &[Instruction],
    payer: &Keypair,
    extra_signers: &[&Keypair],
    limit: u32,
    price: Option<u64>,
    tables: &[AddressLookupTableAccount],
) -> (usize, VersionedTransaction) {
    let mut all = vec![ComputeBudgetInstruction::set_compute_unit_limit(limit)];
    all.extend(price.map(ComputeBudgetInstruction::set_compute_unit_price));
    all.extend_from_slice(instructions);
    let message = v0::Message::try_compile(&payer.pubkey(), &all, tables, svm.latest_blockhash())
        .expect("compile a v0 message");
    let mut signers: Vec<&Keypair> = vec![payer];
    signers.extend_from_slice(extra_signers);
    let transaction = VersionedTransaction::try_new(VersionedMessage::V0(message), &signers)
        .expect("sign a v0 transaction");
    let size = bincode::serialize(&transaction)
        .expect("serialize the transaction")
        .len();
    (size, transaction)
}

/// Sends a transaction [`signed_v0`] built, and expires the blockhash for the
/// same reason [`send_signed`] does.
pub fn send_v0(svm: &mut LiteSVM, transaction: VersionedTransaction) -> TxResult {
    let result = svm.send_transaction(transaction);
    svm.expire_blockhash();
    result
}

/// Panics with the program logs attached — a failed `succeeded` is the case
/// telling you what the program said, not that a `Result` was `Err`.
pub fn succeeded(result: TxResult) -> TransactionMetadata {
    match result {
        Ok(meta) => meta,
        Err(failure) => panic!(
            "transaction failed: {:?}\n{}",
            failure.err,
            failure.meta.logs.join("\n")
        ),
    }
}

pub fn failed(result: TxResult) -> FailedTransactionMetadata {
    match result {
        Ok(meta) => panic!(
            "transaction succeeded unexpectedly\n{}",
            meta.logs.join("\n")
        ),
        Err(failure) => failure,
    }
}

/// The numeric code of a failed transaction. Anchor's own codes (2xxx/3xxx),
/// the program's 6xxx variants and the System program's 0 all arrive as
/// `InstructionError::Custom`, so one accessor covers them.
pub fn error_code(failure: &FailedTransactionMetadata) -> Option<u32> {
    match &failure.err {
        TransactionError::InstructionError(_, InstructionError::Custom(code)) => Some(*code),
        _ => None,
    }
}

/// `error_code` plus the logs, for an assertion message that names what the
/// program actually did.
pub fn assert_code(result: TxResult, expected: u32) -> FailedTransactionMetadata {
    let failure = failed(result);
    assert_eq!(
        error_code(&failure),
        Some(expected),
        "expected custom {expected}, got {:?}\n{}",
        failure.err,
        failure.meta.logs.join("\n")
    );
    failure
}

pub fn account_data(svm: &LiteSVM, address: &Pubkey) -> Option<Vec<u8>> {
    svm.get_account(address).map(|account| account.data)
}

pub fn account_owner(svm: &LiteSVM, address: &Pubkey) -> Option<Pubkey> {
    svm.get_account(address).map(|account| account.owner)
}

pub fn account_exists(svm: &LiteSVM, address: &Pubkey) -> bool {
    svm.get_account(address)
        .is_some_and(|account| account.lamports > 0 || !account.data.is_empty())
}

pub fn account_lamports(svm: &LiteSVM, address: &Pubkey) -> u64 {
    svm.get_balance(address).unwrap_or(0)
}

pub fn is_rent_exempt(svm: &LiteSVM, address: &Pubkey) -> bool {
    match svm.get_account(address) {
        None => false,
        Some(account) => {
            account.lamports >= svm.minimum_balance_for_rent_exemption(account.data.len())
        }
    }
}

/// `emit_cpi!` payloads, flattened out of the inner instructions.
pub fn inner_instruction_data(meta: &TransactionMetadata) -> Vec<Vec<u8>> {
    meta.inner_instructions
        .iter()
        .flatten()
        .map(|inner| inner.instruction.data.clone())
        .collect()
}
