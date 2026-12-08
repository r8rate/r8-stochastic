//! The Rust LiteSVM harness.
//!
//! **Why this crate exists beside the TS suite.** Measured in r8-contracts: the
//! npm `litesvm` binding aborts the whole Node process with a bare
//! `std::bad_alloc` under some Node ABIs. The Rust crate has no napi layer, so
//! volume work — replays, batteries, hostile matrices — belongs here, and the
//! TS side keeps to SDK-facing acceptance.
//!
//! Five modules: [`client`] knows the program (addresses, instruction data,
//! decoders, token fixtures), [`harness`] knows the machine (the SVM, funded
//! keypairs, transactions, accounts, the clock), [`perturb`] turns a valid
//! instruction into a doomed one, [`tree`] builds balance roots and proofs, and
//! [`world`] is the initialised rig most cases start from.
//!
//! **Run it with `cargo nextest run --manifest-path tests-svm/Cargo.toml`.**
//! This crate is deliberately NOT a workspace member: cargo unifies one version
//! per semver range across everything it resolves together, so a member can
//! move a version inside the PROGRAM's tree even when nothing depends on it.
//! The root `Cargo.toml` carries the measurement.
//!
//! **No number in here is retyped from the program.** Seeds, account layouts,
//! error codes and account orders all arrive as `r8_stochastic` items.

// `litesvm`'s `FailedTransactionMetadata` is 208 bytes and is the Err half of
// every transaction this harness sends. Boxing it to satisfy the lint would put
// a deref in front of `.err` and `.meta.logs` at every case that reads them,
// which is the only thing those cases do with it.
#![allow(clippy::result_large_err)]

pub mod client;
pub mod harness;
pub mod perturb;
pub mod tree;
pub mod world;
