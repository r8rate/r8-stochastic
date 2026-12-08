//! The encoding of a balance root (ADR-0003): an entry's leaf, an inner node,
//! and the check of a proof. The tree builder is the TypeScript SDK's
//! (`sdk/balanceTree.ts`); both are checked against the golden vectors in
//! `vectors/balance-root.json`.

use anchor_lang::prelude::Pubkey;
use solana_sha256_hasher::hashv;

/// `sha256(0x00 ‖ receiver ‖ mint ‖ balance LE ‖ released LE)` — 81 bytes
/// (ADR-0003 §1).
pub fn entry_leaf(receiver: &Pubkey, mint: &Pubkey, balance: u64, released: u64) -> [u8; 32] {
    hashv(&[
        &[0x00],
        receiver.as_ref(),
        mint.as_ref(),
        &balance.to_le_bytes(),
        &released.to_le_bytes(),
    ])
    .to_bytes()
}

/// `sha256(0x01 ‖ min(a, b) ‖ max(a, b))`, the children compared as bytes
/// (ADR-0003 §2).
pub fn inner_node(a: &[u8; 32], b: &[u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    hashv(&[&[0x01], lo, hi]).to_bytes()
}

/// Folds `leaf` with each sibling of `proof` in order and compares the result
/// with `root` (ADR-0003 §3). The caller computes `leaf` with [`entry_leaf`]
/// from the entry's fields; a leaf hash is never taken as input.
pub fn proves(leaf: &[u8; 32], proof: &[[u8; 32]], root: &[u8; 32]) -> bool {
    proof
        .iter()
        .fold(*leaf, |node, sibling| inner_node(&node, sibling))
        == *root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inner_node_is_symmetric() {
        let a = [0x11; 32];
        let b = [0x22; 32];
        assert_eq!(inner_node(&a, &b), inner_node(&b, &a));
        assert_ne!(inner_node(&a, &b), inner_node(&a, &a));
    }

    #[test]
    fn entry_leaf_hashes_exactly_81_bytes() {
        let receiver = Pubkey::new_from_array([0xaa; 32]);
        let mint = Pubkey::new_from_array([0xbb; 32]);
        let balance = 0x0102_0304_0506_0708_u64;
        let released = u64::MAX;

        let mut buf = Vec::new();
        buf.push(0x00);
        buf.extend_from_slice(receiver.as_ref());
        buf.extend_from_slice(mint.as_ref());
        buf.extend_from_slice(&[0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]);
        buf.extend_from_slice(&[0xff; 8]);
        assert_eq!(buf.len(), 81);

        assert_eq!(
            entry_leaf(&receiver, &mint, balance, released),
            hashv(&[&buf]).to_bytes()
        );
    }
}
