# Balance-root golden vectors

`balance-root.json` holds the golden vectors of ADR-0003: leaves, proofs and roots, computed by `gen.py` with Python's `hashlib`, an implementation independent of the program and the SDK. `tests-svm/tests/balance_root.rs` and `sdk/tests/balanceTree.test.ts` check against it; the program crate does not read it.
To regenerate, run `python3 -I gen.py`. It writes to `/tmp/r8vec/balance-root-vectors.json`, not here; `gen.py` is kept exactly as it was run, so copy its output over `balance-root.json`.
