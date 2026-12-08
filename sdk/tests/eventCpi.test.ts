/**
 * The `emit_cpi!` transport, with no built `.so`: what `eventPayloads` keeps
 * and what it drops.
 */

import { generateKeyPairSigner } from '@solana/kit';
import { describe, expect, it } from 'vitest';

import {
  CONFIG_INITIALIZED_EVENT_DISCRIMINATOR,
  EVENT_IX_TAG,
  eventPayloads,
  getConfigInitializedEventEncoder,
  parseConfigInitializedEvent,
  R8_STOCHASTIC_PROGRAM_ADDRESS,
} from '../index.ts';

async function selfCpiData() {
  const event = {
    protocolAuthority: (await generateKeyPairSigner()).address,
    operator: (await generateKeyPairSigner()).address,
    initializedAt: 1_700_000_000n,
  };
  const payload = getConfigInitializedEventEncoder().encode(event);
  const data = new Uint8Array(EVENT_IX_TAG.length + payload.length);
  data.set(EVENT_IX_TAG, 0);
  data.set(payload, EVENT_IX_TAG.length);
  return { event, data };
}

describe('eventPayloads', () => {
  it('returns the payload the program emitted, from its event discriminator on', async () => {
    const { event, data } = await selfCpiData();

    const payloads = eventPayloads([{ programId: R8_STOCHASTIC_PROGRAM_ADDRESS, data }]);

    expect(payloads).toHaveLength(1);
    expect(payloads[0]!.slice(0, 8)).toEqual(
      new Uint8Array(CONFIG_INITIALIZED_EVENT_DISCRIMINATOR),
    );
    expect(parseConfigInitializedEvent(payloads[0]!)).toEqual(event);
  });

  it('drops the same bytes when another program ran the instruction', async () => {
    const { data } = await selfCpiData();
    const stranger = (await generateKeyPairSigner()).address;

    expect(eventPayloads([{ programId: stranger, data }])).toEqual([]);
  });

  it('drops an inner instruction that does not carry the self-CPI tag', async () => {
    const { data } = await selfCpiData();
    const untagged = data.slice();
    untagged[0] = untagged[0]! ^ 0xff;

    expect(eventPayloads([{ programId: R8_STOCHASTIC_PROGRAM_ADDRESS, data: untagged }])).toEqual([]);
  });
});
