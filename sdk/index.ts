/**
 * The r8-stochastic client: the Codama-generated client, plus the one thing an IDL
 * cannot describe — the `emit_cpi!` transport (`eventCpi.ts`).
 *
 * Everything under `generated/` is generator output (`npm run sdk:generate`,
 * `npm run sdk:client`) and is never hand-edited. Hand-written modules sit
 * beside it and are re-exported here.
 *
 * The devnet program id (`programAddresses.ts`) is exported beside the
 * generated default (the mainnet arm's).
 *
 * The balance-tree builder (`balanceTree.ts`) is re-exported and browser-safe
 * (pure-JS SHA-256).
 *
 * The program behind this client is the smart contract's first slice:
 * initialisation, listings, deposits and the protocol authority's controls.
 */

export * from './balanceTree.ts';
export * from './eventCpi.ts';
export * from './generated/client/index.ts';
export * from './programAddresses.ts';
