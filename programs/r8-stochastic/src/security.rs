//! `security_txt!` — the contact block embedded in the deployed binary.
//!
//! A researcher who finds a bug has the program id and nothing else; this
//! block is the only channel that travels with the artifact. It must be in the
//! FIRST mainnet deploy, not added afterwards.
//!
//! The values are the owner's (ADR-0008): the default build names r8rate.com,
//! the `--features devnet` build r8rate.dev. [`PLACEHOLDER_MARKER`] stays: the
//! release workflow and `scripts/check-security-txt.sh` grep the built `.so`
//! for it and refuse a release while any value carries it.
//!
//! The values are literals rather than `const` items because the macro expands
//! into `concat!`, which accepts literals only.

/// The marker every deferred field carries. Single source of truth for the
/// release grep in `scripts/check-security-txt.sh`.
pub const PLACEHOLDER_MARKER: &str = "PLACEHOLDER_";

#[cfg(all(not(feature = "no-entrypoint"), not(feature = "devnet")))]
solana_security_txt::security_txt! {
    name: "R8 Stochastic",
    project_url: "https://r8rate.com",
    contacts: "email:security@r8rate.com",
    policy: "https://r8rate.com/security"
}

#[cfg(all(not(feature = "no-entrypoint"), feature = "devnet"))]
solana_security_txt::security_txt! {
    name: "R8 Stochastic",
    project_url: "https://r8rate.dev",
    contacts: "email:security@r8rate.dev",
    policy: "https://r8rate.dev/security"
}

#[cfg(all(test, not(feature = "no-entrypoint")))]
mod tests {
    use super::*;

    /// The block is well-formed: both sentinels present, and every field the
    /// specification requires is a key in it.
    #[test]
    fn well_formed() {
        assert!(SECURITY_TXT.starts_with(solana_security_txt::SECURITY_TXT_BEGIN));
        assert!(SECURITY_TXT.ends_with(solana_security_txt::SECURITY_TXT_END));
        for required in ["name", "project_url", "contacts", "policy"] {
            assert!(
                SECURITY_TXT.contains(&format!("\0{required}\0")),
                "required security.txt field `{required}` missing"
            );
        }
    }

    /// No field is left unfilled: the release grep would refuse the binary.
    #[test]
    fn no_field_is_a_placeholder() {
        assert!(!SECURITY_TXT.contains(PLACEHOLDER_MARKER));
    }

    /// Each field carries the owner's value for the arm that compiled.
    #[test]
    fn carries_the_owners_values() {
        #[cfg(not(feature = "devnet"))]
        let expected = [
            ("name", "R8 Stochastic"),
            ("project_url", "https://r8rate.com"),
            ("contacts", "email:security@r8rate.com"),
            ("policy", "https://r8rate.com/security"),
        ];
        #[cfg(feature = "devnet")]
        let expected = [
            ("name", "R8 Stochastic"),
            ("project_url", "https://r8rate.dev"),
            ("contacts", "email:security@r8rate.dev"),
            ("policy", "https://r8rate.dev/security"),
        ];
        for (field, value) in expected {
            assert!(
                SECURITY_TXT.contains(&format!("\0{field}\0{value}\0")),
                "`{field}` is not `{value}`"
            );
        }
    }
}
