//! `withdraw`: anyone sends a receiver's entry and its proof against the latest
//! root, and the Vault pays to the receiver's associated token account in the
//! entry's mint `released − paid` under a live root (ADR-0005), or
//! `(released + balance) − paid` under a stale one (ADR-0006; issue #6).
//! SECURITY.md properties 1–3 and 5.

use anchor_lang::error::ErrorCode as AnchorErrorCode;
use anchor_lang::Discriminator;
use anchor_spl::token::spl_token::error::TokenError;
use litesvm::types::TransactionMetadata;
use r8_stochastic::constants::WEEK_SECONDS;
use solana_instruction::Instruction;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::perturb::*;
use tests_svm::tree::{Entry, Hash, Tree};
use tests_svm::world::{Depositor, World};

const DECIMALS: u8 = 6;
/// What each case deposits into a Vault before it withdraws.
const FUNDS: u64 = 1_000_000_000;
const BALANCE: u64 = 5_000;
const RELEASED: u64 = 1_000_000;
const RELEASED_LATER: u64 = 1_500_000;
/// Other receivers' entries in every published tree, so that a proof has more
/// than one sibling; the cases that need depth assert it.
const FILLERS: usize = 5;

/// An initialised world, one listed and funded mint, and a funded sender who
/// is never the receiver.
struct Rig {
    world: World,
    mint: Key,
    sender: Keypair,
}

impl Rig {
    fn new(mut world: World, mint: Key) -> Self {
        fund(&mut world, &mint, FUNDS);
        let sender = funded_keypair(&mut world.svm);
        Self {
            world,
            mint,
            sender,
        }
    }

    fn classic() -> Self {
        let mut world = World::initialized();
        let mint = world.listed_classic_mint(DECIMALS);
        Self::new(world, mint)
    }

    fn entry(&self, receiver: Key, balance: u64, released: u64) -> Entry {
        Entry {
            receiver,
            mint: self.mint,
            balance,
            released,
        }
    }

    /// Publishes, through the real `publish_root`, a tree of `entries` and
    /// `FILLERS` other receivers' entries in this mint.
    fn publish(&mut self, entries: &[Entry]) -> Tree {
        let mut all = entries.to_vec();
        // The amounts are arbitrary: only distinct leaves matter.
        all.extend((0..FILLERS).map(|i| self.entry(Key::new_unique(), 7, 11 + i as u64)));
        let tree = Tree::build(&all);
        succeeded(self.world.publish(tree.root()));
        tree
    }

    fn token_program(&self, mint: &Key) -> Key {
        account_owner(&self.world.svm, mint).expect("the mint exists")
    }

    fn ata(&self, entry: &Entry) -> Key {
        associated_token_address(
            &entry.receiver,
            &entry.mint,
            &self.token_program(&entry.mint),
        )
    }

    /// `entry` sent as given, with `proof` and `expected_root`.
    fn withdraw_ix(&self, entry: &Entry, proof: Vec<Hash>, expected_root: Hash) -> Instruction {
        withdraw_ix(&WithdrawParams {
            receiver: entry.receiver,
            mint: entry.mint,
            sender: self.sender.pubkey(),
            token_program: self.token_program(&entry.mint),
            balance: entry.balance,
            released: entry.released,
            proof,
            expected_root,
        })
    }

    /// `entry` with its proof in `tree` and that tree's root.
    fn valid_ix(&self, tree: &Tree, entry: &Entry) -> Instruction {
        self.withdraw_ix(entry, tree.proof(entry), tree.root())
    }

    /// Sent by the sender, and it succeeds. The world's payer pays the fee,
    /// so the sender's lamports move by rent alone.
    fn paid_out(&mut self, instruction: Instruction) -> TransactionMetadata {
        succeeded(send_signed(
            &mut self.world.svm,
            &[instruction],
            &self.world.payer,
            &[&self.sender],
        ))
    }

    /// Every account a withdrawal of `entry` could move.
    fn watched(&self, entry: &Entry) -> Vec<Key> {
        vec![
            config_address(),
            listing_address(&entry.mint),
            entry.mint,
            vault_address(&entry.mint),
            entry.receiver,
            self.ata(entry),
            paid_record_address(&entry.receiver, &entry.mint),
            self.sender.pubkey(),
        ]
    }

    /// Refused with `code`; nothing in `watched` moved.
    fn rejected(&mut self, instruction: Instruction, code: u32, watched: &[Key]) {
        expect_rejected(
            &mut self.world.svm,
            &self.world.payer,
            &[&self.sender],
            instruction,
            code,
            watched,
        );
    }

    fn vault_balance(&self) -> u64 {
        token_balance(&self.world.svm, &vault_address(&self.mint))
    }

    fn paid(&self, entry: &Entry) -> u64 {
        decode_paid_record(
            &account_data(
                &self.world.svm,
                &paid_record_address(&entry.receiver, &entry.mint),
            )
            .expect("the paid record exists"),
        )
        .paid
    }

    fn set_paused(&mut self, paused: bool) {
        let protocol_authority = self.world.protocol_authority.pubkey();
        succeeded(
            self.world
                .send_as_protocol_authority(set_paused_ix(&protocol_authority, paused)),
        );
    }
}

/// `amount` of `mint` deposited into its Vault through the real `deposit`.
fn fund(world: &mut World, mint: &Key, amount: u64) {
    let depositor = Depositor::new(world, mint, amount);
    let instruction = depositor.deposit_ix(world, &Key::new_unique(), amount);
    succeeded(depositor.send(world, instruction));
}

fn withdrawn(meta: &TransactionMetadata) -> Withdrawn {
    find_event::<Withdrawn>(&inner_instruction_data(meta)).expect("Withdrawn was emitted")
}

fn assert_event(event: &Withdrawn, entry: &Entry, amount: u64, total_paid: u64) {
    assert_eq!(event.receiver, entry.receiver);
    assert_eq!(event.mint, entry.mint);
    assert_eq!(event.amount, amount);
    assert_eq!(event.total_paid, total_paid);
}

/// Case 1, and case 2: the second send of the same entry pays nothing
/// (SECURITY.md property 1).
#[test]
fn a_first_withdrawal_pays_released_and_creates_the_account_and_the_record() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    assert!(tree.proof(&entry).len() >= 2);
    let ata = rig.ata(&entry);
    let record = paid_record_address(&entry.receiver, &entry.mint);
    assert!(!account_exists(&rig.world.svm, &ata));
    assert!(!account_exists(&rig.world.svm, &record));
    let vault_before = rig.vault_balance();
    let sender_before = account_lamports(&rig.world.svm, &rig.sender.pubkey());
    let receiver_before = account_lamports(&rig.world.svm, &entry.receiver);

    let meta = rig.paid_out(rig.valid_ix(&tree, &entry));

    assert_eq!(rig.vault_balance(), vault_before - RELEASED);
    assert_eq!(account_owner(&rig.world.svm, &ata), Some(TOKEN_PROGRAM_ID));
    let account = decode_token_account(&account_data(&rig.world.svm, &ata).expect("created"));
    assert_eq!(account.owner, entry.receiver);
    assert_eq!(account.mint, entry.mint);
    assert_eq!(account.amount, RELEASED);

    assert_eq!(account_owner(&rig.world.svm, &record), Some(PROGRAM_ID));
    let data = account_data(&rig.world.svm, &record).expect("created");
    let mut expected = PaidRecord::DISCRIMINATOR.to_vec();
    expected.extend_from_slice(&RELEASED.to_le_bytes());
    assert_eq!(data, expected);
    assert!(is_rent_exempt(&rig.world.svm, &record));
    assert!(is_rent_exempt(&rig.world.svm, &ata));

    let ata_rent = account_lamports(&rig.world.svm, &ata);
    let record_rent = account_lamports(&rig.world.svm, &record);
    assert_eq!(
        record_rent,
        rig.world
            .svm
            .minimum_balance_for_rent_exemption(PaidRecord::LEN)
    );
    let sender_after = account_lamports(&rig.world.svm, &rig.sender.pubkey());
    println!(
        "case 1: sender lamports {sender_before} -> {sender_after} (delta {}), \
         ATA rent {ata_rent}, paid record rent {record_rent}",
        sender_before - sender_after
    );
    assert_eq!(sender_before - sender_after, ata_rent + record_rent);
    assert_eq!(
        account_lamports(&rig.world.svm, &entry.receiver),
        receiver_before
    );

    assert_event(&withdrawn(&meta), &entry, RELEASED, RELEASED);

    let instruction = rig.valid_ix(&tree, &entry);
    let watched = rig.watched(&entry);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::NothingToWithdraw),
        &watched,
    );
}

/// Case 3. A later root with a larger `released` pays only the difference.
#[test]
fn a_later_root_pays_the_difference() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    rig.paid_out(rig.valid_ix(&tree, &entry));

    let later = rig.entry(entry.receiver, BALANCE, RELEASED_LATER);
    let tree = rig.publish(&[later]);
    let vault_before = rig.vault_balance();

    let meta = rig.paid_out(rig.valid_ix(&tree, &later));

    assert_eq!(
        rig.vault_balance(),
        vault_before - (RELEASED_LATER - RELEASED)
    );
    assert_eq!(
        token_balance(&rig.world.svm, &rig.ata(&later)),
        RELEASED_LATER
    );
    assert_eq!(rig.paid(&later), RELEASED_LATER);
    assert_event(
        &withdrawn(&meta),
        &later,
        RELEASED_LATER - RELEASED,
        RELEASED_LATER,
    );
}

/// Case 4.
#[test]
fn an_existing_associated_token_account_is_paid_into() {
    const HELD: u64 = 4_321;
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let ata = rig.ata(&entry);
    put_account_at(
        &mut rig.world.svm,
        ata,
        token_account_data(&entry.mint, &entry.receiver, HELD),
        TOKEN_PROGRAM_ID,
    );
    let tree = rig.publish(&[entry]);

    let meta = rig.paid_out(rig.valid_ix(&tree, &entry));

    assert_eq!(token_balance(&rig.world.svm, &ata), HELD + RELEASED);
    assert_eq!(rig.paid(&entry), RELEASED);
    assert_event(&withdrawn(&meta), &entry, RELEASED, RELEASED);
}

/// Case 5 (SECURITY.md property 3): each substitute exists, so the
/// `init_if_needed` path checks it rather than creating it.
#[test]
fn no_other_destination_is_accepted() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    let ata = rig.ata(&entry);

    // (a) The receiver's own token account in the mint, not the associated one.
    let own = put_token_account(
        &mut rig.world.svm,
        &rig.world.payer,
        &entry.mint,
        &entry.receiver,
        0,
    );
    // (b) Another wallet's associated token account in the mint.
    let stranger = Key::new_unique();
    let strangers = associated_token_address(&stranger, &entry.mint, &TOKEN_PROGRAM_ID);
    put_account_at(
        &mut rig.world.svm,
        strangers,
        token_account_data(&entry.mint, &stranger, 0),
        TOKEN_PROGRAM_ID,
    );
    // (c) The receiver's associated token account in another listed mint.
    let other_mint = rig.world.listed_classic_mint(DECIMALS);
    let other = associated_token_address(&entry.receiver, &other_mint, &TOKEN_PROGRAM_ID);
    put_account_at(
        &mut rig.world.svm,
        other,
        token_account_data(&other_mint, &entry.receiver, 0),
        TOKEN_PROGRAM_ID,
    );

    for (destination, code) in [
        (own, AnchorErrorCode::AccountNotAssociatedTokenAccount),
        (strangers, AnchorErrorCode::ConstraintTokenOwner),
        (other, AnchorErrorCode::ConstraintTokenMint),
    ] {
        let instruction = substitute(rig.valid_ix(&tree, &entry), ata, destination);
        let mut watched = rig.watched(&entry);
        watched.push(destination);
        println!("case 5: {code:?} = {}", anchor_code(code));
        rig.rejected(instruction, anchor_code(code), &watched);
    }
}

/// Case 6 (SECURITY.md property 2): one receiver's entry for another, one
/// mint's for another, a tampered amount, a shortened proof.
#[test]
fn an_entry_proves_only_as_itself() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    let proof = tree.proof(&entry);
    let root = tree.root();
    let other_mint = rig.world.listed_classic_mint(DECIMALS);
    fund(&mut rig.world, &other_mint, FUNDS);

    let as_other_receiver = Entry {
        receiver: Key::new_unique(),
        ..entry
    };
    let in_other_mint = Entry {
        mint: other_mint,
        ..entry
    };
    let balance_up = Entry {
        balance: BALANCE + 1,
        ..entry
    };
    let released_up = Entry {
        released: RELEASED + 1,
        ..entry
    };
    assert!(proof.len() >= 2);
    let cases = vec![
        (as_other_receiver, proof.clone()),
        (in_other_mint, proof.clone()),
        (balance_up, proof.clone()),
        (released_up, proof.clone()),
        // The leaf's parent is what the remaining siblings fold from; the
        // entry's fields cannot hash to it.
        (entry, proof[1..].to_vec()),
    ];
    for (sent, proof) in cases {
        let instruction = rig.withdraw_ix(&sent, proof, root);
        let mut watched = rig.watched(&sent);
        watched.extend(rig.watched(&entry));
        rig.rejected(
            instruction,
            program_code(R8StochasticError::InvalidProof),
            &watched,
        );
    }
}

/// Case 7, and its order: `RootReplaced` before the proof, after the
/// remaining accounts.
#[test]
fn a_replaced_root_is_refused_by_its_own_code() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let first = rig.publish(&[entry]);
    let second = rig.publish(&[entry]);
    assert_ne!(first.root(), second.root());
    let watched = rig.watched(&entry);

    let instruction = rig.withdraw_ix(&entry, second.proof(&entry), first.root());
    rig.rejected(
        instruction,
        program_code(R8StochasticError::RootReplaced),
        &watched,
    );

    let tampered = Entry {
        released: RELEASED + 1,
        ..entry
    };
    let instruction = rig.withdraw_ix(&tampered, second.proof(&entry), first.root());
    rig.rejected(
        instruction,
        program_code(R8StochasticError::RootReplaced),
        &watched,
    );

    let instruction =
        with_remaining_account(rig.withdraw_ix(&entry, second.proof(&entry), first.root()));
    rig.rejected(
        instruction,
        program_code(R8StochasticError::RemainingAccountsNotEmpty),
        &watched,
    );
}

/// Case 8. Under a live root — up to exactly one week after publication —
/// the pause refuses, after the proof and before `ReleasedBelowPaid` and
/// `NothingToWithdraw`.
#[test]
fn the_pause_refuses_under_a_live_root() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let other = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry, other]);
    rig.paid_out(rig.valid_ix(&tree, &entry));
    rig.paid_out(rig.valid_ix(&tree, &other));

    let lower = rig.entry(entry.receiver, BALANCE, RELEASED - 1);
    let same = rig.entry(other.receiver, BALANCE, RELEASED);
    let fresh = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[lower, same, fresh]);
    rig.set_paused(true);
    let mut watched = rig.watched(&fresh);
    watched.extend(rig.watched(&lower));
    watched.extend(rig.watched(&same));

    let instruction = rig.valid_ix(&tree, &fresh);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::Paused),
        &watched,
    );

    let tampered = Entry {
        released: RELEASED + 1,
        ..fresh
    };
    let instruction = rig.withdraw_ix(&tampered, tree.proof(&fresh), tree.root());
    rig.rejected(
        instruction,
        program_code(R8StochasticError::InvalidProof),
        &watched,
    );

    let instruction = rig.valid_ix(&tree, &lower);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::Paused),
        &watched,
    );

    let instruction = rig.valid_ix(&tree, &same);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::Paused),
        &watched,
    );

    let published_at = rig.world.config().root_published_at;
    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS);
    let instruction = rig.valid_ix(&tree, &fresh);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::Paused),
        &watched,
    );
}

/// Case 9. One second past the week the root is stale and the pause does not
/// refuse; the payout is `(released + balance) − paid` (ADR-0006 §1).
#[test]
fn the_pause_does_not_refuse_under_a_stale_root() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    rig.paid_out(rig.valid_ix(&tree, &entry));

    let last = rig.entry(entry.receiver, BALANCE, RELEASED_LATER);
    let tree = rig.publish(&[last]);
    rig.set_paused(true);
    let published_at = rig.world.config().root_published_at;
    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS + 1);
    let vault_before = rig.vault_balance();

    let meta = rig.paid_out(rig.valid_ix(&tree, &last));

    let total = RELEASED_LATER + BALANCE;
    assert_eq!(rig.vault_balance(), vault_before - (total - RELEASED));
    assert_eq!(token_balance(&rig.world.svm, &rig.ata(&last)), total);
    assert_eq!(rig.paid(&last), total);
    assert_event(&withdrawn(&meta), &last, total - RELEASED, total);
}

/// Issue #6. Exactly one week after publication the root is live: the pause
/// refuses and the payout is `released − paid`. One second later it is
/// stale: the pause does not refuse and the balance is paid as well.
#[test]
fn the_week_decides_the_payout_and_the_pause() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    let published_at = rig.world.config().root_published_at;
    let watched = rig.watched(&entry);

    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS);
    rig.set_paused(true);
    let instruction = rig.valid_ix(&tree, &entry);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::Paused),
        &watched,
    );
    rig.set_paused(false);
    let vault_before = rig.vault_balance();

    let meta = rig.paid_out(rig.valid_ix(&tree, &entry));

    assert_eq!(rig.vault_balance(), vault_before - RELEASED);
    assert_eq!(rig.paid(&entry), RELEASED);
    assert_event(&withdrawn(&meta), &entry, RELEASED, RELEASED);

    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS + 1);
    rig.set_paused(true);
    let vault_before = rig.vault_balance();

    let meta = rig.paid_out(rig.valid_ix(&tree, &entry));

    assert_eq!(rig.vault_balance(), vault_before - BALANCE);
    assert_eq!(rig.paid(&entry), RELEASED + BALANCE);
    assert_event(&withdrawn(&meta), &entry, BALANCE, RELEASED + BALANCE);
}

/// Issue #6. Under a stale root `released + balance` takes `released`'s
/// place: a first withdrawal pays it whole, a total below `paid` is
/// `ReleasedBelowPaid`, a total equal to it `NothingToWithdraw`, and a total
/// above it pays the difference even with `released` below `paid`
/// (ADR-0006 §3).
#[test]
fn a_stale_root_measures_the_total_against_paid() {
    let mut rig = Rig::classic();
    let receivers: Vec<Key> = (0..3).map(|_| Key::new_unique()).collect();
    let first: Vec<Entry> = receivers
        .iter()
        .map(|receiver| rig.entry(*receiver, BALANCE, RELEASED))
        .collect();
    let tree = rig.publish(&first);
    for entry in &first {
        rig.paid_out(rig.valid_ix(&tree, entry));
    }

    let below = rig.entry(receivers[0], 1, RELEASED - 2);
    let equal = rig.entry(receivers[1], 1, RELEASED - 1);
    let above = rig.entry(receivers[2], 2, RELEASED - 1);
    let fresh = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[below, equal, above, fresh]);
    let published_at = rig.world.config().root_published_at;
    let mut watched = Vec::new();
    for entry in [below, equal, above, fresh] {
        watched.extend(rig.watched(&entry));
    }

    // Live, every one of the three is below `paid`.
    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS);
    for entry in [below, equal, above] {
        let instruction = rig.valid_ix(&tree, &entry);
        rig.rejected(
            instruction,
            program_code(R8StochasticError::ReleasedBelowPaid),
            &watched,
        );
    }

    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS + 1);
    let instruction = rig.valid_ix(&tree, &below);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::ReleasedBelowPaid),
        &watched,
    );
    let instruction = rig.valid_ix(&tree, &equal);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::NothingToWithdraw),
        &watched,
    );

    let vault_before = rig.vault_balance();
    let meta = rig.paid_out(rig.valid_ix(&tree, &above));
    assert_eq!(rig.vault_balance(), vault_before - 1);
    assert_eq!(rig.paid(&above), RELEASED + 1);
    assert_event(&withdrawn(&meta), &above, 1, RELEASED + 1);

    let vault_before = rig.vault_balance();
    let meta = rig.paid_out(rig.valid_ix(&tree, &fresh));
    assert_eq!(rig.vault_balance(), vault_before - (RELEASED + BALANCE));
    assert_eq!(
        token_balance(&rig.world.svm, &rig.ata(&fresh)),
        RELEASED + BALANCE
    );
    assert_eq!(rig.paid(&fresh), RELEASED + BALANCE);
    assert_event(
        &withdrawn(&meta),
        &fresh,
        RELEASED + BALANCE,
        RELEASED + BALANCE,
    );
}

/// Issue #6. Under a stale root a `released + balance` past `u64::MAX` is
/// `PayoutOverflow`, after the proof and regardless of the pause; one less
/// gets past it to the transfer. Under a live root the balance is not added.
#[test]
fn a_stale_total_that_overflows_is_refused() {
    let mut rig = Rig::classic();
    let overflowing = rig.entry(Key::new_unique(), BALANCE, u64::MAX - BALANCE + 1);
    let largest = rig.entry(Key::new_unique(), BALANCE, u64::MAX - BALANCE);
    assert!(overflowing
        .released
        .checked_add(overflowing.balance)
        .is_none());
    assert_eq!(
        largest.released.checked_add(largest.balance),
        Some(u64::MAX)
    );
    let tree = rig.publish(&[overflowing, largest]);
    let published_at = rig.world.config().root_published_at;
    let mut watched = rig.watched(&overflowing);
    watched.extend(rig.watched(&largest));
    let insufficient_funds = TokenError::InsufficientFunds as u32;

    // Live: no balance is added, and `released` alone exceeds the Vault.
    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS);
    let instruction = rig.valid_ix(&tree, &overflowing);
    rig.rejected(instruction, insufficient_funds, &watched);

    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS + 1);
    let instruction = rig.valid_ix(&tree, &overflowing);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::PayoutOverflow),
        &watched,
    );
    rig.set_paused(true);
    let instruction = rig.valid_ix(&tree, &overflowing);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::PayoutOverflow),
        &watched,
    );
    let tampered = Entry {
        balance: BALANCE + 1,
        ..overflowing
    };
    let instruction = rig.withdraw_ix(&tampered, tree.proof(&overflowing), tree.root());
    rig.rejected(
        instruction,
        program_code(R8StochasticError::InvalidProof),
        &watched,
    );

    let instruction = rig.valid_ix(&tree, &largest);
    rig.rejected(instruction, insufficient_funds, &watched);
}

/// Issue #6 (SECURITY.md property 5). After a stale withdrawal no root is
/// accepted, no deposit is taken, and no instruction moves the root or the
/// time the week runs from: the root stays stale.
#[test]
fn a_stale_root_stays_final() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    let depositor = Depositor::new(&mut rig.world, &rig.mint, FUNDS);
    let config = rig.world.config();
    let (root, published_at) = (config.root, config.root_published_at);
    let stale_at = published_at + WEEK_SECONDS + 1;
    set_unix_timestamp(&mut rig.world.svm, stale_at);
    let config_before = account_data(&rig.world.svm, &config_address());
    rig.paid_out(rig.valid_ix(&tree, &entry));
    assert_eq!(
        account_data(&rig.world.svm, &config_address()),
        config_before
    );

    let unchanged = |rig: &Rig| {
        let config = rig.world.config();
        assert_eq!(config.root, root);
        assert_eq!(config.root_published_at, published_at);
        assert!(config.root_is_stale(unix_timestamp(&rig.world.svm)));
    };
    let publish_refused = |rig: &mut Rig| {
        let operator = rig.world.operator.insecure_clone();
        expect_rejected(
            &mut rig.world.svm,
            &rig.world.payer,
            &[&operator],
            publish_root_ix(&operator.pubkey(), [7u8; 32]),
            program_code(R8StochasticError::RootStale),
            &[config_address()],
        );
    };

    publish_refused(&mut rig);
    let instruction = depositor.deposit_ix(&rig.world, &Key::new_unique(), FUNDS);
    expect_rejected(
        &mut rig.world.svm,
        &rig.world.payer,
        &[&depositor.keypair],
        instruction,
        program_code(R8StochasticError::RootStale),
        &[config_address(), vault_address(&rig.mint), depositor.source],
    );
    let upgrade_authority = rig.world.upgrade_authority.insecure_clone();
    let instruction = rig.world.initialize_ix();
    expect_rejected(
        &mut rig.world.svm,
        &rig.world.payer,
        &[&upgrade_authority],
        instruction,
        ACCOUNT_ALREADY_IN_USE,
        &[config_address()],
    );
    unchanged(&rig);

    // Every protocol-authority instruction, each of which writes the `Config` or a
    // listing, leaves the root and the week alone.
    let protocol_authority = rig.world.protocol_authority.pubkey();
    rig.set_paused(true);
    unchanged(&rig);
    rig.set_paused(false);
    unchanged(&rig);
    succeeded(rig.world.send_as_protocol_authority(set_listing_ix(
        &protocol_authority,
        &rig.mint,
        false,
    )));
    unchanged(&rig);
    rig.world.listed_classic_mint(DECIMALS);
    unchanged(&rig);
    let operator = Keypair::new();
    succeeded(
        rig.world
            .send_as_protocol_authority(set_operator_ix(&protocol_authority, &operator.pubkey())),
    );
    rig.world.operator = operator;
    unchanged(&rig);
    publish_refused(&mut rig);
    let successor = Keypair::new();
    succeeded(
        rig.world
            .send_as_protocol_authority(set_protocol_authority_ix(
                &protocol_authority,
                &successor.pubkey(),
            )),
    );
    rig.world.protocol_authority = successor;
    unchanged(&rig);
    publish_refused(&mut rig);
    unchanged(&rig);
}

/// Issue #6. Withdrawn under the live root, then again under the same root
/// once stale: the second send pays exactly the balance, the third nothing.
#[test]
fn a_stale_root_pays_the_balance_left_after_a_live_withdrawal() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    rig.paid_out(rig.valid_ix(&tree, &entry));
    assert_eq!(rig.paid(&entry), RELEASED);

    let published_at = rig.world.config().root_published_at;
    set_unix_timestamp(&mut rig.world.svm, published_at + WEEK_SECONDS + 1);
    let vault_before = rig.vault_balance();

    let meta = rig.paid_out(rig.valid_ix(&tree, &entry));

    assert_eq!(rig.vault_balance(), vault_before - BALANCE);
    assert_eq!(
        token_balance(&rig.world.svm, &rig.ata(&entry)),
        RELEASED + BALANCE
    );
    assert_eq!(rig.paid(&entry), RELEASED + BALANCE);
    assert_event(&withdrawn(&meta), &entry, BALANCE, RELEASED + BALANCE);

    let instruction = rig.valid_ix(&tree, &entry);
    let watched = rig.watched(&entry);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::NothingToWithdraw),
        &watched,
    );
}

/// Case 10.
#[test]
fn released_below_paid_is_refused() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    rig.paid_out(rig.valid_ix(&tree, &entry));

    let lower = rig.entry(entry.receiver, BALANCE, RELEASED - 1);
    let tree = rig.publish(&[lower]);
    let instruction = rig.valid_ix(&tree, &lower);
    let watched = rig.watched(&lower);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::ReleasedBelowPaid),
        &watched,
    );
    assert_eq!(rig.paid(&lower), RELEASED);
}

/// Case 11. Neither the token account nor the record survives the refusal.
#[test]
fn a_first_withdrawal_of_zero_is_refused_and_creates_nothing() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, 0);
    let tree = rig.publish(&[entry]);
    let instruction = rig.valid_ix(&tree, &entry);
    let watched = rig.watched(&entry);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::NothingToWithdraw),
        &watched,
    );
    assert!(!account_exists(&rig.world.svm, &rig.ata(&entry)));
    assert!(!account_exists(
        &rig.world.svm,
        &paid_record_address(&entry.receiver, &entry.mint)
    ));
}

/// Case 12.
#[test]
fn withdraw_refuses_a_remaining_account() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    let instruction = with_remaining_account(rig.valid_ix(&tree, &entry));
    let watched = rig.watched(&entry);
    rig.rejected(
        instruction,
        program_code(R8StochasticError::RemainingAccountsNotEmpty),
        &watched,
    );
}

/// Case 13 (ADR-0005 §5).
#[test]
fn a_listing_closed_to_deposits_still_pays() {
    let mut rig = Rig::classic();
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    let protocol_authority = rig.world.protocol_authority.pubkey();
    succeeded(rig.world.send_as_protocol_authority(set_listing_ix(
        &protocol_authority,
        &rig.mint,
        false,
    )));
    assert!(!rig.world.listing(&rig.mint).deposits_open);

    let meta = rig.paid_out(rig.valid_ix(&tree, &entry));

    assert_eq!(token_balance(&rig.world.svm, &rig.ata(&entry)), RELEASED);
    assert_event(&withdrawn(&meta), &entry, RELEASED, RELEASED);
}

/// Case 14 (ADR-0005 §5).
#[test]
fn a_mint_never_listed_fails_on_its_listing() {
    let mut rig = Rig::classic();
    let unlisted = put_classic_mint(&mut rig.world.svm, DECIMALS);
    let entry = Entry {
        receiver: Key::new_unique(),
        mint: unlisted,
        balance: BALANCE,
        released: RELEASED,
    };
    let tree = rig.publish(&[entry]);
    let instruction = rig.valid_ix(&tree, &entry);
    let watched = rig.watched(&entry);
    println!(
        "case 14: AccountNotInitialized = {}",
        anchor_code(AnchorErrorCode::AccountNotInitialized)
    );
    rig.rejected(
        instruction,
        anchor_code(AnchorErrorCode::AccountNotInitialized),
        &watched,
    );
}

/// Case 15. Before the first root, `config.root` is zero and no proof folds
/// to it.
#[test]
fn nothing_proves_before_the_first_root() {
    let mut rig = Rig::classic();
    assert_eq!(rig.world.config().root, [0u8; 32]);
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let unpublished = Tree::build(&[entry, rig.entry(Key::new_unique(), 1, 2)]);
    let watched = rig.watched(&entry);
    for proof in [vec![], unpublished.proof(&entry)] {
        let instruction = rig.withdraw_ix(&entry, proof, [0u8; 32]);
        rig.rejected(
            instruction,
            program_code(R8StochasticError::InvalidProof),
            &watched,
        );
    }
}

/// Case 16. A transfer fee falls on the receiver: the Vault pays `released`,
/// the receiver receives it less Token-2022's own fee, and `paid` counts what
/// left the Vault (ADR-0005 §4).
#[test]
fn a_transfer_fee_falls_on_the_receiver() {
    const BASIS_POINTS: u16 = 250;
    let mut world = World::initialized();
    // Uncapped: the maximum fee is `u64::MAX` (`transfer_fee_config`).
    let data = token_2022_mint_data(DECIMALS, &[transfer_fee_config(BASIS_POINTS)]);
    let mint = world.listed_token_2022_mint(data.clone());
    let mut rig = Rig::new(world, mint);
    let entry = rig.entry(Key::new_unique(), BALANCE, RELEASED);
    let tree = rig.publish(&[entry]);
    let fee = transfer_fee(&data, epoch(&rig.world.svm), RELEASED);
    println!(
        "case 16: R {RELEASED}, bps {BASIS_POINTS}, max u64::MAX, fee {fee}, received {}",
        RELEASED - fee
    );
    assert!(fee > 0, "the case needs a fee");
    let vault_before = rig.vault_balance();

    let meta = rig.paid_out(rig.valid_ix(&tree, &entry));

    let ata = rig.ata(&entry);
    assert_eq!(
        ata,
        associated_token_address(&entry.receiver, &mint, &TOKEN_2022_PROGRAM_ID)
    );
    assert_eq!(
        account_owner(&rig.world.svm, &ata),
        Some(TOKEN_2022_PROGRAM_ID)
    );
    assert_eq!(rig.vault_balance(), vault_before - RELEASED);
    assert_eq!(token_balance(&rig.world.svm, &ata), RELEASED - fee);
    assert_eq!(rig.paid(&entry), RELEASED);
    assert_event(&withdrawn(&meta), &entry, RELEASED, RELEASED);
}
