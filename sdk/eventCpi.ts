/**
 * The `emit_cpi!` transport.
 *
 * An event's payload arrives as INNER-INSTRUCTION data on a self-CPI, not as a
 * log line: the log buffer is 10 KB, and an instruction that fills it earlier
 * in the transaction silently drops later `emit!` payloads.
 *
 * Wire shape: `[8-byte self-CPI tag][8-byte event discriminator][borsh payload]`.
 *
 * The payload codecs are generated (`generated/client/events/`); the transport
 * is not, and cannot be: nothing in an IDL says the payload travels as a
 * self-CPI or which account authorises it.
 *
 * A consumer of this stream has two obligations.
 *
 * 1. **Filter on the transaction's error.** Payloads of REVERTED transactions
 *    are durably recorded, so a watcher that does not filter replays
 *    operations that never happened.
 * 2. **Bind every payload to the program that emitted it.** Neither
 *    discriminator authenticates anything: the self-CPI tag is a global
 *    anchor-lang constant and an event discriminator is a function of the
 *    struct NAME alone, so any deployed program can emit a well-formed copy.
 *    [`eventPayloads`] discharges this one: it takes instructions that carry
 *    their emitter, and there is no function here that decodes a bare buffer.
 */

import {
  containsBytes,
  getProgramDerivedAddress,
  type Address,
  type ReadonlyUint8Array,
} from '@solana/kit';

import { R8_STOCHASTIC_PROGRAM_ADDRESS } from './generated/client/programs/index.ts';

/** `anchor_lang::event::EVENT_IX_TAG_LE` — the self-CPI instruction tag. */
export const EVENT_IX_TAG: ReadonlyUint8Array = new Uint8Array([
  0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d,
]);

/**
 * The PDA `#[event_cpi]` adds to every instruction that emits: seeds
 * `["__event_authority"]`. The IDL names the account but not its derivation,
 * so the generated builders take it as an input.
 */
export async function findEventAuthorityPda(
  programAddress: Address = R8_STOCHASTIC_PROGRAM_ADDRESS,
): Promise<Address> {
  const [address] = await getProgramDerivedAddress({
    programAddress,
    seeds: ['__event_authority'],
  });
  return address;
}

/** An inner instruction together with the program that ran it. */
export interface EmittedInstruction {
  programId: Address;
  data: ReadonlyUint8Array | Uint8Array;
}

/**
 * The event payloads `programId` emitted, each starting at its 8-byte event
 * discriminator — the form the generated `parse…Event` functions take.
 *
 * Anything another program ran is dropped: a foreign event is not an error, it
 * is not ours.
 */
export function eventPayloads(
  instructions: EmittedInstruction[],
  programId: Address = R8_STOCHASTIC_PROGRAM_ADDRESS,
): Uint8Array[] {
  const payloads: Uint8Array[] = [];
  for (const instruction of instructions) {
    if (instruction.programId !== programId) continue;
    const bytes = instruction.data;
    if (bytes.length < 16 || !containsBytes(bytes, EVENT_IX_TAG, 0)) continue;
    payloads.push(new Uint8Array(bytes.slice(8)));
  }
  return payloads;
}
