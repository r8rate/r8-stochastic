/**
 * `scripts/devnet-ops.ts` without a network: its guards, its ProgramData
 * decoder and its builders under the devnet id, then `initialize-config` and
 * `add-listing` end to end against the default build in LiteSVM — the same
 * functions the CLI runs, with LiteSVM standing in for the RPC.
 */

import { readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  createKeyPairSignerFromPrivateKeyBytes,
  generateKeyPairSigner,
  getAddressEncoder,
  getProgramDerivedAddress,
  type Address,
} from '@solana/kit';
import { FailedTransactionMetadata } from 'litesvm';
import { describe, expect, it } from 'vitest';

import {
  addListing,
  BPF_LOADER_UPGRADEABLE,
  buildAddListing,
  buildInitializeConfig,
  decodeProgramDataAuthority,
  findProgramDataAddress,
  initializeConfig,
  loadKeypair,
  parseCli,
  refuseMainnetUrl,
  signedTransaction,
  type Transport,
} from '../scripts/devnet-ops.ts';
import {
  getConfigDecoder,
  getListingDecoder,
  parseAddListingInstruction,
  parseInitializeConfigInstruction,
  R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS,
  R8_STOCHASTIC_PROGRAM_ADDRESS,
} from '../sdk/index.ts';
import {
  accountData,
  fundedKeypair,
  newSvm,
  putClassicMint,
  putProgramData,
  sendTransaction,
  succeeded,
  TOKEN_PROGRAM_ADDRESS,
} from './harness.ts';

/** The PDA of a string seed, and a mint after it if given. */
async function pda(programAddress: Address, seed: string, mint?: Address): Promise<Address> {
  const seeds = mint === undefined ? [seed] : [seed, getAddressEncoder().encode(mint)];
  return (await getProgramDerivedAddress({ programAddress, seeds }))[0];
}

/** Every PDA the two builders put in their instructions, derived under `programAddress`. */
async function assertPdas(programAddress: Address): Promise<void> {
  const signer = await generateKeyPairSigner();
  const mint = (await generateKeyPairSigner()).address;
  const [programData] = await getProgramDerivedAddress({
    programAddress: BPF_LOADER_UPGRADEABLE,
    seeds: [getAddressEncoder().encode(programAddress)],
  });
  const config = await pda(programAddress, 'config');
  const eventAuthority = await pda(programAddress, '__event_authority');

  const init = parseInitializeConfigInstruction(
    await buildInitializeConfig(programAddress, {
      upgradeAuthority: signer,
      payer: signer,
      protocolAuthority: signer.address,
      operator: signer.address,
    }),
  );
  expect(init.programAddress).toBe(programAddress);
  expect(init.accounts.config.address).toBe(config);
  expect(init.accounts.programData.address).toBe(programData);
  expect(init.accounts.eventAuthority.address).toBe(eventAuthority);
  expect(init.accounts.program.address).toBe(programAddress);

  const list = parseAddListingInstruction(
    await buildAddListing(programAddress, {
      protocolAuthority: signer,
      payer: signer,
      mint,
      tokenProgram: TOKEN_PROGRAM_ADDRESS,
    }),
  );
  expect(list.programAddress).toBe(programAddress);
  expect(list.accounts.config.address).toBe(config);
  expect(list.accounts.listing.address).toBe(await pda(programAddress, 'listing', mint));
  expect(list.accounts.vault.address).toBe(await pda(programAddress, 'vault', mint));
  expect(list.accounts.eventAuthority.address).toBe(eventAuthority);
  expect(list.accounts.program.address).toBe(programAddress);
}

describe('devnet-ops', () => {
  it('derives every PDA under the devnet id', async () => {
    await assertPdas(R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS);
  });

  it('refuses a mainnet url and an in-repo keypair, and loads one outside', async () => {
    expect(() => refuseMainnetUrl('https://API.Mainnet-Beta.solana.com')).toThrow(/devnet only/);
    expect(() => refuseMainnetUrl('https://api.devnet.solana.com')).not.toThrow();
    const inRepo = fileURLToPath(new URL('../package.json', import.meta.url));
    await expect(loadKeypair(inRepo)).rejects.toThrow(/inside the repository/);

    // The solana CLI's format: the 32-byte seed, then the public key.
    const seed = crypto.getRandomValues(new Uint8Array(32));
    const signer = await createKeyPairSignerFromPrivateKeyBytes(seed);
    const bytes = new Uint8Array([...seed, ...getAddressEncoder().encode(signer.address)]);
    const outside = join(tmpdir(), `devnet-ops-${process.pid}.json`);
    writeFileSync(outside, JSON.stringify([...bytes]));
    expect((await loadKeypair(outside)).address).toBe(signer.address);
  });

  it('parses the commands and refuses an unknown one', () => {
    expect(parseCli(['show']).ws).toBe('wss://api.devnet.solana.com');
    expect(() => parseCli(['initialize-config', '--operator', 'x'])).toThrow(/needs --upgrade-authority/);
    expect(() => parseCli(['bogus'])).toThrow(/unknown command/);
  });

  it('takes --protocol-authority in kebab-case and refuses camelCase', () => {
    const init = ['initialize-config', '--upgrade-authority', 'u', '--operator', 'o'];
    expect(parseCli([...init, '--protocol-authority', 'p'])).toMatchObject({ protocolAuthority: 'p' });
    expect(() => parseCli(init)).toThrow('initialize-config needs --protocol-authority.');
    expect(() => parseCli([...init, '--protocolAuthority', 'p'])).toThrow(/Unknown option/);
    const add = ['add-listing', '--mint', 'm'];
    expect(parseCli([...add, '--protocol-authority', 'k'])).toMatchObject({ protocolAuthority: 'k' });
    expect(() => parseCli(add)).toThrow('add-listing needs --protocol-authority.');
    expect(() => parseCli([...add, '--protocolAuthority', 'k'])).toThrow(/Unknown option/);
  });

  it('parses every ops call the wizard makes', () => {
    const wizard = readFileSync(fileURLToPath(new URL('../scripts/devnet-first-deploy-wizard.sh', import.meta.url)), 'utf8');
    const arrays = [...wizard.matchAll(/^\s*args=\(([^)\n]*)\)/gm)].map((m) => m[1]!);
    expect(arrays.length).toBeGreaterThanOrEqual(2);
    expect(arrays.map((a) => a.split(/\s+/)[0])).toEqual(expect.arrayContaining(['initialize-config', 'add-listing']));
    for (const array of arrays) {
      const argv = array
        .trim()
        .split(/\s+/)
        .map((word) => (word.startsWith('"$') ? 'placeholder' : word));
      expect(() => parseCli(argv), array).not.toThrow();
    }
  });

  it('initialises and lists a mint against the default build in LiteSVM', async () => {
    await assertPdas(R8_STOCHASTIC_PROGRAM_ADDRESS);

    const svm = await newSvm();
    const upgradeAuthority = await fundedKeypair(svm);
    const protocolAuthority = await fundedKeypair(svm);
    const operator = (await generateKeyPairSigner()).address;
    await putProgramData(svm, upgradeAuthority.address);

    const programData = accountData(svm, await findProgramDataAddress(R8_STOCHASTIC_PROGRAM_ADDRESS))!;
    expect(decodeProgramDataAuthority(programData)).toBe(upgradeAuthority.address);

    const transport: Transport = {
      async getAccount(at) {
        const account = svm.getAccount(at);
        if (!account.exists) return null;
        return { owner: account.programAddress, executable: account.executable, data: new Uint8Array(account.data) };
      },
      async simulate(instructions, payer) {
        const transaction = await signedTransaction(instructions, payer, {
          blockhash: svm.latestBlockhash(),
          lastValidBlockHeight: 0n,
        });
        const result = svm.simulateTransaction(transaction);
        const failed = result instanceof FailedTransactionMetadata;
        return {
          err: failed ? String(result.err()) : null,
          logs: result.meta().logs(),
          unitsConsumed: result.meta().computeUnitsConsumed(),
        };
      },
      async send(instructions, payer) {
        succeeded(await sendTransaction(svm, instructions, payer));
        return 'litesvm';
      },
    };

    const config = await pda(R8_STOCHASTIC_PROGRAM_ADDRESS, 'config');
    const init = {
      upgradeAuthority,
      payer: upgradeAuthority,
      protocolAuthority: protocolAuthority.address,
      operator,
    };
    // Dry run first: it must leave nothing behind.
    await initializeConfig(transport, R8_STOCHASTIC_PROGRAM_ADDRESS, { ...init, execute: false });
    expect(accountData(svm, config)).toBeNull();
    await initializeConfig(transport, R8_STOCHASTIC_PROGRAM_ADDRESS, { ...init, execute: true });
    const decodedConfig = getConfigDecoder().decode(accountData(svm, config)!);
    expect(decodedConfig.protocolAuthority).toBe(protocolAuthority.address);
    expect(decodedConfig.operator).toBe(operator);
    await expect(
      initializeConfig(transport, R8_STOCHASTIC_PROGRAM_ADDRESS, { ...init, execute: false }),
    ).rejects.toThrow(/already initialised/);

    const mint = await putClassicMint(svm, 6);
    const list = { protocolAuthority, payer: protocolAuthority, mint };
    const listing = await pda(R8_STOCHASTIC_PROGRAM_ADDRESS, 'listing', mint);
    await addListing(transport, R8_STOCHASTIC_PROGRAM_ADDRESS, { ...list, execute: false });
    expect(accountData(svm, listing)).toBeNull();
    await addListing(transport, R8_STOCHASTIC_PROGRAM_ADDRESS, { ...list, execute: true });
    expect(getListingDecoder().decode(accountData(svm, listing)!).depositsOpen).toBe(true);
  });
});
