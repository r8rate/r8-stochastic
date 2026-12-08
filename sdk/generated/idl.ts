/**
 * GENERATED — do not edit. Run `npm run sdk:generate`.
 *
 * the Anchor IDL of the program, as a runtime value, embedded so the SDK reads no file at import time.
 * Source: `target/idl/r8_stochastic.json`.
 */
export default {
  "address": "9QgzNNyDtxtjdB526LPimHFyzHbHA495wwR4h1K2nSN7",
  "metadata": {
    "name": "r8_stochastic",
    "version": "0.1.0",
    "spec": "0.1.0",
    "description": "R8 Stochastic: the Vault that holds receivers' money and pays against the operator's balance root"
  },
  "instructions": [
    {
      "name": "add_listing",
      "docs": [
        "Lists a mint: creates its `Listing` at `[\"listing\", mint]`, open to",
        "deposits, and its Vault token account at `[\"vault\", mint]` under the",
        "mint's own token program, owned by the `Config` PDA. A classic mint is",
        "admitted; a Token-2022 mint by r8-contracts' rules (ADR-0002 §1). Not",
        "stopped by the pause. A second listing of the same mint fails because",
        "the account exists.",
        "",
        "Signers: `protocol_authority`, and `payer` (rent).",
        "",
        "No arguments.",
        "",
        "Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`,",
        "`MintNotAMint`, `MintExtensionRefused`. Emits `ListingAdded`."
      ],
      "discriminator": [
        165,
        124,
        143,
        190,
        249,
        53,
        128,
        195
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The `Config` account, read-only: the PDA `[\"config\"]`."
          ],
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "protocol_authority",
          "docs": [
            "The protocol authority. Must equal `config.protocol_authority`",
            "(`NotProtocolAuthority`)."
          ],
          "signer": true
        },
        {
          "name": "payer",
          "docs": [
            "Pays the rent of `listing` and `vault`."
          ],
          "writable": true,
          "signer": true
        },
        {
          "name": "mint",
          "docs": [
            "The mint to list, owned by `token_program`. The program checks a",
            "Token-2022 mint's extensions (`MintNotAMint`, `MintExtensionRefused`)."
          ]
        },
        {
          "name": "listing",
          "docs": [
            "The new listing, at the PDA `[\"listing\", mint]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  105,
                  115,
                  116,
                  105,
                  110,
                  103
                ]
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "vault",
          "docs": [
            "The mint's Vault token account, at the PDA `[\"vault\", mint]`, with the",
            "`Config` PDA as its token authority. Anchor sizes it for the account",
            "extensions the mint requires."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "token_program",
          "docs": [
            "The mint's owner: classic SPL Token or Token-2022."
          ]
        },
        {
          "name": "system_program",
          "docs": [
            "The system program."
          ],
          "address": "11111111111111111111111111111111"
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": []
    },
    {
      "name": "deposit",
      "docs": [
        "Moves `amount` from the depositor's token account into the mint's",
        "Vault for `receiver`, with `transfer_checked`. The receiver is credited",
        "with what the Vault received — its balance after less its balance",
        "before — so a transfer fee falls on the receiver (ADR-0001 §7). Refused",
        "while paused, while the listing is closed, and under a stale root",
        "(ADR-0002 §5).",
        "",
        "Signers: `depositor`, anyone.",
        "",
        "Arguments: `receiver` — whom the deposit is for; `amount` — what leaves",
        "the depositor's account.",
        "",
        "Errors, in this order: `RemainingAccountsNotEmpty`, `ZeroAmount`,",
        "`Paused`, `DepositsClosed`, `RootStale`, then `NothingReceived`.",
        "Emits `Deposited`."
      ],
      "discriminator": [
        242,
        35,
        198,
        137,
        82,
        225,
        242,
        182
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The `Config` account, read-only: the PDA `[\"config\"]`."
          ],
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "listing",
          "docs": [
            "The mint's listing, at the PDA `[\"listing\", mint]`."
          ],
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  105,
                  115,
                  116,
                  105,
                  110,
                  103
                ]
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "mint",
          "docs": [
            "The listed mint."
          ]
        },
        {
          "name": "vault",
          "docs": [
            "The mint's Vault token account, at the PDA `[\"vault\", mint]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "depositor",
          "docs": [
            "Signs the transfer out of `source`. Anyone."
          ],
          "signer": true
        },
        {
          "name": "source",
          "docs": [
            "The depositor's token account the deposit leaves from."
          ],
          "writable": true
        },
        {
          "name": "token_program",
          "docs": [
            "The listing's token program."
          ]
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": [
        {
          "name": "receiver",
          "type": "pubkey"
        },
        {
          "name": "amount",
          "type": "u64"
        }
      ]
    },
    {
      "name": "initialize_config",
      "docs": [
        "Creates the one `Config` account, at the PDA `[\"config\"]`: the",
        "protocol authority and the operator as given, not paused, a zero root, and",
        "`root_published_at` set to now, so the week of ADR-0001 §6 runs from",
        "initialisation until the first root. Runs once: a second call fails",
        "because the account exists.",
        "",
        "Signers: `upgrade_authority`, which must be the upgrade authority in",
        "this program's `ProgramData` (ADR-0002 §3), and `payer` (rent).",
        "",
        "Arguments: `protocol_authority`, `operator` — the two roles.",
        "",
        "Errors: `RemainingAccountsNotEmpty`, `NotUpgradeAuthority`, `ZeroKey`.",
        "Emits `ConfigInitialized`."
      ],
      "discriminator": [
        208,
        127,
        21,
        1,
        194,
        190,
        196,
        70
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The new `Config` account, at the PDA `[\"config\"]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "program_data",
          "docs": [
            "This program's `ProgramData` account: the PDA of the program id under",
            "the BPF Loader Upgradeable program."
          ],
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  124,
                  239,
                  17,
                  225,
                  254,
                  163,
                  112,
                  153,
                  15,
                  21,
                  155,
                  247,
                  179,
                  39,
                  176,
                  27,
                  29,
                  210,
                  112,
                  183,
                  109,
                  196,
                  33,
                  205,
                  62,
                  82,
                  32,
                  24,
                  180,
                  53,
                  55,
                  164
                ]
              }
            ],
            "program": {
              "kind": "const",
              "value": [
                2,
                168,
                246,
                145,
                78,
                136,
                161,
                176,
                226,
                16,
                21,
                62,
                247,
                99,
                174,
                43,
                0,
                194,
                185,
                61,
                22,
                193,
                36,
                210,
                192,
                83,
                122,
                16,
                4,
                128,
                0,
                0
              ]
            }
          }
        },
        {
          "name": "upgrade_authority",
          "docs": [
            "The program's upgrade authority. Must equal the upgrade authority in",
            "`program_data` (`NotUpgradeAuthority`)."
          ],
          "signer": true
        },
        {
          "name": "payer",
          "docs": [
            "Pays the rent of `config`."
          ],
          "writable": true,
          "signer": true
        },
        {
          "name": "system_program",
          "docs": [
            "The system program."
          ],
          "address": "11111111111111111111111111111111"
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": [
        {
          "name": "protocol_authority",
          "type": "pubkey"
        },
        {
          "name": "operator",
          "type": "pubkey"
        }
      ]
    },
    {
      "name": "publish_root",
      "docs": [
        "Publishes a balance root: replaces `config.root` and sets",
        "`root_published_at` to now, restarting the week of ADR-0001 §6. The",
        "same root again is allowed and moves the time (ADR-0004 §3). Not",
        "stopped by the pause (ADR-0002 §2).",
        "",
        "Signers: `operator`.",
        "",
        "Arguments: `root` — the 32-byte root (ADR-0003).",
        "",
        "Errors, in this order: `RemainingAccountsNotEmpty`, `NotOperator`,",
        "`ZeroRoot`, `RootStale` (the current root is stale). Emits",
        "`RootPublished`."
      ],
      "discriminator": [
        50,
        189,
        35,
        212,
        180,
        100,
        87,
        25
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The `Config` account: the PDA `[\"config\"]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "operator",
          "docs": [
            "The operator. Must equal `config.operator` (`NotOperator`)."
          ],
          "signer": true
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": [
        {
          "name": "root",
          "type": {
            "array": [
              "u8",
              32
            ]
          }
        }
      ]
    },
    {
      "name": "set_listing",
      "docs": [
        "Opens or closes a listing to deposits; a closed listing can reopen.",
        "Withdrawals are never closed. Not stopped by the pause.",
        "",
        "Signers: `protocol_authority`.",
        "",
        "Arguments: `deposits_open`.",
        "",
        "Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`. Emits",
        "`ListingSet`."
      ],
      "discriminator": [
        61,
        63,
        131,
        242,
        184,
        230,
        149,
        123
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The `Config` account, read-only: the PDA `[\"config\"]`."
          ],
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "protocol_authority",
          "docs": [
            "The protocol authority. Must equal `config.protocol_authority`",
            "(`NotProtocolAuthority`)."
          ],
          "signer": true
        },
        {
          "name": "listing",
          "docs": [
            "The listing, at the PDA `[\"listing\", listing.mint]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  105,
                  115,
                  116,
                  105,
                  110,
                  103
                ]
              },
              {
                "kind": "account",
                "path": "listing.mint",
                "account": "Listing"
              }
            ]
          }
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": [
        {
          "name": "deposits_open",
          "type": "bool"
        }
      ]
    },
    {
      "name": "set_operator",
      "docs": [
        "Replaces the operator, in one step (ADR-0001 §9).",
        "",
        "Signers: `protocol_authority`.",
        "",
        "Arguments: `operator` — the new operator.",
        "",
        "Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`, `ZeroKey`.",
        "Emits `OperatorSet`."
      ],
      "discriminator": [
        238,
        153,
        101,
        169,
        243,
        131,
        36,
        1
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The `Config` account: the PDA `[\"config\"]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "protocol_authority",
          "docs": [
            "The protocol authority. Must equal `config.protocol_authority`",
            "(`NotProtocolAuthority`)."
          ],
          "signer": true
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": [
        {
          "name": "operator",
          "type": "pubkey"
        }
      ]
    },
    {
      "name": "set_paused",
      "docs": [
        "Sets the pause. Idempotent. A pause stops deposits, and nothing the",
        "protocol authority does (ADR-0002 §2).",
        "",
        "Signers: `protocol_authority`.",
        "",
        "Arguments: `paused`.",
        "",
        "Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`. Emits",
        "`PausedSet`."
      ],
      "discriminator": [
        91,
        60,
        125,
        192,
        176,
        225,
        166,
        218
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The `Config` account: the PDA `[\"config\"]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "protocol_authority",
          "docs": [
            "The protocol authority. Must equal `config.protocol_authority`",
            "(`NotProtocolAuthority`)."
          ],
          "signer": true
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": [
        {
          "name": "paused",
          "type": "bool"
        }
      ]
    },
    {
      "name": "set_protocol_authority",
      "docs": [
        "Replaces the protocol authority, in one step (ADR-0001 §9).",
        "",
        "Signers: `protocol_authority`, the sitting one.",
        "",
        "Arguments: `protocol_authority` — the successor.",
        "",
        "Errors: `RemainingAccountsNotEmpty`, `NotProtocolAuthority`, `ZeroKey`.",
        "Emits `ProtocolAuthoritySet`."
      ],
      "discriminator": [
        96,
        162,
        46,
        152,
        72,
        147,
        175,
        176
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The `Config` account: the PDA `[\"config\"]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "protocol_authority",
          "docs": [
            "The sitting protocol authority. Must equal `config.protocol_authority`",
            "(`NotProtocolAuthority`)."
          ],
          "signer": true
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": [
        {
          "name": "protocol_authority",
          "type": "pubkey"
        }
      ]
    },
    {
      "name": "withdraw",
      "docs": [
        "Pays a receiver's entry: proves `(receiver, mint, balance, released)`",
        "against the current root, then moves `released − paid` from the mint's",
        "Vault to the receiver's associated token account in that mint, and sets",
        "the paid record to `released`. Under a stale root the total is",
        "`released + balance` in place of `released` (ADR-0006). The token",
        "account and the paid record at `[\"paid\", receiver, mint]` are created if",
        "missing, the sender paying the rent. Stopped by the pause under a live",
        "root only (ADR-0002 §2). A mint never listed fails on its missing",
        "`Listing` (ADR-0005).",
        "",
        "Signers: `sender`, anyone.",
        "",
        "Arguments: `balance`, `released` — the entry's amounts; `proof` — its",
        "siblings (ADR-0003 §3); `expected_root` — the root the proof was built",
        "against.",
        "",
        "Errors, in this order: `RemainingAccountsNotEmpty`, `RootReplaced`,",
        "`InvalidProof`, `Paused`, `PayoutOverflow`, `ReleasedBelowPaid`, then",
        "`NothingToWithdraw`. Emits `Withdrawn`."
      ],
      "discriminator": [
        183,
        18,
        70,
        156,
        148,
        109,
        161,
        34
      ],
      "accounts": [
        {
          "name": "config",
          "docs": [
            "The `Config` account, read-only: the PDA `[\"config\"]`."
          ],
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "listing",
          "docs": [
            "The mint's listing, at the PDA `[\"listing\", mint]`. A mint never",
            "listed fails here, before anything reads the Vault (ADR-0005 §5)."
          ],
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  105,
                  115,
                  116,
                  105,
                  110,
                  103
                ]
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "mint",
          "docs": [
            "The entry's mint."
          ]
        },
        {
          "name": "vault",
          "docs": [
            "The mint's Vault token account, at the PDA `[\"vault\", mint]`."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "receiver",
          "docs": [
            "The entry's receiver: any wallet."
          ]
        },
        {
          "name": "receiver_token_account",
          "docs": [
            "The receiver's associated token account in `mint`, under the listing's",
            "token program; created if missing. No other destination is accepted",
            "(ADR-0005 §3)."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "account",
                "path": "receiver"
              },
              {
                "kind": "account",
                "path": "token_program"
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ],
            "program": {
              "kind": "const",
              "value": [
                140,
                151,
                37,
                143,
                78,
                36,
                137,
                241,
                187,
                61,
                16,
                41,
                20,
                142,
                13,
                131,
                11,
                90,
                19,
                153,
                218,
                255,
                16,
                132,
                4,
                142,
                123,
                216,
                219,
                233,
                248,
                89
              ]
            }
          }
        },
        {
          "name": "paid_record",
          "docs": [
            "What the Vault has paid the receiver in `mint`, at the PDA",
            "`[\"paid\", receiver, mint]`; created if missing, never closed",
            "(ADR-0005 §2)."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  97,
                  105,
                  100
                ]
              },
              {
                "kind": "account",
                "path": "receiver"
              },
              {
                "kind": "account",
                "path": "mint"
              }
            ]
          }
        },
        {
          "name": "sender",
          "docs": [
            "Sends the entry and pays the rent of what is created. Anyone."
          ],
          "writable": true,
          "signer": true
        },
        {
          "name": "token_program",
          "docs": [
            "The listing's token program."
          ]
        },
        {
          "name": "associated_token_program",
          "docs": [
            "The associated token account program."
          ],
          "address": "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL"
        },
        {
          "name": "system_program",
          "docs": [
            "The system program."
          ],
          "address": "11111111111111111111111111111111"
        },
        {
          "name": "event_authority"
        },
        {
          "name": "program"
        }
      ],
      "args": [
        {
          "name": "balance",
          "type": "u64"
        },
        {
          "name": "released",
          "type": "u64"
        },
        {
          "name": "proof",
          "type": {
            "vec": {
              "array": [
                "u8",
                32
              ]
            }
          }
        },
        {
          "name": "expected_root",
          "type": {
            "array": [
              "u8",
              32
            ]
          }
        }
      ]
    }
  ],
  "accounts": [
    {
      "name": "Config",
      "discriminator": [
        155,
        12,
        170,
        224,
        30,
        250,
        204,
        130
      ]
    },
    {
      "name": "Listing",
      "discriminator": [
        218,
        32,
        50,
        73,
        43,
        134,
        26,
        58
      ]
    },
    {
      "name": "PaidRecord",
      "discriminator": [
        15,
        106,
        209,
        173,
        106,
        49,
        187,
        170
      ]
    }
  ],
  "events": [
    {
      "name": "ConfigInitialized",
      "discriminator": [
        181,
        49,
        200,
        156,
        19,
        167,
        178,
        91
      ]
    },
    {
      "name": "Deposited",
      "discriminator": [
        111,
        141,
        26,
        45,
        161,
        35,
        100,
        57
      ]
    },
    {
      "name": "ListingAdded",
      "discriminator": [
        167,
        155,
        75,
        46,
        60,
        169,
        157,
        55
      ]
    },
    {
      "name": "ListingSet",
      "discriminator": [
        18,
        253,
        30,
        246,
        97,
        18,
        234,
        191
      ]
    },
    {
      "name": "OperatorSet",
      "discriminator": [
        187,
        242,
        164,
        221,
        208,
        246,
        180,
        178
      ]
    },
    {
      "name": "PausedSet",
      "discriminator": [
        171,
        125,
        127,
        156,
        233,
        81,
        68,
        66
      ]
    },
    {
      "name": "ProtocolAuthoritySet",
      "discriminator": [
        105,
        7,
        216,
        2,
        86,
        149,
        24,
        21
      ]
    },
    {
      "name": "RootPublished",
      "discriminator": [
        231,
        234,
        14,
        142,
        140,
        65,
        122,
        203
      ]
    },
    {
      "name": "Withdrawn",
      "discriminator": [
        20,
        89,
        223,
        198,
        194,
        124,
        219,
        13
      ]
    }
  ],
  "errors": [
    {
      "code": 6000,
      "name": "RemainingAccountsNotEmpty",
      "msg": "remaining accounts are not accepted"
    },
    {
      "code": 6001,
      "name": "NotUpgradeAuthority",
      "msg": "signer is not the program's upgrade authority"
    },
    {
      "code": 6002,
      "name": "NotProtocolAuthority",
      "msg": "signer is not the protocol authority"
    },
    {
      "code": 6003,
      "name": "MintNotAMint",
      "msg": "account is not a mint"
    },
    {
      "code": 6004,
      "name": "MintExtensionRefused",
      "msg": "mint carries an extension the listing refuses"
    },
    {
      "code": 6005,
      "name": "Paused",
      "msg": "paused"
    },
    {
      "code": 6006,
      "name": "DepositsClosed",
      "msg": "listing is closed to deposits"
    },
    {
      "code": 6007,
      "name": "RootStale",
      "msg": "balance root is stale"
    },
    {
      "code": 6008,
      "name": "ZeroAmount",
      "msg": "amount is zero"
    },
    {
      "code": 6009,
      "name": "NothingReceived",
      "msg": "vault received nothing"
    },
    {
      "code": 6010,
      "name": "ZeroKey",
      "msg": "a role cannot be the zero key"
    },
    {
      "code": 6011,
      "name": "NotOperator",
      "msg": "signer is not the operator"
    },
    {
      "code": 6012,
      "name": "ZeroRoot",
      "msg": "a root cannot be zero"
    },
    {
      "code": 6013,
      "name": "RootReplaced",
      "msg": "the root the withdrawal was built for has been replaced"
    },
    {
      "code": 6014,
      "name": "InvalidProof",
      "msg": "the entry does not prove against the root"
    },
    {
      "code": 6015,
      "name": "ReleasedBelowPaid",
      "msg": "released is below what has been paid"
    },
    {
      "code": 6016,
      "name": "NothingToWithdraw",
      "msg": "nothing to withdraw"
    },
    {
      "code": 6017,
      "name": "PayoutOverflow",
      "msg": "released plus balance overflows"
    }
  ],
  "types": [
    {
      "name": "Config",
      "docs": [
        "The smart contract's settings, one at the PDA `[\"config\"]`.",
        "`initialize_config` creates it."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "protocol_authority",
            "docs": [
              "Lists mints, names the operator, pauses, and replaces itself."
            ],
            "type": "pubkey"
          },
          {
            "name": "operator",
            "docs": [
              "Publishes balance roots."
            ],
            "type": "pubkey"
          },
          {
            "name": "paused",
            "docs": [
              "Stops deposits, and withdrawals under a live root."
            ],
            "type": "bool"
          },
          {
            "name": "root",
            "docs": [
              "The latest balance root; zero until the first is published."
            ],
            "type": {
              "array": [
                "u8",
                32
              ]
            }
          },
          {
            "name": "root_published_at",
            "docs": [
              "`Clock::unix_timestamp` when `root` was published, or when the config",
              "was initialised if no root has been."
            ],
            "type": "i64"
          },
          {
            "name": "bump",
            "docs": [
              "Canonical bump of the PDA."
            ],
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "ConfigInitialized",
      "docs": [
        "`initialize_config` created the `Config`. `initialized_at` is the",
        "`Clock::unix_timestamp` the week of ADR-0001 §6 runs from."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "protocol_authority",
            "type": "pubkey"
          },
          {
            "name": "operator",
            "type": "pubkey"
          },
          {
            "name": "initialized_at",
            "type": "i64"
          }
        ]
      }
    },
    {
      "name": "Deposited",
      "docs": [
        "`deposit` credited `receiver` with what the Vault received: the growth of",
        "the Vault's own balance, after any transfer fee of the mint."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "receiver",
            "type": "pubkey"
          },
          {
            "name": "mint",
            "type": "pubkey"
          },
          {
            "name": "depositor",
            "type": "pubkey"
          },
          {
            "name": "received",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "Listing",
      "docs": [
        "The protocol authority's admission of one mint, at the PDA `[\"listing\", mint]`.",
        "`add_listing` creates it together with the mint's Vault token account."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "mint",
            "docs": [
              "The listed mint."
            ],
            "type": "pubkey"
          },
          {
            "name": "token_program",
            "docs": [
              "The mint's owner: classic SPL Token or Token-2022."
            ],
            "type": "pubkey"
          },
          {
            "name": "deposits_open",
            "docs": [
              "Whether `deposit` accepts this mint."
            ],
            "type": "bool"
          },
          {
            "name": "bump",
            "docs": [
              "Canonical bump of this PDA."
            ],
            "type": "u8"
          },
          {
            "name": "vault_bump",
            "docs": [
              "Canonical bump of the Vault token account's PDA `[\"vault\", mint]`."
            ],
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "ListingAdded",
      "docs": [
        "`add_listing` listed a mint and created its Vault token account."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "mint",
            "type": "pubkey"
          },
          {
            "name": "token_program",
            "type": "pubkey"
          },
          {
            "name": "vault",
            "type": "pubkey"
          }
        ]
      }
    },
    {
      "name": "ListingSet",
      "docs": [
        "`set_listing` opened or closed a listing to deposits."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "mint",
            "type": "pubkey"
          },
          {
            "name": "deposits_open",
            "type": "bool"
          }
        ]
      }
    },
    {
      "name": "OperatorSet",
      "docs": [
        "`set_operator` replaced the operator."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "previous",
            "type": "pubkey"
          },
          {
            "name": "operator",
            "type": "pubkey"
          }
        ]
      }
    },
    {
      "name": "PaidRecord",
      "docs": [
        "What the Vault has paid one receiver in one mint, at the PDA",
        "`[\"paid\", receiver, mint]`. The first `withdraw` creates it; nothing closes",
        "it, so a withdrawal pays an entry once (ADR-0005 §2)."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "paid",
            "docs": [
              "Everything that has left the Vault to this receiver in this mint",
              "(ADR-0005 §4)."
            ],
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "PausedSet",
      "docs": [
        "`set_paused` set the pause."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "paused",
            "type": "bool"
          }
        ]
      }
    },
    {
      "name": "ProtocolAuthoritySet",
      "docs": [
        "`set_protocol_authority` replaced the protocol authority."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "previous",
            "type": "pubkey"
          },
          {
            "name": "protocol_authority",
            "type": "pubkey"
          }
        ]
      }
    },
    {
      "name": "RootPublished",
      "docs": [
        "`publish_root` replaced the balance root. `published_at` is the",
        "`Clock::unix_timestamp` the week of ADR-0001 §6 now runs from."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "root",
            "type": {
              "array": [
                "u8",
                32
              ]
            }
          },
          {
            "name": "previous",
            "type": {
              "array": [
                "u8",
                32
              ]
            }
          },
          {
            "name": "published_at",
            "type": "i64"
          }
        ]
      }
    },
    {
      "name": "Withdrawn",
      "docs": [
        "`withdraw` paid `amount` from the Vault to the receiver's associated token",
        "account. `total_paid` is the receiver's total paid in that mint after it, so an",
        "indexer that missed an event recovers from the next (ADR-0005 §7)."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "receiver",
            "type": "pubkey"
          },
          {
            "name": "mint",
            "type": "pubkey"
          },
          {
            "name": "amount",
            "type": "u64"
          },
          {
            "name": "total_paid",
            "type": "u64"
          }
        ]
      }
    }
  ]
} as const;
