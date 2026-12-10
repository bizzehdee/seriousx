//! Shared parts of the tests of the subcommands that call the streaming
//! service: the test support of `signalling`, which holds that of `auth`.

#![allow(
    dead_code,
    unused_imports,
    reason = "each test file uses a part of this module"
)]

#[path = "../../../signalling/tests/support/mod.rs"]
mod signalling;

pub use signalling::*;

/// Every token value of the fixtures. No output may hold one.
pub const HIDDEN: [&str; 6] = [
    auth::ACCESS_TOKEN,
    auth::REFRESH_ONE,
    auth::USER_TOKEN,
    auth::GSSV_TOKEN,
    auth::STREAMING_TOKEN,
    auth::MSAL_TOKEN,
];

pub fn assert_no_token(text: &str) {
    for value in HIDDEN {
        assert!(!text.contains(value), "the output holds {value}");
    }
}
