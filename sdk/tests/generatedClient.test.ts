/**
 * The generated client against the embedded IDL it was generated from, with
 * no built `.so`. `npm run sdk:client:check` proves the files are current;
 * this proves the values a consumer imports are the IDL's.
 */

import {
  address,
  generateKeyPairSigner,
  getAddressEncoder,
  getProgramDerivedAddress,
} from '@solana/kit';
import { describe, expect, it } from 'vitest';

import idl from '../generated/idl.ts';
import {
  CONFIG_DISCRIMINATOR,
  findConfigPda,
  findEventAuthorityPda,
  findListingPda,
  findVaultPda,
  getDepositInstructionAsync,
  getInitializeConfigInstructionAsync,
  getR8StochasticErrorMessage,
  LISTING_DISCRIMINATOR,
  R8_STOCHASTIC_ERROR__PAYOUT_OVERFLOW,
  R8_STOCHASTIC_ERROR__REMAINING_ACCOUNTS_NOT_EMPTY,
  R8_STOCHASTIC_PROGRAM_ADDRESS,
} from '../index.ts';

describe('the generated client', () => {
  it('carries the program address the IDL declares', () => {
    expect(R8_STOCHASTIC_PROGRAM_ADDRESS).toBe(idl.address);
  });

  it('numbers its errors as the IDL does', () => {
    const [first] = idl.errors;
    const last = idl.errors[idl.errors.length - 1]!;
    expect(first.name).toBe('RemainingAccountsNotEmpty');
    expect(R8_STOCHASTIC_ERROR__REMAINING_ACCOUNTS_NOT_EMPTY).toBe(first.code);
    expect(last.name).toBe('PayoutOverflow');
    expect(R8_STOCHASTIC_ERROR__PAYOUT_OVERFLOW).toBe(last.code);
    // Without a build flag the generated message table is compiled in.
    expect(getR8StochasticErrorMessage(R8_STOCHASTIC_ERROR__REMAINING_ACCOUNTS_NOT_EMPTY)).toBe(first.msg);
  });

  it('carries the account discriminators the IDL declares', () => {
    const config = idl.accounts.find((account) => account.name === 'Config');
    expect(Array.from(CONFIG_DISCRIMINATOR)).toEqual(config?.discriminator);
    const listing = idl.accounts.find((account) => account.name === 'Listing');
    expect(Array.from(LISTING_DISCRIMINATOR)).toEqual(listing?.discriminator);
  });

  it('builds initialize_config with the IDL discriminator and account order', async () => {
    const upgradeAuthority = await generateKeyPairSigner();
    const payer = await generateKeyPairSigner();
    const eventAuthority = await findEventAuthorityPda();

    const instruction = await getInitializeConfigInstructionAsync({
      upgradeAuthority,
      payer,
      protocolAuthority: (await generateKeyPairSigner()).address,
      operator: (await generateKeyPairSigner()).address,
      eventAuthority,
      program: R8_STOCHASTIC_PROGRAM_ADDRESS,
    });

    const declared = idl.instructions.find((entry) => entry.name === 'initialize_config');
    expect(Array.from(instruction.data.slice(0, 8))).toEqual(declared?.discriminator);
    expect(instruction.programAddress).toBe(idl.address);
    const [config] = await findConfigPda();
    // The program's `ProgramData`: its id under the BPF Loader Upgradeable.
    const [programData] = await getProgramDerivedAddress({
      programAddress: address('BPFLoaderUpgradeab1e11111111111111111111111'),
      seeds: [getAddressEncoder().encode(R8_STOCHASTIC_PROGRAM_ADDRESS)],
    });
    expect(instruction.accounts.map((account) => account.address)).toEqual([
      config,
      programData,
      upgradeAuthority.address,
      payer.address,
      '11111111111111111111111111111111',
      eventAuthority,
      R8_STOCHASTIC_PROGRAM_ADDRESS,
    ]);
    expect(declared?.accounts.map((account) => account.name)).toEqual([
      'config',
      'program_data',
      'upgrade_authority',
      'payer',
      'system_program',
      'event_authority',
      'program',
    ]);
  });

  it('derives a deposit\'s listing and Vault from the mint', async () => {
    const mint = (await generateKeyPairSigner()).address;
    const depositor = await generateKeyPairSigner();
    const source = (await generateKeyPairSigner()).address;
    const tokenProgram = (await generateKeyPairSigner()).address;
    const eventAuthority = await findEventAuthorityPda();

    const instruction = await getDepositInstructionAsync({
      mint,
      depositor,
      source,
      tokenProgram,
      eventAuthority,
      program: R8_STOCHASTIC_PROGRAM_ADDRESS,
      receiver: (await generateKeyPairSigner()).address,
      amount: 1n,
    });

    const declared = idl.instructions.find((entry) => entry.name === 'deposit');
    expect(Array.from(instruction.data.slice(0, 8))).toEqual(declared?.discriminator);
    const [config] = await findConfigPda();
    const [listing] = await findListingPda({ mint });
    const [vault] = await findVaultPda({ mint });
    expect(instruction.accounts.map((account) => account.address)).toEqual([
      config,
      listing,
      mint,
      vault,
      depositor.address,
      source,
      tokenProgram,
      eventAuthority,
      R8_STOCHASTIC_PROGRAM_ADDRESS,
    ]);
    expect(declared?.accounts.map((account) => account.name)).toEqual([
      'config',
      'listing',
      'mint',
      'vault',
      'depositor',
      'source',
      'token_program',
      'event_authority',
      'program',
    ]);
  });
});
