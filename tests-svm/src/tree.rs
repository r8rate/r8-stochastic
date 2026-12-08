//! A test-side balance tree (ADR-0003 §4), built on the program's own
//! `entry_leaf` and `inner_node`: leaves sorted by their bytes, adjacent pairs
//! hashed level by level, an unpaired last node moved up unchanged. The SDK's
//! builder (`sdk/balanceTree.ts`) is the one the server uses; this one only
//! gives the cases roots to publish and proofs to send.

use r8_stochastic::balance_root::{entry_leaf, inner_node};
use solana_pubkey::Pubkey;

pub type Hash = [u8; 32];

/// One receiver's balance in one mint, and the total ever released to them.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub receiver: Pubkey,
    pub mint: Pubkey,
    pub balance: u64,
    pub released: u64,
}

impl Entry {
    pub fn leaf(&self) -> Hash {
        entry_leaf(&self.receiver, &self.mint, self.balance, self.released)
    }
}

pub struct Tree {
    /// `levels[0]` is the sorted leaves; the last level is the root alone.
    levels: Vec<Vec<Hash>>,
}

impl Tree {
    /// Panics on no entry: no case here withdraws against an empty tree.
    pub fn build(entries: &[Entry]) -> Self {
        assert!(!entries.is_empty(), "a tree of at least one entry");
        let mut leaves: Vec<Hash> = entries.iter().map(Entry::leaf).collect();
        leaves.sort();
        let mut levels = vec![leaves];
        while levels.last().expect("a level").len() > 1 {
            let level = levels.last().expect("a level");
            let next = level
                .chunks(2)
                .map(|pair| match pair {
                    [a, b] => inner_node(a, b),
                    [last] => *last,
                    _ => unreachable!("chunks(2)"),
                })
                .collect();
            levels.push(next);
        }
        Self { levels }
    }

    pub fn root(&self) -> Hash {
        self.levels.last().expect("a level")[0]
    }

    /// The siblings of `entry`'s leaf, bottom up.
    pub fn proof(&self, entry: &Entry) -> Vec<Hash> {
        let leaf = entry.leaf();
        let mut index = self.levels[0]
            .iter()
            .position(|l| *l == leaf)
            .expect("the entry is in the tree");
        let mut proof = Vec::new();
        for level in &self.levels[..self.levels.len() - 1] {
            if let Some(sibling) = level.get(index ^ 1) {
                proof.push(*sibling);
            }
            index >>= 1;
        }
        proof
    }
}
