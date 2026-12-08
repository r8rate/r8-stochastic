<div align="center">

<img src="docs/assets/banner.png" alt="r8[rate]: Predict Rating And Earn" width="100%">

<h3>Self-Resolving Prediction Markets On People And AI</h3>

<a href="#how-it-works"><img src="docs/assets/btn-how.png" alt="How it works" height="44"></a>
<a href="docs/SECURITY.md"><img src="docs/assets/btn-security.png" alt="Security" height="44"></a>
<a href="docs/adr/README.md"><img src="docs/assets/btn-adr.png" alt="Decisions" height="44"></a>
<a href="#quick-start"><img src="docs/assets/btn-build.png" alt="Build and test" height="44"></a>

<br><br>

[![Solana devnet](https://img.shields.io/badge/Solana-devnet-3EE08D?style=flat-square&logo=solana&logoColor=white&labelColor=0C2528)](https://explorer.solana.com/address/GLEn8B6uvXEZ7bbY2qARSDafjmqD52SJVUNy3BvPaJjt?cluster=devnet)
[![Program v0.1.2](https://img.shields.io/badge/program-v0.1.2-A9F576?style=flat-square&labelColor=0C2528)](#deployments)
[![Anchor 1.1.2](https://img.shields.io/badge/Anchor-1.1.2-1C3F43?style=flat-square&labelColor=0C2528)](https://www.anchor-lang.com/)
[![Rust 1.93](https://img.shields.io/badge/Rust-1.93-1C3F43?style=flat-square&logo=rust&logoColor=white&labelColor=0C2528)](rust-toolchain.toml)
[![SBPF v3](https://img.shields.io/badge/SBPF-v3-1C3F43?style=flat-square&labelColor=0C2528)](docs/agents/build-and-test.md)
[![Tests 146](https://img.shields.io/badge/tests-146-1C3F43?style=flat-square&labelColor=0C2528)](#security)

</div>

<br>

**A rating is the market's opinion of a person, a project or an AI model.
Nobody can check it from outside, so no oracle can settle it.**

Prediction markets need an event and a judge. Most questions worth asking have
neither: *is this founder trustworthy? is this model getting better?* A market
that waits for a resolution that never comes pays nobody.

r8-stochastic pays **along the way**. Each market has a rating with no bounds.
You buy **UP** if you think it goes higher, **DOWN** if lower. Every 10 seconds
the rating takes a step toward the side the money backs, and a provably fair
draw with a 1-in-8 chance pays part of the pool to every holder by their
shares and odds. No oracle, no end date to wait for: the crowd's money is the
signal, and randomness is the clock.

<img src="docs/assets/screenshot.png" alt="The r8-stochastic trader page: a hero card 'Predict rating and earn' with a person's rating of −16.8, UP 55% / DOWN 45%, and rows of rating cards for crypto people, AI people and AI models, each with UP and DOWN buttons. A side panel takes a stake in USDC." width="100%">

This repository is the **Solana program** that holds the money. The markets
themselves run on the r8-stochastic server; the program keeps every dollar in
one Vault and pays out only against a balance root that the server publishes
and that anyone can verify a withdrawal against.

## How it works

<img src="docs/assets/how-it-works.gif" alt="Three steps, animated. 1 Predict rating: pick who will move, predict where. 2 Choose a side: UP if higher, DOWN if lower. 3 Get payout: right call, you get paid." width="100%">

1. **Predict rating.** Pick a rating card: a person, a project or an AI model.
   Its rating has no bounds and moves only with the money traders put behind
   each side.
2. **Choose a side.** Buy UP if you think the rating goes higher, DOWN if
   lower. You pay in USDC (or any listed mint) deposited to the program's
   Vault. Your order waits for the next tick, then clears with every other
   order of that tick.
3. **Get payout.** Stochastic settlements pay every holder while the market runs,
   by shares times the odds of their side, so the side that called it right
   gets more. A closure pays out the whole pool. You can also sell at any tick,
   and withdraw with a Merkle proof that pays only your own token account.

## The mechanism

<img src="docs/assets/market-example.gif" alt="A market on Sam Altman, animated. You buy UP at 0.23 while the rating is −14.46. As UP buys outweigh DOWN buys, the rating climbs to +38.47 and UP odds rise to 0.81. The market closes: one UP share pays $0.81, one DOWN share $0.19, and your $100 on UP is paid $352." width="100%">

- **LS-LMSR market maker.** The price of a side is the derivative of a
  liquidity-sensitive LMSR cost function, so depth grows with the money in the
  market. Normalised odds `o_UP + o_DOWN = 1` are what the cards show.
- **Batches, not a race.** Orders wait in escrow for the tick. Sells clear
  together, then buys clear together, split between the two sides by Shapley
  value, so the order inside a batch changes no result.
- **A rating that moves only by money.** Every tick with fees steps the rating
  by `(2T − 1) · min(F/2V₀, 1/50)`: `F` is the tick's fees, `T` the 30-tick
  TWAP of UP odds, damped while the pool is thin. Moving the rating costs fees,
  and the side with the money behind it pulls the rating its way.
- **Stochastic settlement.** On a funded tick, a 1-in-8 draw shrinks every lot
  by at most 2 % and pays the released cash to every open lot by its shares
  times the odds of its side. It is funded by at most half of that tick's fees:
  a quiet tick pays nothing.

<img src="docs/assets/ticks-closure.gif" alt="Ticks and market resolution, animated. A tick with no buys runs no check. Every tick with buys runs a stochastic close check, and bigger buys give a higher chance to close. When the check hits, the market closes and the pool goes to the holders." width="100%">

- **Closure drawn on fees.** Only a tick with buys can close a market, with
  chance `min(1/20, ¾ · F/P)`. Closure pays the whole pool to every lot by
  shares × odds, with no fee, and freezes the rating. Because `¾ + 1/20 < 1`,
  buying just to force a close loses money on average; a quiet market never
  closes.
- **Draws nobody can time.** The server rolls each draw from the system
  CSPRNG inside the tick, after the orders are in. The reference engine
  already makes draws verifiable: each roll is `HMAC-SHA256(seed, market |
  tick | kind | counter)`, rejection-sampled to an exactly uniform number,
  with only `SHA-256(seed)` public until the reveal. Next step: the drand
  beacon, so that nobody, the operator included, knows a roll in advance.
- **Exact money.** Money in integer atoms of 10⁻¹², shares as exact rationals,
  odds and draws in fixed point; the ledger checks on every tick that free +
  reserved + pool + fees = deposits − withdrawals.
- **Fees.** 2 % on a buy. A sell costs 4 % one tick after the buy, falling to
  zero after 40 ticks, so quick flips pay and patient holders do not.

<img src="docs/assets/tick.png" alt="One tick, every 10 seconds: orders are collected; a close draw runs only on a tick with buys, p = min(1/20, ¾·F/P); a settlement draw fires with chance 1/8; sells then buys clear on LS-LMSR and the rating takes one step. Below: the settlement pays by shares × odds; the rating steps ΔR = I·min(F/2V₀, 1/50) with I = 2T−1; draws come from a CSPRNG, with drand next." width="100%">

## Research

The mechanism grew out of the research on markets that pay without an
oracle. These papers are its foundation:

- Srinivasan, Karger, Chen. [*Self-Resolving Prediction Markets for
  Unverifiable Outcomes*](https://arxiv.org/abs/2306.04305). arXiv, 2023.
  Markets for questions nobody can check, closed at a random moment.
- Hossain, Andrade, Zang, Chen. [*Evidence
  Markets*](https://arxiv.org/abs/2606.07434). arXiv, 2026. An LMSR market
  that settles itself from the evidence traders bring.
- Chen, Liu, Wang. [*Randomized Wagering
  Mechanisms*](https://arxiv.org/abs/1809.04136). AAAI, 2019. Randomness
  as the tool that lets a self-financed market pay honest forecasters.
- Chen, Kash, Ruberry, Shnayder. [*Decision Markets With Good
  Incentives*](https://www.microsoft.com/en-us/research/wp-content/uploads/2016/02/wine11-decision-markets.pdf).
  WINE, 2011. When a market's prices give traders a reason to be honest.
- Chen, Kash. [*Information Elicitation for Decision
  Making*](https://bpb-us-e1.wpmucdn.com/sites.harvard.edu/dist/b/845/files/2025/01/decisionrules.pdf).
  AAMAS, 2011. The groundwork for the paper above.

## Architecture

<img src="docs/assets/arch.png" alt="Architecture: the web client and wallet talk to the server (api, worker running ticks on LS-LMSR, the ledger that is the only source of the root, and a signer that holds every server key). The server publishes the root to the Solana program r8_stochastic (Anchor 1.1.2, SBPF v3; Vault, Config, Listing; 9 instructions) and indexes its events." width="100%">

**Math off-chain, money on-chain.** LS-LMSR needs `exp` and `ln` on every
order and a transaction per tick, which a Solana program cannot afford
(ADR-0001, *Rejected*). So the server runs every market, and the program does
the one thing that must be trustworthy: hold the money and pay each receiver
exactly what the published root says, once.

### The service

<img src="docs/assets/server.png" alt="How the service runs. Browser: the web app and the wallet, which signs deposits and claims. Server: api, the only public part; signer on the private network, the only process with keys, which publishes the root; worker, which runs the ticks and reads the program's events; a database with the ledger. Solana: the r8_stochastic program. Services: Privy for sign-in, Jupiter for rates." width="100%">

- **api** is the only public part: the page, sign-in and orders.
- **worker** runs the ticks of every market and reads the program's events
  into the ledger.
- **signer** is a separate service on the private network and the only one
  with keys. It rebuilds the balance root from the ledger and publishes it.

No part of the server holds a key that holds money: the treasury key stays
with the owner.

### The balance root

<img src="docs/assets/root.png" alt="A sha256 Merkle tree: leaves of receiver, mint, balance, released; inner nodes sha256(0x01 ‖ min ‖ max); a 32-byte root on chain. The operator publishes the root every period. Under a live root anyone sends a withdrawal that pays released − paid. Under a root older than 7 days, it pays balance + released − paid." width="100%">

- **One tree for every mint.** Leaf: `sha256(0x00 ‖ receiver ‖ mint ‖
  balance ‖ released)`. Inner node: `sha256(0x01 ‖ min ‖ max)`, sorted
  pairs, so a proof carries no index. The domain bytes stop an inner node
  from passing as a leaf.
- **Paid once.** A `PaidRecord` per receiver and mint keeps what was already
  paid; a replayed proof pays zero.
- **The exit without the server.** If no root arrives for 7 days, the last
  root becomes final: no new root is accepted, a pause cannot stop it, and a
  withdrawal pays the whole leaf, `balance + released`.

<details>
<summary><b>All 9 instructions, by role</b></summary>

| Role | Instructions |
| --- | --- |
| **Anyone** | [`deposit`](programs/r8-stochastic/src/instructions/deposit.rs) · [`withdraw`](programs/r8-stochastic/src/instructions/withdraw.rs) (pays only the receiver's token account) |
| **Operator** (the server) | [`publish_root`](programs/r8-stochastic/src/instructions/publish_root.rs) |
| **Protocol authority** (Squads) | [`add_listing`](programs/r8-stochastic/src/instructions/add_listing.rs) · [`set_listing`](programs/r8-stochastic/src/instructions/set_listing.rs) · [`set_paused`](programs/r8-stochastic/src/instructions/set_paused.rs) · [`set_protocol_authority`](programs/r8-stochastic/src/instructions/set_protocol_authority.rs) · [`set_operator`](programs/r8-stochastic/src/instructions/set_operator.rs) |
| **Upgrade authority**, once | [`initialize_config`](programs/r8-stochastic/src/instructions/initialize_config.rs) |

Accounts: `Config` (the two roles, the pause, the root and its time), one
`Listing` and one Vault per mint, one `PaidRecord` per receiver and mint.
Every event is emitted through `emit_cpi!`.

</details>

<details>
<summary><b>Stack</b></summary>

| Layer | Tools |
| --- | --- |
| On-chain | Rust, Anchor 1.1.2, SPL Token and Token-2022, SBPF v3, event-CPI |
| Client SDK | TypeScript, `@solana/kit`, Codama, `@noble/hashes` |
| Server | Node, TypeScript, Hono, oRPC + OpenAPI |
| Web | React, Vite, TanStack Router, lightweight-charts |
| Wallets | Privy embedded wallets, or your own |
| Tests | LiteSVM (Rust and TypeScript), cargo-nextest, Vitest, cargo-deny, clippy |

</details>

## Security

<img src="docs/assets/numbers.png" alt="146 tests in four suites, 9 on-chain instructions, 7 safety properties, a 7-day server-free exit." width="100%">

<table>
<tr>
<td width="50%" valign="top">

**One destination**<br>
`withdraw` takes no destination. Money leaves the Vault only to the
receiver's own associated token account, in the leaf's mint.

</td>
<td width="50%" valign="top">

**Two keys, two jobs**<br>
The operator only publishes roots. The protocol authority lists mints and
pauses. Neither key stands in for the other.

</td>
</tr>
<tr>
<td width="50%" valign="top">

**Hostile mints refused**<br>
A mint that could stop the Vault paying is refused at listing:
NonTransferable, a transfer hook, a frozen default state, a paused config.

</td>
<td width="50%" valign="top">

**Deterministic releases**<br>
`solana-verify` builds SBPF v3 in a pinned image. The release checks the
program ID, `security.txt`, the architecture and the binary hash.

</td>
</tr>
</table>

The seven properties every build must hold, each with its hostile tests in
`tests-svm/`, are in [`docs/SECURITY.md`](docs/SECURITY.md).

> [!IMPORTANT]
> **The trust model, stated plainly.** Until a zero-knowledge proof of the
> ledger exists, the operator key is custody of the Vault: a forged root
> would pay out. The 7-day stale root is the exit if the server stops, but it
> does not cover money still in an open market. A Groth16 proof, an outflow
> limit and an exit the operator cannot refuse are designed to be added by
> upgrade (ADR-0001).

Report a vulnerability to [security@r8rate.com](mailto:security@r8rate.com).
The same contact is embedded in the binary as `security.txt`.

## Roadmap

- **Zero-knowledge proofs.** Today the program trusts the operator's root.
  Next, every root comes with a proof that it follows from the trades, so the
  program checks the math itself and no key can forge a balance.
- **Public randomness.** Draws move to a committed seed and then to the drand
  beacon, so anyone can check every roll and nobody can know one in advance.
- **An exit nobody can block**, and a limit on how fast money can leave the
  Vault.

## FAQ

<details>
<summary><b>If no oracle decides, who is right?</b></summary>

The money. The rating moves only with money: each tick with fees steps it
toward the side the time-weighted odds favour. To move a rating you must buy
a side and pay fees, and that cash stays in the pool for the holders.

</details>

<details>
<summary><b>Why random payouts?</b></summary>

A market with no end date needs a reason to hold a position today. A random
settlement pays holders long before any closure, and no one can time it: the
draw happens inside the tick, after orders are in, from a seed committed in
advance.

</details>

<details>
<summary><b>Why is the market maker not on-chain?</b></summary>

LS-LMSR needs `exp` and `ln` on every order and runs a batch every 10 s. On
chain that is integer transcendentals and a transaction per tick per market.
The program keeps what needs a chain: custody, and a payout rule anyone can
check.

</details>

<details>
<summary><b>What if the server disappears?</b></summary>

Seven days after the last root, that root becomes final. Every receiver can
then withdraw their whole leaf, balance included, with a proof anyone can
build from the published tree. A pause does not stop it.

</details>

## Quick start

Requirements: Rust 1.93 (pinned in `rust-toolchain.toml`), Anchor CLI 1.1.2,
Solana CLI 4.3.0, Node.js ≥ 23, [`cargo-nextest`](https://nexte.st/),
`cargo-deny`, `jq`.

```bash
npm ci
scripts/build-program.sh   # SBPF v3 program + IDL (devnet: --devnet)
npm test                   # SDK: balance tree, client
cargo test --workspace     # program unit tests
cargo nextest run --manifest-path tests-svm/Cargo.toml --no-fail-fast   # LiteSVM instruction layer, hostile tests
npm run test:program       # the generated client against the built program
```

`anchor build` is not the build: it produces SBPF v0, which devnet no longer
deploys. `tests-svm` is outside the Cargo workspace on purpose: run it with
`--manifest-path`. Detail: [`docs/agents/build-and-test.md`](docs/agents/build-and-test.md).

<details>
<summary><b>Repository layout</b></summary>

```text
programs/
  r8-stochastic/   Anchor program: Config, Listing, Vault, roots, withdrawals
sdk/               TypeScript client (@solana/kit, Codama) and the balance tree
tests/             the client against the built program (Vitest + LiteSVM)
tests-svm/         instruction-layer and hostile tests (Rust + LiteSVM)
docs/
  SECURITY.md      the threat list: held, accepted, open
  adr/             architecture decision records
  agents/          build, test and verification rules
GLOSSARY.md        the domain terms
```

</details>

### Deployments

| Cluster | Program ID |
| --- | --- |
| Devnet | [`GLEn8B6uvXEZ7bbY2qARSDafjmqD52SJVUNy3BvPaJjt`](https://explorer.solana.com/address/GLEn8B6uvXEZ7bbY2qARSDafjmqD52SJVUNy3BvPaJjt?cluster=devnet) |
| Mainnet | `9QgzNNyDtxtjdB526LPimHFyzHbHA495wwR4h1K2nSN7` (reserved, not deployed) |

<br>

<div align="center">
<img src="docs/assets/r8-icon.png" alt="r8" width="64" height="64">
<br>
<sub>Built on Solana · <a href="https://r8rate.dev">r8rate.dev</a> · <a href="https://x.com/r8rate">@r8rate</a></sub>
</div>
