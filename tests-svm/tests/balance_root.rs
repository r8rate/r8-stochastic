//! The program's proof check (`r8_stochastic::balance_root`) against the golden
//! vectors of ADR-0003, `programs/r8-stochastic/vectors/balance-root.json`, which an
//! independent implementation (`gen.py`, Python's hashlib) computed. Native
//! calls only: no transaction, no `.so`.

use std::path::PathBuf;

use anchor_lang::prelude::Pubkey;
use r8_stochastic::balance_root::{entry_leaf, inner_node, proves};
use serde_json::Value;

type Hash = [u8; 32];

struct Entry {
    receiver: Pubkey,
    mint: Pubkey,
    balance: u64,
    released: u64,
    leaf: Hash,
    proof: Vec<Hash>,
}

impl Entry {
    fn leaf_of_fields(&self) -> Hash {
        entry_leaf(&self.receiver, &self.mint, self.balance, self.released)
    }
}

struct Case {
    name: String,
    root: Hash,
    entries: Vec<Entry>,
}

fn vectors() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../programs/r8-stochastic/vectors/balance-root.json");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).expect("parse the vectors")
}

fn hash(value: &Value) -> Hash {
    let hex = value.as_str().expect("a hex string");
    assert_eq!(hex.len(), 64, "a 32-byte hex string: {hex}");
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex digits");
    }
    out
}

fn amount(value: &Value) -> u64 {
    value
        .as_str()
        .expect("a decimal string")
        .parse()
        .expect("a u64")
}

fn hashes(value: &Value) -> Vec<Hash> {
    value
        .as_array()
        .expect("an array")
        .iter()
        .map(hash)
        .collect()
}

fn cases() -> Vec<Case> {
    vectors()["cases"]
        .as_array()
        .expect("cases[]")
        .iter()
        .map(|case| Case {
            name: case["name"].as_str().expect("a name").to_string(),
            root: hash(&case["root"]),
            entries: case["entries"]
                .as_array()
                .expect("entries[]")
                .iter()
                .map(|e| Entry {
                    receiver: Pubkey::new_from_array(hash(&e["receiver"])),
                    mint: Pubkey::new_from_array(hash(&e["mint"])),
                    balance: amount(&e["balance"]),
                    released: amount(&e["released"]),
                    leaf: hash(&e["leaf"]),
                    proof: hashes(&e["proof"]),
                })
                .collect(),
        })
        .collect()
}

/// The number of entries the file holds, counted on the raw JSON.
fn entries_in_file() -> usize {
    vectors()["cases"]
        .as_array()
        .expect("cases[]")
        .iter()
        .map(|case| case["entries"].as_array().expect("entries[]").len())
        .sum()
}

fn flip(mut bytes: Hash) -> Hash {
    bytes[0] ^= 1;
    bytes
}

fn flip_key(key: &Pubkey) -> Pubkey {
    Pubkey::new_from_array(flip(key.to_bytes()))
}

#[test]
fn every_entry_encodes_to_its_leaf_and_proves_against_its_root() {
    let mut checked = 0usize;
    for case in cases() {
        for (i, entry) in case.entries.iter().enumerate() {
            assert_eq!(
                entry.leaf_of_fields(),
                entry.leaf,
                "{} entry {i}: leaf",
                case.name
            );
            assert!(
                proves(&entry.leaf, &entry.proof, &case.root),
                "{} entry {i}: proof",
                case.name
            );
            checked += 1;
        }
    }
    eprintln!("balance_root vectors: {checked} entries checked");
    assert!(checked > 0);
    assert_eq!(checked, entries_in_file());
}

#[test]
fn a_tampered_field_proof_or_root_does_not_prove() {
    let cases = cases();
    let mut checked = 0usize;
    for case in &cases {
        for (i, e) in case.entries.iter().enumerate() {
            let at = format!("{} entry {i}", case.name);
            let tampered = [
                (
                    "receiver",
                    entry_leaf(&flip_key(&e.receiver), &e.mint, e.balance, e.released),
                ),
                (
                    "mint",
                    entry_leaf(&e.receiver, &flip_key(&e.mint), e.balance, e.released),
                ),
                (
                    "balance",
                    entry_leaf(&e.receiver, &e.mint, e.balance ^ 1, e.released),
                ),
                (
                    "released",
                    entry_leaf(&e.receiver, &e.mint, e.balance, e.released ^ 1),
                ),
            ];
            for (field, leaf) in tampered {
                assert!(
                    !proves(&leaf, &e.proof, &case.root),
                    "{at}: {field} flipped"
                );
            }

            let leaf = e.leaf_of_fields();
            for k in 0..e.proof.len() {
                let mut proof = e.proof.clone();
                proof[k] = flip(proof[k]);
                assert!(
                    !proves(&leaf, &proof, &case.root),
                    "{at}: proof[{k}] flipped"
                );
            }
            if let Some((_, shorter)) = e.proof.split_last() {
                assert!(
                    !proves(&leaf, shorter, &case.root),
                    "{at}: last sibling dropped"
                );
            }
            for other in cases.iter().filter(|c| c.name != case.name) {
                assert_ne!(
                    other.root, case.root,
                    "{} and {} share a root",
                    other.name, case.name
                );
                assert!(
                    !proves(&leaf, &e.proof, &other.root),
                    "{at}: root of {}",
                    other.name
                );
            }
            checked += 1;
        }
    }
    assert_eq!(checked, entries_in_file());
}

#[test]
fn an_entry_with_another_entrys_proof_does_not_prove() {
    let mut pairs = 0usize;
    for case in cases() {
        for (a, ea) in case.entries.iter().enumerate() {
            for (b, eb) in case.entries.iter().enumerate().filter(|(b, _)| *b != a) {
                assert!(
                    !proves(&ea.leaf_of_fields(), &eb.proof, &case.root),
                    "{}: entry {a} with the proof of entry {b}",
                    case.name
                );
                pairs += 1;
            }
        }
    }
    assert!(pairs > 0);
}

/// SECURITY property 2: an inner node verifies as a raw hash path, so the
/// check must never take a leaf hash — and no entry encodes to it.
#[test]
fn an_inner_node_is_not_provable_as_an_entry() {
    let vectors = vectors();
    let negative = &vectors["inner_node_as_leaf"];
    let name = negative["case"].as_str().expect("a case name");
    let inner = hash(&negative["inner_node"]);
    let proof = hashes(&negative["proof"]);
    let case = cases()
        .into_iter()
        .find(|c| c.name == name)
        .expect("the case of inner_node_as_leaf");

    // As a raw hash path, the inner node proves.
    assert!(proves(&inner, &proof, &case.root));

    // Its children are the two smallest leaves of the case.
    let mut leaves: Vec<Hash> = case.entries.iter().map(|e| e.leaf).collect();
    leaves.sort();
    let (lo, hi) = (leaves[0], leaves[1]);
    assert_eq!(inner_node(&lo, &hi), inner);

    // An entry built from those children does not encode to it, nor prove.
    let leaf = entry_leaf(
        &Pubkey::new_from_array(lo),
        &Pubkey::new_from_array(hi),
        0,
        0,
    );
    assert_ne!(leaf, inner);
    assert!(!proves(&leaf, &proof, &case.root));
}

#[test]
fn no_entry_proves_against_the_empty_root() {
    let cases = cases();
    let empty = cases
        .iter()
        .find(|c| c.name == "empty")
        .expect("the empty case");
    // Its root is `sha256("")` as gen.py computed it; the SDK's test checks
    // that value against node:crypto.
    assert!(empty.entries.is_empty());

    let mut checked = 0usize;
    for case in cases.iter().filter(|c| c.name != "empty") {
        for e in &case.entries {
            assert!(!proves(&e.leaf_of_fields(), &e.proof, &empty.root));
            assert!(!proves(&e.leaf_of_fields(), &[], &empty.root));
            checked += 1;
        }
    }
    assert_eq!(checked, entries_in_file());
}
