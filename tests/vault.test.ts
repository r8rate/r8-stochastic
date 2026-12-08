/**
 * The smart contract through the generated client, against the built `.so`
 * in LiteSVM: initialisation by the upgrade authority, a classic listing, a
 * deposit and its `Deposited` event, a root built by the SDK's balance tree
 * and a withdrawal against it, and refusals by their exact codes. The
 * builders, the PDA derivations, the account decoders, the event decoder and
 * the error table all reach the chain. The adversarial matrix is the Rust
 * harness's (`tests-svm/`); this file keeps to a handful of transactions.
 */

import { generateKeyPairSigner } from '@solana/kit';
import { describe, expect, it } from 'vitest';

import { buildBalanceTree } from '../sdk/balanceTree.ts';
import {
  findConfigPda,
  findEventAuthorityPda,
  findListingPda,
  findVaultPda,
  getAddListingInstructionAsync,
  getConfigDecoder,
  getDepositInstructionAsync,
  getInitializeConfigInstructionAsync,
  getListingDecoder,
  getPublishRootInstructionAsync,
  getSetPausedInstructionAsync,
  getWithdrawInstructionAsync,
  parseDepositedEvent,
  parseRootPublishedEvent,
  parseWithdrawnEvent,
  R8_STOCHASTIC_ERROR__NOT_OPERATOR,
  R8_STOCHASTIC_ERROR__NOTHING_TO_WITHDRAW,
  R8_STOCHASTIC_ERROR__PAUSED,
  R8_STOCHASTIC_ERROR__ZERO_ROOT,
  R8_STOCHASTIC_PROGRAM_ADDRESS,
} from '../sdk/index.ts';
import {
  accountData,
  associatedTokenAddress,
  errorCode,
  fundedKeypair,
  newSvm,
  programEventPayloads,
  putClassicMint,
  putProgramData,
  putTokenAccount,
  sendTransaction,
  succeeded,
  tokenAmount,
  TOKEN_PROGRAM_ADDRESS,
} from './harness.ts';

const DECIMALS = 6;
const BALANCE = 10_000_000n;
const AMOUNT = 1_000_000n;

/** An initialised smart contract with one listed classic mint and a depositor
 *  holding `BALANCE` of it. */
async function listedClassicMint() {
  const svm = await newSvm();
  const payer = await fundedKeypair(svm);
  const upgradeAuthority = await generateKeyPairSigner();
  const protocolAuthority = await generateKeyPairSigner();
  const operator = await generateKeyPairSigner();
  const eventAuthority = await findEventAuthorityPda();
  await putProgramData(svm, upgradeAuthority.address);

  succeeded(
    await sendTransaction(
      svm,
      [
        await getInitializeConfigInstructionAsync({
          upgradeAuthority,
          payer,
          protocolAuthority: protocolAuthority.address,
          operator: operator.address,
          eventAuthority,
          program: R8_STOCHASTIC_PROGRAM_ADDRESS,
        }),
      ],
      payer,
    ),
  );

  const mint = await putClassicMint(svm, DECIMALS);
  succeeded(
    await sendTransaction(
      svm,
      [
        await getAddListingInstructionAsync({
          protocolAuthority,
          payer,
          mint,
          tokenProgram: TOKEN_PROGRAM_ADDRESS,
          eventAuthority,
          program: R8_STOCHASTIC_PROGRAM_ADDRESS,
        }),
      ],
      payer,
    ),
  );

  const depositor = await generateKeyPairSigner();
  const source = await putTokenAccount(svm, mint, depositor.address, BALANCE);
  return { svm, payer, protocolAuthority, operator, eventAuthority, mint, depositor, source };
}

describe('the Vault', () => {
  it('initialises, lists a classic mint and takes a deposit for a receiver', async () => {
    const { svm, payer, protocolAuthority, operator, eventAuthority, mint, depositor, source } =
      await listedClassicMint();

    const [config] = await findConfigPda();
    const decodedConfig = getConfigDecoder().decode(accountData(svm, config)!);
    expect(decodedConfig.protocolAuthority).toBe(protocolAuthority.address);
    expect(decodedConfig.operator).toBe(operator.address);
    expect(decodedConfig.paused).toBe(false);

    const [listing] = await findListingPda({ mint });
    const decodedListing = getListingDecoder().decode(accountData(svm, listing)!);
    expect(decodedListing.mint).toBe(mint);
    expect(decodedListing.tokenProgram).toBe(TOKEN_PROGRAM_ADDRESS);
    expect(decodedListing.depositsOpen).toBe(true);

    const receiver = (await generateKeyPairSigner()).address;
    const result = succeeded(
      await sendTransaction(
        svm,
        [
          await getDepositInstructionAsync({
            mint,
            depositor,
            source,
            tokenProgram: TOKEN_PROGRAM_ADDRESS,
            eventAuthority,
            program: R8_STOCHASTIC_PROGRAM_ADDRESS,
            receiver,
            amount: AMOUNT,
          }),
        ],
        payer,
      ),
    );

    const [vault] = await findVaultPda({ mint });
    expect(tokenAmount(svm, vault)).toBe(AMOUNT);
    expect(tokenAmount(svm, source)).toBe(BALANCE - AMOUNT);
    const payloads = programEventPayloads(result);
    expect(payloads).toHaveLength(1);
    expect(parseDepositedEvent(payloads[0]!)).toEqual({
      receiver,
      mint,
      depositor: depositor.address,
      received: AMOUNT,
    });
  });

  it('refuses a deposit while paused with the code the client names', async () => {
    const { svm, payer, protocolAuthority, eventAuthority, mint, depositor, source } =
      await listedClassicMint();
    succeeded(
      await sendTransaction(
        svm,
        [
          await getSetPausedInstructionAsync({
            protocolAuthority,
            eventAuthority,
            program: R8_STOCHASTIC_PROGRAM_ADDRESS,
            paused: true,
          }),
        ],
        payer,
      ),
    );

    const result = await sendTransaction(
      svm,
      [
        await getDepositInstructionAsync({
          mint,
          depositor,
          source,
          tokenProgram: TOKEN_PROGRAM_ADDRESS,
          eventAuthority,
          program: R8_STOCHASTIC_PROGRAM_ADDRESS,
          receiver: (await generateKeyPairSigner()).address,
          amount: AMOUNT,
        }),
      ],
      payer,
    );

    expect(errorCode(result)).toBe(R8_STOCHASTIC_ERROR__PAUSED);
    const [vault] = await findVaultPda({ mint });
    expect(tokenAmount(svm, vault)).toBe(0n);
    expect(tokenAmount(svm, source)).toBe(BALANCE);
  });

  it('publishes a root as the operator and refuses the protocol authority and a zero root', async () => {
    const { svm, payer, protocolAuthority, operator, eventAuthority } = await listedClassicMint();
    const [config] = await findConfigPda();
    const root = new Uint8Array(32).fill(7);
    const publish = async (signer: typeof operator, newRoot: Uint8Array) =>
      sendTransaction(
        svm,
        [
          await getPublishRootInstructionAsync({
            operator: signer,
            eventAuthority,
            program: R8_STOCHASTIC_PROGRAM_ADDRESS,
            root: newRoot,
          }),
        ],
        payer,
      );

    const result = succeeded(await publish(operator, root));
    const decoded = getConfigDecoder().decode(accountData(svm, config)!);
    expect(Array.from(decoded.root)).toEqual(Array.from(root));
    const payloads = programEventPayloads(result);
    expect(payloads).toHaveLength(1);
    expect(parseRootPublishedEvent(payloads[0]!)).toEqual({
      root,
      previous: new Uint8Array(32),
      publishedAt: decoded.rootPublishedAt,
    });

    expect(errorCode(await publish(protocolAuthority, root))).toBe(R8_STOCHASTIC_ERROR__NOT_OPERATOR);
    expect(errorCode(await publish(operator, new Uint8Array(32)))).toBe(R8_STOCHASTIC_ERROR__ZERO_ROOT);
    const after = getConfigDecoder().decode(accountData(svm, config)!);
    expect(Array.from(after.root)).toEqual(Array.from(root));
  });

  it('withdraws an entry of a published root once, to the receiver\'s associated account', async () => {
    const { svm, payer, operator, eventAuthority, mint, depositor, source } =
      await listedClassicMint();
    succeeded(
      await sendTransaction(
        svm,
        [
          await getDepositInstructionAsync({
            mint,
            depositor,
            source,
            tokenProgram: TOKEN_PROGRAM_ADDRESS,
            eventAuthority,
            program: R8_STOCHASTIC_PROGRAM_ADDRESS,
            receiver: (await generateKeyPairSigner()).address,
            amount: AMOUNT,
          }),
        ],
        payer,
      ),
    );

    const receiver = (await generateKeyPairSigner()).address;
    const entry = { receiver, mint, balance: 5_000n, released: 400_000n };
    const others = await Promise.all(
      [1n, 2n, 3n].map(async (released) => ({
        receiver: (await generateKeyPairSigner()).address,
        mint,
        balance: 7n,
        released,
      })),
    );
    const tree = buildBalanceTree([entry, ...others]);
    const proof = tree.proof(receiver, mint);
    expect(proof.length).toBeGreaterThanOrEqual(2);
    succeeded(
      await sendTransaction(
        svm,
        [
          await getPublishRootInstructionAsync({
            operator,
            eventAuthority,
            program: R8_STOCHASTIC_PROGRAM_ADDRESS,
            root: tree.root,
          }),
        ],
        payer,
      ),
    );

    const sender = await fundedKeypair(svm);
    const withdraw = async () =>
      sendTransaction(
        svm,
        [
          await getWithdrawInstructionAsync({
            mint,
            receiver,
            sender,
            tokenProgram: TOKEN_PROGRAM_ADDRESS,
            eventAuthority,
            program: R8_STOCHASTIC_PROGRAM_ADDRESS,
            balance: entry.balance,
            released: entry.released,
            proof,
            expectedRoot: tree.root,
          }),
        ],
        payer,
      );

    const result = succeeded(await withdraw());
    const ata = await associatedTokenAddress(receiver, mint, TOKEN_PROGRAM_ADDRESS);
    const [vault] = await findVaultPda({ mint });
    expect(tokenAmount(svm, ata)).toBe(entry.released);
    expect(tokenAmount(svm, vault)).toBe(AMOUNT - entry.released);
    const payloads = programEventPayloads(result);
    expect(payloads).toHaveLength(1);
    expect(parseWithdrawnEvent(payloads[0]!)).toEqual({
      receiver,
      mint,
      amount: entry.released,
      totalPaid: entry.released,
    });

    expect(errorCode(await withdraw())).toBe(R8_STOCHASTIC_ERROR__NOTHING_TO_WITHDRAW);
    expect(tokenAmount(svm, ata)).toBe(entry.released);
    expect(tokenAmount(svm, vault)).toBe(AMOUNT - entry.released);
  });
});
