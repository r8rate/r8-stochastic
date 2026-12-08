//! Instruction perturbation: substitute an account, drop a signature, and send
//! a doomed instruction while proving it moved nothing.

use litesvm::types::FailedTransactionMetadata;
use solana_account::Account;
use solana_instruction::Instruction;
use solana_pubkey::Pubkey as Key;

use crate::harness::{assert_code, send_signed, Keypair, LiteSVM};

/// Swaps one account for another **by the key it currently holds**, never by
/// position: a reorder in the program's account struct must not silently
/// substitute a different slot. The `expect` makes the swap self-checking.
pub fn substitute(mut instruction: Instruction, from: Key, to: Key) -> Instruction {
    let slot = instruction
        .accounts
        .iter_mut()
        .find(|meta| meta.pubkey == from)
        .unwrap_or_else(|| panic!("no account in the instruction holds {from}"));
    slot.pubkey = to;
    instruction
}

/// Clears the signer bit on the slot holding `key`, after checking the bit was
/// set — so clearing a bit that was never there does not pass silently.
pub fn unsign(mut instruction: Instruction, key: Key) -> Instruction {
    let slot = instruction
        .accounts
        .iter_mut()
        .find(|meta| meta.pubkey == key)
        .unwrap_or_else(|| panic!("no account in the instruction holds {key}"));
    assert!(slot.is_signer, "{key} was not a signer to begin with");
    slot.is_signer = false;
    instruction
}

/// Plants a copy of the account at `from` at a fresh address, after `edit`
/// rewrites it — owner, data or both — and returns the address. Lamports are
/// re-set to rent exemption at the edited length.
pub fn plant_copy(svm: &mut LiteSVM, from: &Key, edit: impl FnOnce(&mut Account)) -> Key {
    let mut account = svm
        .get_account(from)
        .unwrap_or_else(|| panic!("no account at {from} to copy"));
    edit(&mut account);
    account.lamports = svm.minimum_balance_for_rent_exemption(account.data.len());
    let address = Key::new_unique();
    svm.set_account(address, account).expect("plant the copy");
    address
}

/// Appends one read-only account no handler declares — the
/// `remaining_accounts` injection every instruction refuses
/// (`RemainingAccountsNotEmpty`).
pub fn with_remaining_account(mut instruction: Instruction) -> Instruction {
    instruction
        .accounts
        .push(solana_instruction::AccountMeta::new_readonly(
            Key::new_unique(),
            false,
        ));
    instruction
}

/// Sends a doomed instruction and proves the reject touched nothing: every
/// account in `watched` holds the same lamports, owner and data afterwards, and
/// one that did not exist still does not.
pub fn expect_rejected(
    svm: &mut LiteSVM,
    payer: &Keypair,
    extra_signers: &[&Keypair],
    instruction: Instruction,
    code: u32,
    watched: &[Key],
) -> FailedTransactionMetadata {
    let snapshot = |svm: &LiteSVM| -> Vec<Option<Account>> {
        watched.iter().map(|key| svm.get_account(key)).collect()
    };
    let before = snapshot(svm);
    let failure = assert_code(send_signed(svm, &[instruction], payer, extra_signers), code);
    assert_eq!(before, snapshot(svm), "a rejected instruction moved state");
    failure
}

#[cfg(test)]
mod tests {
    use solana_instruction::AccountMeta;

    use super::*;

    fn two_account_instruction(first_signer: bool) -> (Instruction, Key, Key) {
        let a = Key::new_unique();
        let b = Key::new_unique();
        let instruction = Instruction {
            program_id: Key::new_unique(),
            accounts: vec![
                AccountMeta {
                    pubkey: a,
                    is_signer: first_signer,
                    is_writable: true,
                },
                AccountMeta {
                    pubkey: b,
                    is_signer: false,
                    is_writable: true,
                },
            ],
            data: vec![],
        };
        (instruction, a, b)
    }

    #[test]
    fn substitute_changes_only_the_named_slot() {
        let (instruction, a, b) = two_account_instruction(true);
        let stranger = Key::new_unique();
        let out = substitute(instruction, a, stranger);
        assert_eq!(out.accounts[0].pubkey, stranger);
        assert_eq!(out.accounts[1].pubkey, b);
    }

    #[test]
    #[should_panic(expected = "no account in the instruction holds ")]
    fn substitute_panics_on_a_key_not_in_the_instruction() {
        let (instruction, ..) = two_account_instruction(true);
        substitute(instruction, Key::new_unique(), Key::new_unique());
    }

    #[test]
    fn unsign_clears_the_bit() {
        let (instruction, a, _b) = two_account_instruction(true);
        let out = unsign(instruction, a);
        assert!(!out.accounts[0].is_signer);
    }

    #[test]
    #[should_panic(expected = " was not a signer to begin with")]
    fn unsign_panics_on_a_slot_that_was_never_a_signer() {
        let (instruction, _a, b) = two_account_instruction(true);
        unsign(instruction, b);
    }
}
