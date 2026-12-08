//! The rig most cases start from: the program deployed with an upgrade
//! authority in its `ProgramData`, the two roles as keypairs, and — once
//! [`World::initialized`] — the `Config` the real instruction wrote.

use solana_instruction::Instruction;

use crate::client::*;
use crate::harness::*;

pub struct World {
    pub svm: LiteSVM,
    /// Funded; pays every transaction and every rent.
    pub payer: Keypair,
    /// The key the `ProgramData` names.
    pub upgrade_authority: Keypair,
    pub protocol_authority: Keypair,
    pub operator: Keypair,
}

impl World {
    /// The program deployed, its `ProgramData` naming `upgrade_authority`,
    /// and no `Config` yet.
    pub fn deployed() -> Self {
        let mut svm = new_svm();
        let payer = funded_keypair(&mut svm);
        let upgrade_authority = Keypair::new();
        put_program_data(&mut svm, &PROGRAM_ID, Some(upgrade_authority.pubkey()));
        Self {
            svm,
            payer,
            upgrade_authority,
            protocol_authority: Keypair::new(),
            operator: Keypair::new(),
        }
    }

    /// [`World::deployed`], then `initialize_config` by the upgrade authority.
    pub fn initialized() -> Self {
        let mut world = Self::deployed();
        succeeded(world.initialize());
        world
    }

    pub fn initialize_ix(&self) -> Instruction {
        initialize_config_ix(&InitializeConfigParams {
            program_data: program_data_address(&PROGRAM_ID),
            upgrade_authority: self.upgrade_authority.pubkey(),
            payer: self.payer.pubkey(),
            protocol_authority: self.protocol_authority.pubkey(),
            operator: self.operator.pubkey(),
        })
    }

    pub fn initialize(&mut self) -> TxResult {
        let instruction = self.initialize_ix();
        send_signed(
            &mut self.svm,
            &[instruction],
            &self.payer,
            &[&self.upgrade_authority],
        )
    }

    /// `instruction` signed by the payer and `signer`.
    pub fn send_as(&mut self, signer: &Keypair, instruction: Instruction) -> TxResult {
        send_signed(&mut self.svm, &[instruction], &self.payer, &[signer])
    }

    /// `instruction` signed by the payer and the protocol authority.
    pub fn send_as_protocol_authority(&mut self, instruction: Instruction) -> TxResult {
        let protocol_authority = self.protocol_authority.insecure_clone();
        self.send_as(&protocol_authority, instruction)
    }

    /// `add_listing` of `mint`, signed by `signer`, under the mint's own token
    /// program.
    pub fn add_listing_ix_as(&self, signer: &Keypair, mint: &Key) -> Instruction {
        add_listing_ix(&AddListingParams {
            protocol_authority: signer.pubkey(),
            payer: self.payer.pubkey(),
            mint: *mint,
            token_program: account_owner(&self.svm, mint).expect("the mint exists"),
        })
    }

    pub fn list(&mut self, mint: &Key) -> TxResult {
        let instruction = self.add_listing_ix_as(&self.protocol_authority, mint);
        self.send_as_protocol_authority(instruction)
    }

    /// A classic mint, listed.
    pub fn listed_classic_mint(&mut self, decimals: u8) -> Key {
        let mint = put_classic_mint(&mut self.svm, decimals);
        succeeded(self.list(&mint));
        mint
    }

    /// A Token-2022 mint from its bytes, listed.
    pub fn listed_token_2022_mint(&mut self, data: Vec<u8>) -> Key {
        let mint = put_token_2022_mint(&mut self.svm, data);
        succeeded(self.list(&mint));
        mint
    }

    /// `publish_root(root)`, signed by the operator.
    pub fn publish(&mut self, root: [u8; 32]) -> TxResult {
        let operator = self.operator.insecure_clone();
        self.send_as(&operator, publish_root_ix(&operator.pubkey(), root))
    }

    pub fn config(&self) -> Config {
        decode_config(&account_data(&self.svm, &config_address()).expect("the config exists"))
    }

    pub fn listing(&self, mint: &Key) -> Listing {
        decode_listing(
            &account_data(&self.svm, &listing_address(mint)).expect("the listing exists"),
        )
    }
}

/// A depositor holding `balance` of a listed mint, and the deposit it would
/// send.
pub struct Depositor {
    pub keypair: Keypair,
    pub source: Key,
    pub mint: Key,
}

impl Depositor {
    pub fn new(world: &mut World, mint: &Key, balance: u64) -> Self {
        let keypair = Keypair::new();
        let source = put_token_account(
            &mut world.svm,
            &world.payer,
            mint,
            &keypair.pubkey(),
            balance,
        );
        Self {
            keypair,
            source,
            mint: *mint,
        }
    }

    pub fn deposit_ix(&self, world: &World, receiver: &Key, amount: u64) -> Instruction {
        deposit_ix(&DepositParams {
            mint: self.mint,
            depositor: self.keypair.pubkey(),
            source: self.source,
            token_program: account_owner(&world.svm, &self.mint).expect("the mint exists"),
            receiver: *receiver,
            amount,
        })
    }

    pub fn send(&self, world: &mut World, instruction: Instruction) -> TxResult {
        world.send_as(&self.keypair, instruction)
    }
}
