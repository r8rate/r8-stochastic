import { type Address, address } from '@solana/kit';

/**
 * The program id of the `--features devnet` build (ADR-0008). On devnet pass it
 * as `programAddress` to every generated builder, PDA finder and
 * `eventPayloads`. The generated `R8_STOCHASTIC_PROGRAM_ADDRESS` is the default
 * build's id, the mainnet arm.
 */
export const R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS = address(
  'GLEn8B6uvXEZ7bbY2qARSDafjmqD52SJVUNy3BvPaJjt',
) as Address<'GLEn8B6uvXEZ7bbY2qARSDafjmqD52SJVUNy3BvPaJjt'>;
