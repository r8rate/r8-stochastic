# r8-stochastic contracts

The smart contract of r8-stochastic. This file is the glossary and nothing else.

**The domain terms belong to the server.** Table, round, tick, request, stake,
payout, platform, fee, parent market and the rest are defined in the
`GLOSSARY.md` at the root of the server repository, and keep that meaning
here. This file defines only what the server's glossary does not. A term
defined in both places is a bug: delete it here.

Each entry is a bold term, a one- or two-sentence definition, and an optional
`_Avoid_:` line of words not to use for it. A domain concept with no term in
either glossary is a gap: say so.

## Language

**Smart contract**:
The on-chain code of this repository. Solana's own word for it, program,
stays in tool names, paths and API names only.
_Avoid_: contract (on the server, the list of operations it offers the
browser), program (in prose)

**Vault**:
The money the smart contract holds on Solana for receivers, in each listed
mint. Deposits go into it and withdrawals come out of it.
_Avoid_: pool (the money of one round, on the server), quote vault (the token
account of an r8-contracts market), treasury, escrow

**Listing**:
The protocol authority's admission of one mint to the Vault. It can close to
deposits, never to withdrawals.
_Avoid_: quote listing (an r8-contracts market's quote mint), whitelist, market

**Operator**:
The server acting on-chain: the key that publishes balance roots.
_Avoid_: admin, authority, server (the off-chain process), platform (R8 as a
business, on the server)

**Protocol authority**:
The multisig that lists mints, names the operator, pauses the smart contract
and upgrades it. It publishes no balance root (ADR-0009).
_Avoid_: administrator (staff roles on the server are Moderator and Manager),
admin, authority (the upgrade authority, `event_authority`, a mint's
authorities), owner, guardian

**Balance root**:
The operator's statement of what the Vault owes every receiver, published as
one value. A receiver is paid by proving their own entry in it.
_Avoid_: state root, payout root, snapshot

**Stale root**:
A balance root older than one week. Under it a withdrawal pays the balance as
well as what is released, and no new balance root is accepted.
_Avoid_: exit mode (an exit is a player leaving a position, on the server),
escape hatch, freeze

**Balance**:
A receiver's money in the Vault that is still in play: it cannot be
withdrawn while the server runs.
_Avoid_: deposit (the act of paying in), credits

**Released**:
A receiver's money the server took out of play. Released money is what a
withdrawal pays.
_Avoid_: unlocked, claimable, pending

**Paid record**:
What the Vault has paid one receiver in one mint, in total, kept on chain. A
withdrawal pays the released total less it (ADR-0005).
_Avoid_: claim record, nullifier, receipt

**Receiver**:
The wallet an entry of a balance root belongs to: a deposit credits it and a
withdrawal pays it (ADR-0007).
_Avoid_: player (on the server, a person at the bench, with no wallet), trader,
user, recipient, beneficiary

## In Russian

| Term           | Write            | Avoid                            |
| -------------- | ---------------- | -------------------------------- |
| Smart contract | смарт-контракт   | «контракт», «программа» в тексте |
| Vault          | Vault as is      | «хранилище», «казна», «пул»      |
| Listing        | листинг          | «вайтлист», «маркет»             |
| Operator       | оператор         | «админ», «сервер»                |
| Protocol authority | мультисиг протокола | «администратор», «админ», «страж» |
| Balance root   | корень балансов  | «стейт-рут», «снапшот»           |
| Stale root     | просроченный корень | «режим выхода», «заморозка»   |
| Balance        | баланс           | «кредиты»                        |
| Released       | выпущено         | «разблокировано»                 |
| Receiver       | получатель       | «игрок» в коде смарт-контракта   |
