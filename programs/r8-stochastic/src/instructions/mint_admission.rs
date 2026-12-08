//! A mint's admission, run once, in `add_listing` (ADR-0002 §1): r8-contracts'
//! rules for its quote mints, unchanged (its `quote_admission.rs`).
//!
//! A classic mint is admitted. A Token-2022 mint passes two structural checks
//! and a whole read of its TLV region, then is refused on exactly four rows —
//! NonTransferable, a transfer hook naming a program, a default account state
//! other than Initialized, a pausable config that is paused. Every other type
//! this build knows, a permanent delegate included, is the protocol authority's
//! review. A type this build does not know and a malformed region fail
//! closed.

use anchor_lang::prelude::*;
use anchor_spl::token_2022::spl_token_2022::extension::default_account_state::DefaultAccountState;
use anchor_spl::token_2022::spl_token_2022::extension::pausable::PausableConfig;
use anchor_spl::token_2022::spl_token_2022::extension::transfer_hook::TransferHook;
use anchor_spl::token_2022::spl_token_2022::extension::{
    AccountType, BaseStateWithExtensions, ExtensionType, StateWithExtensions,
};
use anchor_spl::token_2022::spl_token_2022::pod::PodMultisig;
use anchor_spl::token_2022::spl_token_2022::state::{AccountState, Mint as Token2022Mint};

use crate::errors::R8StochasticError;

/// A token ACCOUNT's length, which every extended mint is padded past before
/// its account-type byte — `spl_token_2022::extension::BASE_ACCOUNT_LENGTH`,
/// which the crate keeps private.
const BASE_ACCOUNT_LEN: usize = 165;

/// The listing's admission. The loader has already fixed the owner to one of
/// the two token programs, and a classic mint has no TLV region: it is
/// admitted.
pub fn admit_mint(mint: &AccountInfo) -> Result<()> {
    if mint.owner != &anchor_spl::token_2022::ID {
        return Ok(());
    }
    let data = mint.try_borrow_data()?;
    listable_extension_types(&data)?;
    Ok(())
}

/// The predicate over the raw bytes of a Token-2022 mint: the two structural
/// checks and the whole read, then the four refusals. Returns the mint's
/// extension types.
pub fn listable_extension_types(data: &[u8]) -> Result<Vec<ExtensionType>> {
    let (mint, extensions) = read_extension_types(data)?;
    for extension in &extensions {
        require!(
            is_listable(&mint, *extension)?,
            R8StochasticError::MintExtensionRefused
        );
    }
    Ok(extensions)
}

/// The two structural checks, then the whole TLV read.
fn read_extension_types(
    data: &[u8],
) -> Result<(StateWithExtensions<'_, Token2022Mint>, Vec<ExtensionType>)> {
    // The multisig-length exclusion: at 355 bytes a multisig and an extended
    // mint are not distinguishable by size alone.
    require!(
        data.len() != core::mem::size_of::<PodMultisig>(),
        R8StochasticError::MintNotAMint
    );
    // The account-type byte: a token ACCOUNT padded to a mint's length cannot
    // be presented as one.
    if data.len() > BASE_ACCOUNT_LEN {
        let account_type = *data
            .get(BASE_ACCOUNT_LEN)
            .ok_or(R8StochasticError::MintNotAMint)?;
        require!(
            account_type == AccountType::Mint as u8,
            R8StochasticError::MintNotAMint
        );
    }
    // A type this build does not know and a truncated or malformed region
    // fail closed here, inside the crate's own reader.
    let mint = StateWithExtensions::<Token2022Mint>::unpack(data)
        .map_err(|_| R8StochasticError::MintExtensionRefused)?;
    let extensions = mint
        .get_extension_types()
        .map_err(|_| R8StochasticError::MintExtensionRefused)?;
    Ok((mint, extensions))
}

/// The four rows no review can make work (ADR-0002 §1). **The final arm
/// admits.**
fn is_listable(
    mint: &StateWithExtensions<Token2022Mint>,
    extension: ExtensionType,
) -> Result<bool> {
    let refused = |_| error!(R8StochasticError::MintExtensionRefused);
    Ok(match extension {
        // A Vault that cannot pay out.
        ExtensionType::NonTransferable => false,
        // This smart contract resolves no extra accounts, so it cannot make a
        // transfer through a hook program.
        ExtensionType::TransferHook => {
            let hook = mint.get_extension::<TransferHook>().map_err(refused)?;
            Option::<Pubkey>::from(hook.program_id).is_none()
        }
        // Any default but Initialized is a Vault born frozen.
        ExtensionType::DefaultAccountState => {
            let default = mint
                .get_extension::<DefaultAccountState>()
                .map_err(refused)?;
            default.state == AccountState::Initialized as u8
        }
        // A paused mint fails every transfer today.
        ExtensionType::Pausable => {
            let pausable = mint.get_extension::<PausableConfig>().map_err(refused)?;
            !bool::from(pausable.paused)
        }
        _ => true,
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    reason = "test assertions: a panic here IS the test failing."
)]
mod tests {
    use super::*;
    use anchor_lang::solana_program::program_pack::Pack;

    /// The base mint, 82 bytes, initialised and with no authority.
    fn base_mint(decimals: u8) -> Vec<u8> {
        let mint = anchor_spl::token::spl_token::state::Mint {
            mint_authority: anchor_lang::solana_program::program_option::COption::None,
            supply: 0,
            decimals,
            is_initialized: true,
            freeze_authority: anchor_lang::solana_program::program_option::COption::None,
        };
        let mut data = vec![0u8; anchor_spl::token::spl_token::state::Mint::LEN];
        anchor_spl::token::spl_token::state::Mint::pack_into_slice(&mint, &mut data);
        data
    }

    /// A Token-2022 mint written by hand: the base padded to 165, the
    /// account-type byte, then one TLV entry per `(type, value)` pair. The
    /// reader is what these tests exercise, so nothing here goes through the
    /// crate's writer.
    fn mint_with(account_type: u8, entries: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut data = base_mint(6);
        data.resize(BASE_ACCOUNT_LEN, 0);
        data.push(account_type);
        for (extension, value) in entries {
            data.extend_from_slice(&extension.to_le_bytes());
            data.extend_from_slice(&u16::try_from(value.len()).unwrap().to_le_bytes());
            data.extend_from_slice(value);
        }
        data
    }

    /// The crate's own value length for a sized type: an account with one
    /// extension is `BASE_ACCOUNT_LEN + 1 + 4 + value`.
    fn value_len(extension: ExtensionType) -> usize {
        ExtensionType::try_calculate_account_len::<Token2022Mint>(&[extension]).unwrap()
            - BASE_ACCOUNT_LEN
            - 1
            - 4
    }

    fn zeroed(extension: ExtensionType) -> (u16, Vec<u8>) {
        (u16::from(extension), vec![0u8; value_len(extension)])
    }

    fn code<T: std::fmt::Debug>(result: Result<T>) -> u32 {
        match result.expect_err("expected a refusal") {
            Error::AnchorError(error) => error.error_code_number,
            other => panic!("expected an anchor error, got {other:?}"),
        }
    }

    fn refused() -> u32 {
        u32::from(R8StochasticError::MintExtensionRefused)
    }

    fn not_a_mint() -> u32 {
        u32::from(R8StochasticError::MintNotAMint)
    }

    /// The hook slot: authority (32) then program id (32).
    fn transfer_hook_slot(
        authority: Option<[u8; 32]>,
        program: Option<[u8; 32]>,
    ) -> (u16, Vec<u8>) {
        let mut value = vec![0u8; value_len(ExtensionType::TransferHook)];
        if let Some(authority) = authority {
            value[0..32].copy_from_slice(&authority);
        }
        if let Some(program) = program {
            value[32..64].copy_from_slice(&program);
        }
        (u16::from(ExtensionType::TransferHook), value)
    }

    fn default_account_state(state: AccountState) -> (u16, Vec<u8>) {
        (
            u16::from(ExtensionType::DefaultAccountState),
            vec![state as u8],
        )
    }

    fn pausable(paused: bool) -> (u16, Vec<u8>) {
        let mut value = vec![0u8; value_len(ExtensionType::Pausable)];
        *value.last_mut().unwrap() = u8::from(paused);
        (u16::from(ExtensionType::Pausable), value)
    }

    /// A metadata entry is variable-length TLV, so it is written minimally:
    /// update authority, mint, three empty strings and an empty
    /// additional-metadata vector.
    fn token_metadata() -> (u16, Vec<u8>) {
        let mut value = vec![0u8; 64];
        for _ in 0..4 {
            value.extend_from_slice(&0u32.to_le_bytes());
        }
        (u16::from(ExtensionType::TokenMetadata), value)
    }

    /// **The listing refuses exactly the four rows**: a set hook PROGRAM with
    /// or without an authority beside it, and every default state but
    /// Initialized.
    #[test]
    fn the_listing_refuses_the_four_rows() {
        for entry in [
            zeroed(ExtensionType::NonTransferable),
            transfer_hook_slot(None, Some([7u8; 32])),
            transfer_hook_slot(Some([9u8; 32]), Some([7u8; 32])),
            default_account_state(AccountState::Frozen),
            default_account_state(AccountState::Uninitialized),
            pausable(true),
        ] {
            let extension = ExtensionType::try_from(entry.0).unwrap();
            let data = mint_with(AccountType::Mint as u8, &[entry]);
            assert_eq!(
                code(listable_extension_types(&data)),
                refused(),
                "{extension:?} in a refused state was listed"
            );
        }
    }

    /// **Every other type this build knows is listed**, alone and in its
    /// admitted state — the whole `u16` is probed, so a type the crate adds
    /// joins this test by itself.
    #[test]
    fn the_listing_admits_every_other_type_this_build_knows() {
        assert_eq!(listable_extension_types(&base_mint(6)).unwrap(), vec![]);

        let mut listed = Vec::new();
        for raw in 1..=u16::MAX {
            let Ok(extension) = ExtensionType::try_from(raw) else {
                continue;
            };
            let entry = match extension {
                ExtensionType::NonTransferable => continue,
                ExtensionType::TokenMetadata => token_metadata(),
                ExtensionType::DefaultAccountState => {
                    default_account_state(AccountState::Initialized)
                }
                _ => zeroed(extension),
            };
            let data = mint_with(AccountType::Mint as u8, &[entry]);
            assert_eq!(
                listable_extension_types(&data).unwrap(),
                vec![extension],
                "{extension:?} was refused"
            );
            listed.push(extension);
        }
        // The probe reached the rows ADR-0001 point 8 would have refused and
        // ADR-0002 §1 admits, and the reviewed hook and pausable states.
        for named in [
            ExtensionType::PermanentDelegate,
            ExtensionType::TransferHook,
            ExtensionType::Pausable,
            ExtensionType::TransferFeeConfig,
        ] {
            assert!(listed.contains(&named), "{named:?} was never probed");
        }

        // A permanent delegate beside a hook slot whose authority alone is set.
        let delegate_and_hook_authority = mint_with(
            AccountType::Mint as u8,
            &[
                zeroed(ExtensionType::PermanentDelegate),
                transfer_hook_slot(Some([9u8; 32]), None),
            ],
        );
        assert_eq!(
            listable_extension_types(&delegate_and_hook_authority).unwrap(),
            vec![
                ExtensionType::PermanentDelegate,
                ExtensionType::TransferHook
            ]
        );
    }

    /// The listing fails closed where the reader does: a type no Token-2022
    /// release has assigned, a length that runs past the account, and a hook
    /// entry too short to read.
    #[test]
    fn the_listing_fails_closed_on_what_the_reader_cannot_read() {
        let unknown = mint_with(AccountType::Mint as u8, &[(0xF00D, vec![0u8; 8])]);
        assert_eq!(code(listable_extension_types(&unknown)), refused());

        let mut truncated = mint_with(
            AccountType::Mint as u8,
            &[zeroed(ExtensionType::TransferFeeConfig)],
        );
        truncated.truncate(truncated.len() - 1);
        assert_eq!(code(listable_extension_types(&truncated)), refused());

        let short_hook = mint_with(
            AccountType::Mint as u8,
            &[(u16::from(ExtensionType::TransferHook), vec![0u8; 10])],
        );
        assert_eq!(code(listable_extension_types(&short_hook)), refused());
    }

    /// The two structural checks: the bytes are not a mint at all.
    #[test]
    fn the_listing_keeps_the_two_structural_checks() {
        let wrong_account_type = mint_with(
            AccountType::Account as u8,
            &[zeroed(ExtensionType::TransferFeeConfig)],
        );
        assert_eq!(
            code(listable_extension_types(&wrong_account_type)),
            not_a_mint()
        );

        let mut multisig = mint_with(
            AccountType::Mint as u8,
            &[zeroed(ExtensionType::TransferFeeConfig)],
        );
        multisig.resize(core::mem::size_of::<PodMultisig>(), 0);
        assert_eq!(code(listable_extension_types(&multisig)), not_a_mint());
    }
}
