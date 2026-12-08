/**
 * LiteSVM bootstrap — the built `.so`, driven through the generated client.
 *
 * `litesvm` and the client speak ONE dialect, `@solana/kit`: a transaction is
 * built from the client's instructions and handed to the SVM unconverted.
 *
 * **This suite needs Node ≥ 23.** The prebuilt LiteSVM addon aborts the whole
 * process with a bare `std::bad_alloc` under older ABIs, after the test body
 * has passed, so it reads as a worker that exited rather than as a failed
 * assertion (`docs/agents/build-and-test.md`). `scripts/gate.sh program`
 * refuses to run below the floor. Volume work belongs in `tests-svm/`; a file
 * here stays SDK-facing acceptance.
 */

import { fileURLToPath } from 'node:url';

import {
  address,
  addSignersToTransactionMessage,
  AccountRole,
  appendTransactionMessageInstructions,
  compileTransactionMessage,
  createTransactionMessage,
  generateKeyPairSigner,
  getAddressEncoder,
  getProgramDerivedAddress,
  getU64Decoder,
  getU64Encoder,
  lamports,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
  type Address,
  type Instruction,
  type KeyPairSigner,
} from '@solana/kit';
import { FailedTransactionMetadata, LiteSVM, TransactionMetadata } from 'litesvm';

import idl from '../sdk/generated/idl.ts';
import { eventPayloads, R8_STOCHASTIC_PROGRAM_ADDRESS } from '../sdk/index.ts';

export const PROGRAM_SO = fileURLToPath(new URL('../target/deploy/r8_stochastic.so', import.meta.url));
const BUILT_IDL = new URL('../target/idl/r8_stochastic.json', import.meta.url);
export const SOL = 1_000_000_000n;

export type TxResult = TransactionMetadata | FailedTransactionMetadata;

/**
 * The build-configuration gate, the TS half of
 * `tests-svm/src/harness.rs::assert_built_configuration`: the `.so` on disk
 * was built by a `scripts/build-program.sh` that wrote this id into the IDL
 * beside it. A `--features devnet` build left in `target/` fails here with a
 * sentence, instead of failing every case with 4100.
 */
async function assertBuiltConfiguration(): Promise<void> {
  const { readFile } = await import('node:fs/promises');
  const built = JSON.parse(await readFile(BUILT_IDL, 'utf8')) as { address: string };
  if (built.address !== idl.address || built.address !== R8_STOCHASTIC_PROGRAM_ADDRESS) {
    throw new Error(
      `the .so in target/deploy is stale: its IDL declares ${built.address}, the client ` +
        `expects ${R8_STOCHASTIC_PROGRAM_ADDRESS}. Rebuild — \`scripts/build-program.sh\`.`,
    );
  }
}

export async function newSvm(): Promise<LiteSVM> {
  await assertBuiltConfiguration();
  const svm = new LiteSVM();
  svm.addProgramFromFile(R8_STOCHASTIC_PROGRAM_ADDRESS, PROGRAM_SO);
  return svm;
}

export async function fundedKeypair(svm: LiteSVM, sol = 100n): Promise<KeyPairSigner> {
  const signer = await generateKeyPairSigner();
  svm.airdrop(signer.address, lamports(sol * SOL));
  return signer;
}

/**
 * The account keys each successful result's `programIdIndex`es refer to,
 * captured at send time by [`sendTransaction`] — the only place they exist.
 */
const accountKeysByResult = new WeakMap<TransactionMetadata, Address[]>();

/** Sends the instruction list verbatim, `payer` paying. */
export async function sendTransaction(
  svm: LiteSVM,
  instructions: Instruction[],
  payer: KeyPairSigner,
  extraSigners: KeyPairSigner[] = [],
): Promise<TxResult> {
  const message = pipe(
    createTransactionMessage({ version: 'legacy' }),
    (m) => setTransactionMessageFeePayerSigner(payer, m),
    (m) =>
      setTransactionMessageLifetimeUsingBlockhash(
        { blockhash: svm.latestBlockhash(), lastValidBlockHeight: 0n },
        m,
      ),
    (m) => appendTransactionMessageInstructions(instructions, m),
    (m) => addSignersToTransactionMessage(extraSigners, m),
  );
  const transaction = await signTransactionMessageWithSigners(message);
  const result = svm.sendTransaction(transaction);
  if (result instanceof TransactionMetadata) {
    accountKeysByResult.set(result, compileTransactionMessage(message).staticAccounts);
  }
  // A case may send the SAME instruction twice on purpose. Identical bytes
  // under an identical blockhash are one signature, and the transaction cache
  // would reject the repeat as already-processed — not the rejection under
  // test.
  svm.expireBlockhash();
  return result;
}

export function succeeded(result: TxResult): TransactionMetadata {
  if (result instanceof FailedTransactionMetadata) {
    throw new Error(
      `transaction failed: ${result.err()?.toString()}\n${result.meta().logs().join('\n')}`,
    );
  }
  return result;
}

/**
 * The numeric code of a failed transaction; `null` for a success or a failure
 * that is not `InstructionError::Custom`.
 *
 * Read off the DEBUG rendering rather than a JSON round trip: litesvm's error
 * objects are napi classes with no enumerable fields, so `JSON.stringify` on
 * one yields `{}` and a code assertion written against it silently compares
 * `null` to `null`.
 */
export function errorCode(result: TxResult): number | null {
  if (!(result instanceof FailedTransactionMetadata)) return null;
  const custom = /InstructionErrorCustom \{ code: (\d+) \}/.exec(String(result.err()));
  return custom === null ? null : Number(custom[1]);
}

/**
 * A plain `Uint8Array`, deliberately not a `Buffer`: `toEqual` treats the two
 * as different objects even when every byte agrees.
 */
export function accountData(svm: LiteSVM, address: Address): Uint8Array | null {
  const account = svm.getAccount(address);
  return account.exists ? new Uint8Array(account.data) : null;
}

export function accountOwner(svm: LiteSVM, address: Address): Address | null {
  const account = svm.getAccount(address);
  return account.exists ? account.programAddress : null;
}

/** The instruction with ONE read-only account appended. A copy: a Kit
 *  instruction is frozen. */
export function withExtraAccount(instruction: Instruction, extra: Address): Instruction {
  return {
    ...instruction,
    accounts: [...(instruction.accounts ?? []), { address: extra, role: AccountRole.READONLY }],
  };
}

/**
 * The program's `emit_cpi!` payloads in a successful result, **bound to the
 * program that emitted them** (`sdk/eventCpi.ts`). LiteSVM's metadata gives
 * `programIdIndex` on each inner instruction but not the key list to resolve
 * it against, so the binding comes from the sender; this throws rather than
 * returning `[]` when it is missing, because an empty list would read as "no
 * events".
 */
export function programEventPayloads(result: TransactionMetadata): Uint8Array[] {
  const keys = accountKeysByResult.get(result);
  if (keys === undefined) {
    throw new Error('this metadata did not come from sendTransaction: no emitter to bind to');
  }
  return eventPayloads(
    result
      .innerInstructions()
      .flat()
      .map((inner) => {
        const instruction = inner.instruction();
        const emitter = keys[instruction.programIdIndex()];
        if (emitter === undefined) {
          throw new Error(`programIdIndex ${instruction.programIdIndex()} is outside the key list`);
        }
        return { programId: emitter, data: new Uint8Array(instruction.data()) };
      }),
  );
}

/** The BPF Loader Upgradeable, under which `addProgramFromFile` deploys. */
const BPF_LOADER_UPGRADEABLE = address('BPFLoaderUpgradeab1e11111111111111111111111');

/** Classic SPL Token, which `new LiteSVM()` loads. */
export const TOKEN_PROGRAM_ADDRESS = address('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA');

/** The associated token account program, which `new LiteSVM()` loads. */
const ASSOCIATED_TOKEN_PROGRAM = address('ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL');

/** `owner`'s associated token account in `mint` under `tokenProgram`. */
export async function associatedTokenAddress(
  owner: Address,
  mint: Address,
  tokenProgram: Address,
): Promise<Address> {
  const encoder = getAddressEncoder();
  const [ata] = await getProgramDerivedAddress({
    programAddress: ASSOCIATED_TOKEN_PROGRAM,
    seeds: [encoder.encode(owner), encoder.encode(tokenProgram), encoder.encode(mint)],
  });
  return ata;
}

/** Writes raw bytes at `at`, owned by `owner`, rent-exempt for their length. */
function putAccount(svm: LiteSVM, at: Address, data: Uint8Array, owner: Address): void {
  svm.setAccount({
    address: at,
    data,
    executable: false,
    lamports: lamports(svm.minimumBalanceForRentExemption(BigInt(data.length))),
    programAddress: owner,
    space: BigInt(data.length),
  });
}

/**
 * Names `upgradeAuthority` in this program's `ProgramData`, which
 * `addProgramFromFile` writes with no authority. Only the 45-byte header is
 * rewritten — the bincode of `UpgradeableLoaderState::ProgramData`: variant 3
 * (u32), slot (u64), `Some` (1) and the key — and the code after it stays.
 */
export async function putProgramData(svm: LiteSVM, upgradeAuthority: Address): Promise<void> {
  const [programData] = await getProgramDerivedAddress({
    programAddress: BPF_LOADER_UPGRADEABLE,
    seeds: [getAddressEncoder().encode(R8_STOCHASTIC_PROGRAM_ADDRESS)],
  });
  const account = svm.getAccount(programData);
  if (!account.exists) throw new Error('the loader wrote no ProgramData account');
  const data = new Uint8Array(account.data);
  data.fill(0, 0, 45);
  data.set([3, 0, 0, 0], 0);
  data[12] = 1;
  data.set(getAddressEncoder().encode(upgradeAuthority), 13);
  svm.setAccount({ ...account, data });
}

/** A classic SPL mint, 82 bytes: no authorities, initialised. */
export async function putClassicMint(svm: LiteSVM, decimals: number): Promise<Address> {
  const mint = (await generateKeyPairSigner()).address;
  const data = new Uint8Array(82);
  data[44] = decimals;
  data[45] = 1;
  putAccount(svm, mint, data, TOKEN_PROGRAM_ADDRESS);
  return mint;
}

/** A classic SPL token account, 165 bytes, initialised, holding `amount`. */
export async function putTokenAccount(
  svm: LiteSVM,
  mint: Address,
  owner: Address,
  amount: bigint,
): Promise<Address> {
  const account = (await generateKeyPairSigner()).address;
  const data = new Uint8Array(165);
  data.set(getAddressEncoder().encode(mint), 0);
  data.set(getAddressEncoder().encode(owner), 32);
  data.set(getU64Encoder().encode(amount), 64);
  data[108] = 1;
  putAccount(svm, account, data, TOKEN_PROGRAM_ADDRESS);
  return account;
}

/** A token account's balance, at 64..72 under both token programs. */
export function tokenAmount(svm: LiteSVM, account: Address): bigint {
  const data = accountData(svm, account);
  if (data === null) throw new Error(`no token account at ${account}`);
  return getU64Decoder().decode(data, 64);
}
