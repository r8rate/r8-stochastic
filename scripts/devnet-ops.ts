/**
 * Sends `initialize_config` and `add_listing` to devnet through the SDK, and
 * shows the state they create. The owner runs it by hand; the wizard
 * (`scripts/devnet-first-deploy-wizard.sh`) runs it for them.
 *
 *   npx tsx scripts/devnet-ops.ts initialize-config --upgrade-authority <keypair.json>
 *       [--payer <keypair.json>] --protocol-authority <pubkey> --operator <pubkey>
 *   npx tsx scripts/devnet-ops.ts add-listing --protocol-authority <keypair.json>
 *       [--payer <keypair.json>] --mint <pubkey>
 *   npx tsx scripts/devnet-ops.ts show [--mint <pubkey>]
 *
 *   common: [--url <rpc>] (default https://api.devnet.solana.com) [--ws <url>] [--execute]
 *
 * Without `--execute` a transaction is built, signed and simulated, never sent.
 * A url naming mainnet is refused before any RPC call, and a cluster whose
 * genesis hash is not devnet's right after. Keypairs inside this repository
 * are refused. Besides the human lines, `KEY=VALUE` lines carry what the
 * wizard reads.
 *
 * The core functions take the program address and a `Transport`, so the test
 * (`tests/devnetOps.test.ts`) drives them against the default build in
 * LiteSVM; this CLI always passes `R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS`.
 */

import { readFileSync, realpathSync } from 'node:fs';
import { sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import {
  address,
  appendTransactionMessageInstructions,
  assertIsTransactionWithBlockhashLifetime,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createSolanaRpcSubscriptions,
  createTransactionMessage,
  devnet,
  getAddressDecoder,
  getAddressEncoder,
  getBase64EncodedWireTransaction,
  getBase64Encoder,
  getProgramDerivedAddress,
  getSignatureFromTransaction,
  getU64Decoder,
  pipe,
  sendAndConfirmTransactionFactory,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
  type Address,
  type Blockhash,
  type Instruction,
  type KeyPairSigner,
} from '@solana/kit';

import {
  findConfigPda,
  findEventAuthorityPda,
  findListingPda,
  findVaultPda,
  getAddListingInstructionAsync,
  getConfigDecoder,
  getInitializeConfigInstructionAsync,
  getListingDecoder,
  parseAddListingInstruction,
  parseInitializeConfigInstruction,
  R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS,
} from '../sdk/index.ts';

export const DEVNET_GENESIS_HASH = 'EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG';
const DEFAULT_URL = 'https://api.devnet.solana.com';
const REPO_ROOT = realpathSync(fileURLToPath(new URL('..', import.meta.url)));
export const BPF_LOADER_UPGRADEABLE = address('BPFLoaderUpgradeab1e11111111111111111111111');
const TOKEN_PROGRAMS: Address[] = [
  address('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA'),
  address('TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb'),
];
const DEFAULT_KEY = '11111111111111111111111111111111';

/** An account as the preflight reads it. */
export interface Account {
  owner: Address;
  executable: boolean;
  data: Uint8Array;
}

/** The chain: devnet's RPC in the CLI, LiteSVM in the test. */
export interface Transport {
  getAccount(at: Address): Promise<Account | null>;
  simulate(
    instructions: Instruction[],
    payer: KeyPairSigner,
  ): Promise<{ err: string | null; logs: string[]; unitsConsumed: bigint | null }>;
  /** Sends and waits for `confirmed`; returns the signature. */
  send(instructions: Instruction[], payer: KeyPairSigner): Promise<string>;
}

// ── guards ──────────────────────────────────────────────────────────────────

export function refuseMainnetUrl(url: string): void {
  if (url.toLowerCase().includes('mainnet')) {
    throw new Error(`refusing ${url}: this script runs against devnet only.`);
  }
}

/** The keypair at `path`, refused if it resolves inside the repository. */
export async function loadKeypair(path: string): Promise<KeyPairSigner> {
  let real: string;
  try {
    real = realpathSync(path);
  } catch {
    throw new Error(`no keypair at ${path}.`);
  }
  if (real === REPO_ROOT || real.startsWith(REPO_ROOT + sep)) {
    throw new Error(`refusing ${path}: it lives inside the repository, and keys never do.`);
  }
  const bytes = JSON.parse(readFileSync(real, 'utf8')) as number[];
  return createKeyPairSignerFromBytes(new Uint8Array(bytes));
}

function parsePubkey(name: string, value: string): Address {
  let parsed: Address;
  try {
    parsed = address(value);
  } catch {
    throw new Error(`${name} ${value} is not a base58 32-byte address.`);
  }
  if (parsed === DEFAULT_KEY) throw new Error(`${name} is the default (all-zero) key.`);
  return parsed;
}

// ── decoders ────────────────────────────────────────────────────────────────

/**
 * The upgrade authority in a `ProgramData` account, `null` if it has none:
 * the bincode of `UpgradeableLoaderState::ProgramData` — variant 3 (u32 LE),
 * slot (u64), `Option<Pubkey>` as a 1-byte tag and 32 bytes.
 */
export function decodeProgramDataAuthority(data: Uint8Array): Address | null {
  const variant = data.length >= 13 ? new DataView(data.buffer, data.byteOffset).getUint32(0, true) : -1;
  if (variant !== 3) throw new Error('the ProgramData account is not UpgradeableLoaderState::ProgramData.');
  if (data[12] === 0) return null;
  return getAddressDecoder().decode(data.subarray(13, 45));
}

export async function findProgramDataAddress(programAddress: Address): Promise<Address> {
  const [programData] = await getProgramDerivedAddress({
    programAddress: BPF_LOADER_UPGRADEABLE,
    seeds: [getAddressEncoder().encode(programAddress)],
  });
  return programData;
}

// ── builders ────────────────────────────────────────────────────────────────

/** Every PDA passed explicitly or derived under `programAddress`: the
 *  generated default for `programData` is the mainnet arm's. */
export async function buildInitializeConfig(
  programAddress: Address,
  input: { upgradeAuthority: KeyPairSigner; payer: KeyPairSigner; protocolAuthority: Address; operator: Address },
) {
  const instruction = await getInitializeConfigInstructionAsync(
    {
      ...input,
      config: (await findConfigPda({ programAddress }))[0],
      programData: await findProgramDataAddress(programAddress),
      eventAuthority: await findEventAuthorityPda(programAddress),
      program: programAddress,
    },
    { programAddress },
  );
  assertProgram(instruction, programAddress);
  return instruction;
}

export async function buildAddListing(
  programAddress: Address,
  input: { protocolAuthority: KeyPairSigner; payer: KeyPairSigner; mint: Address; tokenProgram: Address },
) {
  const instruction = await getAddListingInstructionAsync(
    {
      ...input,
      config: (await findConfigPda({ programAddress }))[0],
      listing: (await findListingPda({ mint: input.mint }, { programAddress }))[0],
      vault: (await findVaultPda({ mint: input.mint }, { programAddress }))[0],
      eventAuthority: await findEventAuthorityPda(programAddress),
      program: programAddress,
    },
    { programAddress },
  );
  assertProgram(instruction, programAddress);
  return instruction;
}

function assertProgram(instruction: Instruction, programAddress: Address): void {
  if (instruction.programAddress !== programAddress) {
    throw new Error(`the instruction targets ${instruction.programAddress}, not ${programAddress}.`);
  }
}

// ── commands ────────────────────────────────────────────────────────────────

async function requireProgram(transport: Transport, programAddress: Address): Promise<void> {
  const program = await transport.getAccount(programAddress);
  if (program === null || !program.executable) {
    throw new Error(`no executable program at ${programAddress}: deploy it first.`);
  }
}

/** Prints Config, and with `mint` the Listing and its Vault. */
export async function show(transport: Transport, programAddress: Address, mint?: Address): Promise<void> {
  await requireProgram(transport, programAddress);
  console.log(`PROGRAM_ID=${programAddress}`);
  const [config] = await findConfigPda({ programAddress });
  console.log(`CONFIG_PDA=${config}`);
  const configAccount = await transport.getAccount(config);
  if (configAccount === null) {
    console.log(`Config: none at ${config} (not initialised)`);
  } else {
    const decoded = getConfigDecoder().decode(configAccount.data);
    console.log(`Config ${config}`);
    console.log(`  protocolAuthority     ${decoded.protocolAuthority}`);
    console.log(`  operator          ${decoded.operator}`);
    console.log(`  paused            ${decoded.paused}`);
    console.log(`  root              ${Buffer.from(decoded.root).toString('hex')}`);
    console.log(`  root_published_at ${decoded.rootPublishedAt}`);
    console.log(`PROTOCOL_AUTHORITY=${decoded.protocolAuthority}`);
    console.log(`OPERATOR=${decoded.operator}`);
  }
  if (mint === undefined) return;

  const [listing] = await findListingPda({ mint }, { programAddress });
  const [vault] = await findVaultPda({ mint }, { programAddress });
  console.log(`LISTING_PDA=${listing}`);
  console.log(`VAULT_PDA=${vault}`);
  const listingAccount = await transport.getAccount(listing);
  if (listingAccount === null) {
    console.log(`Listing: none at ${listing} (mint ${mint} not listed)`);
    return;
  }
  const decoded = getListingDecoder().decode(listingAccount.data);
  console.log(`Listing ${listing}`);
  console.log(`  mint          ${decoded.mint}`);
  console.log(`  token_program ${decoded.tokenProgram}`);
  console.log(`  deposits_open ${decoded.depositsOpen}`);
  console.log(`  bump          ${decoded.bump}`);
  console.log(`  vault_bump    ${decoded.vaultBump}`);
  console.log(`DEPOSITS_OPEN=${decoded.depositsOpen}`);
  const vaultAccount = await transport.getAccount(vault);
  if (vaultAccount === null) {
    console.log(`Vault: none at ${vault}`);
  } else {
    // mint 0..32, owner 32..64, amount 64..72 under both token programs.
    console.log(`Vault ${vault}`);
    console.log(`  owner  ${getAddressDecoder().decode(vaultAccount.data.subarray(32, 64))}`);
    console.log(`  amount ${getU64Decoder().decode(vaultAccount.data, 64)}`);
  }
}

export async function initializeConfig(
  transport: Transport,
  programAddress: Address,
  input: {
    upgradeAuthority: KeyPairSigner;
    payer: KeyPairSigner;
    protocolAuthority: string;
    operator: string;
    execute: boolean;
  },
): Promise<void> {
  await requireProgram(transport, programAddress);
  const programData = await findProgramDataAddress(programAddress);
  const programDataAccount = await transport.getAccount(programData);
  if (programDataAccount === null) throw new Error(`no ProgramData account at ${programData}.`);
  const authority = decodeProgramDataAuthority(programDataAccount.data);
  if (authority !== input.upgradeAuthority.address) {
    throw new Error(
      `the upgrade authority on chain is ${authority ?? 'none (immutable)'}, ` +
        `the signer is ${input.upgradeAuthority.address}.`,
    );
  }
  const [config] = await findConfigPda({ programAddress });
  if ((await transport.getAccount(config)) !== null) {
    await show(transport, programAddress);
    throw new Error(`Config ${config} already initialised.`);
  }
  const instruction = await buildInitializeConfig(programAddress, {
    upgradeAuthority: input.upgradeAuthority,
    payer: input.payer,
    protocolAuthority: parsePubkey('protocolAuthority', input.protocolAuthority),
    operator: parsePubkey('operator', input.operator),
  });

  console.log(`PROGRAM_ID=${programAddress}`);
  console.log(`CONFIG_PDA=${config}`);
  console.log(`initialize_config(protocolAuthority ${input.protocolAuthority}, operator ${input.operator})`);
  printAccounts(parseInitializeConfigInstruction(instruction).accounts);
  await simulateOrSend(transport, [instruction], input.payer, input.execute);
  if (input.execute) await show(transport, programAddress);
}

export async function addListing(
  transport: Transport,
  programAddress: Address,
  input: { protocolAuthority: KeyPairSigner; payer: KeyPairSigner; mint: string; execute: boolean },
): Promise<void> {
  await requireProgram(transport, programAddress);
  const [config] = await findConfigPda({ programAddress });
  const configAccount = await transport.getAccount(config);
  if (configAccount === null) throw new Error(`no Config at ${config}: run initialize-config first.`);
  const configured = getConfigDecoder().decode(configAccount.data).protocolAuthority;
  if (configured !== input.protocolAuthority.address) {
    throw new Error(`config.protocolAuthority is ${configured}, the signer is ${input.protocolAuthority.address}.`);
  }
  const mint = parsePubkey('mint', input.mint);
  const mintAccount = await transport.getAccount(mint);
  if (mintAccount === null) throw new Error(`no account at mint ${mint}.`);
  const tokenProgram = mintAccount.owner;
  if (!TOKEN_PROGRAMS.includes(tokenProgram)) {
    throw new Error(`mint ${mint} is owned by ${tokenProgram}, not by SPL Token or Token-2022.`);
  }
  const [listing] = await findListingPda({ mint }, { programAddress });
  if ((await transport.getAccount(listing)) !== null) {
    throw new Error(`Listing ${listing} already exists for mint ${mint}.`);
  }
  const instruction = await buildAddListing(programAddress, {
    protocolAuthority: input.protocolAuthority,
    payer: input.payer,
    mint,
    tokenProgram,
  });

  const [vault] = await findVaultPda({ mint }, { programAddress });
  console.log(`PROGRAM_ID=${programAddress}`);
  console.log(`CONFIG_PDA=${config}`);
  console.log(`LISTING_PDA=${listing}`);
  console.log(`VAULT_PDA=${vault}`);
  console.log(`TOKEN_PROGRAM=${tokenProgram}`);
  console.log('add_listing()');
  printAccounts(parseAddListingInstruction(instruction).accounts);
  await simulateOrSend(transport, [instruction], input.payer, input.execute);
  if (input.execute) await show(transport, programAddress, mint);
}

function printAccounts(accounts: Record<string, { address: Address }>): void {
  for (const [name, meta] of Object.entries(accounts)) {
    console.log(`  ${name.padEnd(17)} ${meta.address}`);
  }
}

async function simulateOrSend(
  transport: Transport,
  instructions: Instruction[],
  payer: KeyPairSigner,
  execute: boolean,
): Promise<void> {
  if (execute) {
    const signature = await transport.send(instructions, payer);
    console.log(`confirmed: ${signature}`);
    console.log(`SIGNATURE=${signature}`);
    return;
  }
  const simulation = await transport.simulate(instructions, payer);
  console.log('simulation logs:');
  for (const line of simulation.logs) console.log(`  ${line}`);
  console.log(`units consumed: ${simulation.unitsConsumed ?? 'unknown'}`);
  if (simulation.err !== null) throw new Error(`the simulation failed: ${simulation.err}`);
  console.log('DRY RUN — nothing sent');
}

// ── the RPC transport and the CLI ───────────────────────────────────────────

/** `instructions` as one legacy transaction, `payer` paying, signed by every
 *  signer the instructions carry. */
export async function signedTransaction(
  instructions: Instruction[],
  payer: KeyPairSigner,
  lifetime: { blockhash: Blockhash; lastValidBlockHeight: bigint },
) {
  return signTransactionMessageWithSigners(
    pipe(
      createTransactionMessage({ version: 'legacy' }),
      (m) => setTransactionMessageFeePayerSigner(payer, m),
      (m) => setTransactionMessageLifetimeUsingBlockhash(lifetime, m),
      (m) => appendTransactionMessageInstructions(instructions, m),
    ),
  );
}

function rpcTransport(url: string, ws: string): Transport {
  const rpc = createSolanaRpc(devnet(url));
  const sendAndConfirm = sendAndConfirmTransactionFactory({
    rpc,
    rpcSubscriptions: createSolanaRpcSubscriptions(devnet(ws)),
  });
  const latest = async () => (await rpc.getLatestBlockhash({ commitment: 'confirmed' }).send()).value;
  return {
    async getAccount(at) {
      const { value } = await rpc.getAccountInfo(at, { encoding: 'base64', commitment: 'confirmed' }).send();
      if (value === null) return null;
      return {
        owner: value.owner,
        executable: value.executable,
        data: new Uint8Array(getBase64Encoder().encode(value.data[0])),
      };
    },
    async simulate(instructions, payer) {
      const transaction = await signedTransaction(instructions, payer, await latest());
      const { value } = await rpc
        .simulateTransaction(getBase64EncodedWireTransaction(transaction), {
          encoding: 'base64',
          sigVerify: false,
          replaceRecentBlockhash: true,
          commitment: 'confirmed',
        })
        .send();
      return {
        err: value.err === null ? null : JSON.stringify(value.err, (_, v) => (typeof v === 'bigint' ? `${v}` : v)),
        logs: value.logs ?? [],
        unitsConsumed: value.unitsConsumed ?? null,
      };
    },
    async send(instructions, payer) {
      const transaction = await signedTransaction(instructions, payer, await latest());
      assertIsTransactionWithBlockhashLifetime(transaction);
      await sendAndConfirm(transaction, { commitment: 'confirmed' });
      return getSignatureFromTransaction(transaction);
    },
  };
}

export function parseCli(argv: string[]) {
  const { values, positionals } = parseArgs({
    args: argv,
    allowPositionals: true,
    options: {
      'upgrade-authority': { type: 'string' },
      payer: { type: 'string' },
      'protocol-authority': { type: 'string' },
      operator: { type: 'string' },
      mint: { type: 'string' },
      url: { type: 'string', default: DEFAULT_URL },
      ws: { type: 'string' },
      execute: { type: 'boolean', default: false },
    },
  });
  const [command, ...extra] = positionals;
  if (extra.length > 0) throw new Error(`unexpected argument ${extra[0]}.`);
  const need = (flag: keyof typeof values) => {
    const value = values[flag];
    if (typeof value !== 'string') throw new Error(`${command} needs --${flag}.`);
    return value;
  };
  const url = values.url!;
  const ws = values.ws ?? url.replace(/^http/, 'ws');
  const common = { url, ws, execute: values.execute! };
  switch (command) {
    case 'initialize-config':
      return {
        ...common,
        command,
        upgradeAuthority: need('upgrade-authority'),
        payer: values.payer,
        protocolAuthority: need('protocol-authority'),
        operator: need('operator'),
      } as const;
    case 'add-listing':
      return { ...common, command, protocolAuthority: need('protocol-authority'), payer: values.payer, mint: need('mint') } as const;
    case 'show':
      return { ...common, command, mint: values.mint } as const;
    default:
      throw new Error(`unknown command ${command ?? '(none)'}: initialize-config, add-listing or show.`);
  }
}

async function main(argv: string[]): Promise<void> {
  const cli = parseCli(argv);
  refuseMainnetUrl(cli.url);
  refuseMainnetUrl(cli.ws);
  const programAddress = R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS;
  // Keypairs before the network: a refused path never reaches an RPC call.
  const signer =
    cli.command === 'initialize-config'
      ? await loadKeypair(cli.upgradeAuthority)
      : cli.command === 'add-listing'
        ? await loadKeypair(cli.protocolAuthority)
        : null;
  const payer = cli.command !== 'show' && cli.payer !== undefined ? await loadKeypair(cli.payer) : signer;

  const genesis = await createSolanaRpc(cli.url).getGenesisHash().send();
  if (genesis !== DEVNET_GENESIS_HASH) {
    throw new Error(`${cli.url} has genesis hash ${genesis}, not devnet's ${DEVNET_GENESIS_HASH}.`);
  }
  const transport = rpcTransport(cli.url, cli.ws);
  switch (cli.command) {
    case 'initialize-config':
      return initializeConfig(transport, programAddress, {
        upgradeAuthority: signer!,
        payer: payer!,
        protocolAuthority: cli.protocolAuthority,
        operator: cli.operator,
        execute: cli.execute,
      });
    case 'add-listing':
      return addListing(transport, programAddress, {
        protocolAuthority: signer!,
        payer: payer!,
        mint: cli.mint,
        execute: cli.execute,
      });
    case 'show':
      return show(transport, programAddress, cli.mint === undefined ? undefined : parsePubkey('mint', cli.mint));
  }
}

if (process.argv[1] !== undefined && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch((error: unknown) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  });
}
