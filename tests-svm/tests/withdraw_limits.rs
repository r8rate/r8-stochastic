//! `withdraw`'s proof-length limit and compute units (issue #7).
//!
//! The smart contract sets no limit on a proof's length; the size of a
//! transaction bounds it (ADR-0003 §5). This file measures that bound and
//! gates it, and prints the compute units `docs/agents/cu-rules.md` §Recorded
//! figures records.
//!
//! **A proof here is synthetic.** The check folds the leaf with each sibling
//! and compares the result with the root (ADR-0003 §3), so any siblings and
//! the root they fold to are a valid proof of depth `d` — the path of a leaf
//! in a tree of up to `2^d` entries. Building such a tree at the depths
//! measured here would take billions of leaves.
//!
//! **The transaction measured is the one a sender sends alone**: the sender
//! is the fee payer and the only signer, and the message carries
//! `set_compute_unit_limit` and `set_compute_unit_price` before `withdraw`.

use litesvm::types::TransactionMetadata;
use r8_stochastic::balance_root::inner_node;
use r8_stochastic::constants::{PAID_SEED, WEEK_SECONDS};
use solana_address_lookup_table_interface::state::{AddressLookupTable, LookupTableMeta};
use solana_compute_budget_interface::ComputeBudgetInstruction;
use solana_instruction::Instruction;
use solana_message::{v0, AddressLookupTableAccount, Message, VersionedMessage};
use solana_packet::PACKET_DATA_SIZE;
use solana_transaction::versioned::VersionedTransaction;
use tests_svm::client::*;
use tests_svm::harness::*;
use tests_svm::tree::{Entry, Hash};
use tests_svm::world::{Depositor, World};

/// The largest proof depth whose `withdraw` transaction, as a legacy message,
/// serialises within `PACKET_DATA_SIZE`. Measured by
/// `the_maximum_depth_fits_and_one_more_does_not`, which asserts this depth
/// fits and the next does not, and prints both sizes.
const MAX_DEPTH_LEGACY: usize = 18;

/// The same, as a v0 message whose lookup table holds every account a lookup
/// can carry: all but the signer and the two invoked programs. Measured the
/// same way, by the same test.
const MAX_DEPTH_LOOKUP_TABLE: usize = 27;

/// The same, as a v0 message whose lookup table is the one a mint shares:
/// every account the per-receiver table holds but the receiver, the receiver's
/// associated token account and the paid record. Measured the same way, by
/// the same test.
const MAX_DEPTH_SHARED_TABLE: usize = 24;

/// A typical tree: the order of magnitude of entries the depth is reported
/// for. Its depth is the smallest `d` with `2^d ≥` this.
const TYPICAL_ENTRIES: u64 = 100_000;

/// Receivers sampled per CU row, and per mint in the bump-search test.
const BUMP_SAMPLES: usize = 64;

const DECIMALS: u8 = 6;
const FUNDS: u64 = 1_000_000_000;
const BALANCE: u64 = 5_000;
const RELEASED: u64 = 1_000_000;
const RELEASED_LATER: u64 = 1_500_000;
/// Token-2022's fee on a withdrawal from the fee mint.
const BASIS_POINTS: u16 = 250;

fn typical_depth() -> usize {
    TYPICAL_ENTRIES.next_power_of_two().trailing_zeros() as usize
}

#[derive(Clone, Copy, Debug)]
enum MintKind {
    Classic,
    TransferFee,
}

/// Whether the root a withdrawal proves against is still live, or is sent
/// one second past its week (ADR-0006).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Root {
    Live,
    Stale,
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    Legacy,
    LookupTable,
    SharedTable,
}

/// An initialised world with one listed and funded mint.
struct Bench {
    world: World,
    mint: Key,
    token_program: Key,
}

impl Bench {
    fn new(kind: MintKind) -> Self {
        let mut world = World::initialized();
        let mint = match kind {
            MintKind::Classic => world.listed_classic_mint(DECIMALS),
            MintKind::TransferFee => world.listed_token_2022_mint(token_2022_mint_data(
                DECIMALS,
                &[transfer_fee_config(BASIS_POINTS)],
            )),
        };
        let depositor = Depositor::new(&mut world, &mint, FUNDS);
        let instruction = depositor.deposit_ix(&world, &Key::new_unique(), FUNDS);
        succeeded(depositor.send(&mut world, instruction));
        let token_program = account_owner(&world.svm, &mint).expect("the mint exists");
        Self {
            world,
            mint,
            token_program,
        }
    }

    fn entry(&self, receiver: Key, released: u64) -> Entry {
        Entry {
            receiver,
            mint: self.mint,
            balance: BALANCE,
            released,
        }
    }

    /// Publishes a root under which `entry` proves at `depth`, and returns the
    /// proof and the root.
    fn publish(&mut self, entry: &Entry, depth: usize) -> (Vec<Hash>, Hash) {
        let proof: Vec<Hash> = (0..depth).map(|_| Key::new_unique().to_bytes()).collect();
        let root = proof
            .iter()
            .fold(entry.leaf(), |node, sibling| inner_node(&node, sibling));
        succeeded(self.world.publish(root));
        (proof, root)
    }

    fn withdraw_ix(
        &self,
        entry: &Entry,
        sender: &Key,
        proof: Vec<Hash>,
        root: Hash,
    ) -> Instruction {
        withdraw_ix(&WithdrawParams {
            receiver: entry.receiver,
            mint: entry.mint,
            sender: *sender,
            token_program: self.token_program,
            balance: entry.balance,
            released: entry.released,
            proof,
            expected_root: root,
        })
    }

    /// The failed bump candidates the two receiver-dependent derivations cost:
    /// the receiver's associated token account, and the paid record.
    fn bump_misses(&self, receiver: &Key) -> (u32, u32) {
        let (_, ata_bump) = Key::find_program_address(
            &[
                receiver.as_ref(),
                self.token_program.as_ref(),
                self.mint.as_ref(),
            ],
            &ASSOCIATED_TOKEN_PROGRAM_ID,
        );
        let (_, paid_bump) = Key::find_program_address(
            &[PAID_SEED, receiver.as_ref(), self.mint.as_ref()],
            &PROGRAM_ID,
        );
        (
            u32::from(u8::MAX - ata_bump),
            u32::from(u8::MAX - paid_bump),
        )
    }

    /// A withdrawal of `entry` at `depth` against a `root` live or stale,
    /// sent through the harness with the world's payer as fee payer; its
    /// compute units. A stale one moves the clock past the week for the send
    /// and back after it, so the next root can still be published.
    fn withdraw_cu(&mut self, entry: &Entry, depth: usize, root_state: Root) -> u64 {
        let (proof, root) = self.publish(entry, depth);
        let sender = funded_keypair(&mut self.world.svm);
        let instruction = self.withdraw_ix(entry, &sender.pubkey(), proof, root);
        let now = unix_timestamp(&self.world.svm);
        if root_state == Root::Stale {
            let published_at = self.world.config().root_published_at;
            set_unix_timestamp(&mut self.world.svm, published_at + WEEK_SECONDS + 1);
        }
        let meta = succeeded(send_signed(
            &mut self.world.svm,
            &[instruction],
            &self.world.payer,
            &[&sender],
        ));
        set_unix_timestamp(&mut self.world.svm, now);
        program_cu(&meta)
    }

    /// The first withdrawal of a fresh receiver's entry, then a repeat under a
    /// later root, both at `depth`: their compute units.
    fn first_and_repeat_cu(&mut self, receiver: Key, depth: usize, root: Root) -> (u64, u64) {
        let first = self.withdraw_cu(&self.entry(receiver, RELEASED), depth, root);
        let repeat = self.withdraw_cu(&self.entry(receiver, RELEASED_LATER), depth, root);
        (first, repeat)
    }

    /// The transaction a sender sends alone, in `shape`, withdrawing
    /// `entry`, with its serialized length. For a lookup table the table is
    /// written into the SVM first.
    fn sender_transaction(
        &mut self,
        sender: &Keypair,
        entry: &Entry,
        instruction: Instruction,
        shape: Shape,
    ) -> (usize, VersionedTransaction) {
        let per_receiver = [
            entry.receiver,
            associated_token_address(&entry.receiver, &entry.mint, &self.token_program),
            paid_record_address(&entry.receiver, &entry.mint),
        ];
        let instructions = [
            ComputeBudgetInstruction::set_compute_unit_limit(COMPUTE_UNIT_LIMIT),
            ComputeBudgetInstruction::set_compute_unit_price(1),
            instruction.clone(),
        ];
        let message = match shape {
            Shape::Legacy => VersionedMessage::Legacy(Message::new_with_blockhash(
                &instructions,
                Some(&sender.pubkey()),
                &self.world.svm.latest_blockhash(),
            )),
            Shape::LookupTable | Shape::SharedTable => {
                let left_out: &[Key] = match shape {
                    Shape::SharedTable => &per_receiver,
                    _ => &[],
                };
                let table = self.lookup_table(&instruction, left_out);
                VersionedMessage::V0(
                    v0::Message::try_compile(
                        &sender.pubkey(),
                        &instructions,
                        &[table],
                        self.world.svm.latest_blockhash(),
                    )
                    .expect("compile a v0 message"),
                )
            }
        };
        let transaction =
            VersionedTransaction::try_new(message, &[sender]).expect("sign the transaction");
        let size = bincode::serialize(&transaction)
            .expect("serialize the transaction")
            .len();
        (size, transaction)
    }

    /// A lookup table holding every account of `instruction` a lookup can
    /// carry — not a signer, and not the invoked program — but `left_out`.
    fn lookup_table(
        &mut self,
        instruction: &Instruction,
        left_out: &[Key],
    ) -> AddressLookupTableAccount {
        let addresses: Vec<Key> = instruction
            .accounts
            .iter()
            .filter(|meta| {
                !meta.is_signer
                    && meta.pubkey != instruction.program_id
                    && !left_out.contains(&meta.pubkey)
            })
            .map(|meta| meta.pubkey)
            .collect();
        let data = AddressLookupTable {
            meta: LookupTableMeta::default(),
            addresses: addresses.clone().into(),
        }
        .serialize_for_tests()
        .expect("serialize the lookup table");
        let key = put_account(
            &mut self.world.svm,
            data,
            solana_address_lookup_table_interface::program::ID,
        );
        // Addresses extended in the current slot are not yet active, and the
        // table's `last_extended_slot` is 0.
        self.world.svm.warp_to_slot(1);
        AddressLookupTableAccount { key, addresses }
    }

    /// The first withdrawal of a fresh receiver's entry at `depth`, built as a
    /// sender alone sends it in `shape`.
    fn first_withdrawal(&mut self, depth: usize, shape: Shape) -> (usize, VersionedTransaction) {
        let entry = self.entry(Key::new_unique(), RELEASED);
        let (proof, root) = self.publish(&entry, depth);
        let sender = funded_keypair(&mut self.world.svm);
        let instruction = self.withdraw_ix(&entry, &sender.pubkey(), proof, root);
        self.sender_transaction(&sender, &entry, instruction, shape)
    }
}

/// The compute units `withdraw` itself consumed, CPIs included: the last
/// `consumed` line of the program's top-level invocation.
fn program_cu(meta: &TransactionMetadata) -> u64 {
    let prefix = format!("Program {PROGRAM_ID} consumed ");
    meta.logs
        .iter()
        .rev()
        .find_map(|line| line.strip_prefix(&prefix))
        .and_then(|rest| rest.split(' ').next())
        .expect("the program's consumed line")
        .parse()
        .expect("a compute-unit count")
}

/// The gate (issue #7): at each maximum depth the transaction fits the packet
/// and lands, on both token programs; one level deeper it does not fit.
#[test]
fn the_maximum_depth_fits_and_one_more_does_not() {
    for (shape, max) in [
        (Shape::Legacy, MAX_DEPTH_LEGACY),
        (Shape::LookupTable, MAX_DEPTH_LOOKUP_TABLE),
        (Shape::SharedTable, MAX_DEPTH_SHARED_TABLE),
    ] {
        for kind in [MintKind::Classic, MintKind::TransferFee] {
            let mut bench = Bench::new(kind);
            // The deeper one first: building the other publishes the root it
            // is sent against.
            let (deeper, _) = bench.first_withdrawal(max + 1, shape);
            let (size, transaction) = bench.first_withdrawal(max, shape);
            println!(
                "{shape:?} {kind:?}: depth {max} -> {size} bytes, depth {} -> {deeper} bytes, \
                 limit {PACKET_DATA_SIZE}",
                max + 1
            );
            assert!(
                size <= PACKET_DATA_SIZE,
                "{shape:?} depth {max}: {size} bytes"
            );
            assert!(
                deeper > PACKET_DATA_SIZE,
                "{shape:?} depth {}: {deeper} bytes",
                max + 1
            );
            let meta = succeeded(send_v0(&mut bench.world.svm, transaction));
            println!(
                "{shape:?} {kind:?}: depth {max} landed, withdraw {} CU",
                program_cu(&meta)
            );
        }
    }
}

/// The CU table's rows: depth 0, typical and the three maxima; first withdrawal and
/// repeat; classic and Token-2022 with a transfer fee. Each row is the range
/// over `BUMP_SAMPLES` receivers whose two derivations miss no bump, so what
/// varies within a row is the proof's data, not the bump lottery.
#[test]
fn withdraw_compute_units() {
    let token_program_loader = {
        let bench = Bench::new(MintKind::Classic);
        account_owner(&bench.world.svm, &TOKEN_PROGRAM_ID).expect("the token program")
    };
    println!("classic SPL Token loaded under {token_program_loader}");
    for kind in [MintKind::Classic, MintKind::TransferFee] {
        for depth in [
            0,
            typical_depth(),
            MAX_DEPTH_LEGACY,
            MAX_DEPTH_SHARED_TABLE,
            MAX_DEPTH_LOOKUP_TABLE,
        ] {
            // Two benches, one per root: the same receiver misses no bump on
            // either mint, and each sample's stale figure is paired with its
            // live one.
            let mut live = Bench::new(kind);
            let mut stale = Bench::new(kind);
            let mut samples = Vec::new();
            while samples.len() < BUMP_SAMPLES {
                let receiver = Key::new_unique();
                if live.bump_misses(&receiver) != (0, 0) || stale.bump_misses(&receiver) != (0, 0) {
                    continue;
                }
                samples.push((
                    live.first_and_repeat_cu(receiver, depth, Root::Live),
                    stale.first_and_repeat_cu(receiver, depth, Root::Stale),
                ));
            }
            let range = |cus: Vec<u64>| {
                (
                    *cus.iter().min().expect("samples"),
                    *cus.iter().max().expect("samples"),
                )
            };
            let diff = |first: bool| {
                let deltas: Vec<i64> = samples
                    .iter()
                    .map(|&(l, s)| {
                        if first {
                            s.0 as i64 - l.0 as i64
                        } else {
                            s.1 as i64 - l.1 as i64
                        }
                    })
                    .collect();
                (
                    *deltas.iter().min().expect("samples"),
                    *deltas.iter().max().expect("samples"),
                )
            };
            println!(
                "row {kind:?} depth {depth}: live first {:?} repeat {:?}, stale first {:?} \
                 repeat {:?}, stale-live delta first {:?} repeat {:?} CU (min, max)",
                range(samples.iter().map(|s| s.0 .0).collect()),
                range(samples.iter().map(|s| s.0 .1).collect()),
                range(samples.iter().map(|s| s.1 .0).collect()),
                range(samples.iter().map(|s| s.1 .1).collect()),
                diff(true),
                diff(false),
            );
        }
    }
}

/// The bump lottery (cu-rules: a stochastic instruction), sampled at depth 0
/// so that no proof is folded. A failed bump candidate costs one fixed amount
/// per derivation: the associated token account is derived three times on a
/// first withdrawal and once on a repeat, the paid record once on both.
///
/// What is left once the misses are paid for is a residue of a few tens of
/// CU that varies with the keys of the send (the sender is a fresh random key
/// on every send), so the per-miss cost is a least-squares fit of
/// first-minus-repeat — two derivations' worth per ATA miss — and the model
/// holds if the residue left on every sample is smaller than one miss.
#[test]
fn the_bump_search_is_the_receiver_dependent_cost() {
    for kind in [MintKind::Classic, MintKind::TransferFee] {
        let mut bench = Bench::new(kind);
        let samples: Vec<(u32, u32, u64, u64)> = (0..BUMP_SAMPLES)
            .map(|_| {
                let receiver = Key::new_unique();
                let (ata, paid) = bench.bump_misses(&receiver);
                let (first, repeat) = bench.first_and_repeat_cu(receiver, 0, Root::Live);
                (ata, paid, first, repeat)
            })
            .collect();
        assert!(
            samples.iter().any(|s| s.0 > 0) && samples.iter().any(|s| s.1 > 0),
            "{kind:?}: the samples must miss on both derivations"
        );

        let points: Vec<(f64, f64)> = samples
            .iter()
            .map(|&(ata, _, first, repeat)| (f64::from(ata), first as f64 - repeat as f64))
            .collect();
        let n = points.len() as f64;
        let mean_a = points.iter().map(|p| p.0).sum::<f64>() / n;
        let mean_d = points.iter().map(|p| p.1).sum::<f64>() / n;
        let spread: f64 = points.iter().map(|p| (p.0 - mean_a).powi(2)).sum();
        assert!(
            spread > 0.0,
            "{kind:?}: the samples need two ATA miss counts"
        );
        let covariance: f64 = points.iter().map(|p| (p.0 - mean_a) * (p.1 - mean_d)).sum();
        let per_miss = (covariance / spread / 2.0).round() as i64;

        for (path, ata_runs) in [("first", 3), ("repeat", 1)] {
            let residues: Vec<i64> = samples
                .iter()
                .map(|&(ata, paid, first, repeat)| {
                    let cu = if path == "first" { first } else { repeat };
                    cu as i64 - per_miss * i64::from(ata_runs * ata + paid)
                })
                .collect();
            let floor = *residues.iter().min().expect("samples");
            let top = *residues.iter().max().expect("samples");
            assert!(
                top - floor < per_miss,
                "{kind:?} {path}: residue {floor}..={top} spans a miss ({per_miss} CU)"
            );
            let mut counts = std::collections::BTreeMap::new();
            for &(ata, paid, first, repeat) in samples.iter() {
                let cu = if path == "first" { first } else { repeat };
                let entry = counts
                    .entry(ata_runs * ata + paid)
                    .or_insert((0usize, 0u64));
                entry.0 += 1;
                entry.1 = entry.1.max(cu);
            }
            println!(
                "bump {kind:?} {path}: {} samples, {per_miss} CU per miss, \
                 residue {floor}..={top} CU, weighted misses -> (count, max CU) {counts:?}",
                samples.len(),
            );
        }
    }
}
