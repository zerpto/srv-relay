//! The API id prefixes relay uses.
//!
//! `zerpto-core` registers none: a prefix belongs to the owning service, and
//! the list of all prefixes (checked for collisions across services) is kept in
//! the `contract.openapi` project. Encode and parse with
//! `zerpto_core::http::ids::ApiIds::new(PREFIX)`.

/// A tenant, owned by IAM. Relay only reads it from the token.
pub const TENANT: &str = "ten";
/// A message in the message log.
pub const MESSAGE: &str = "msg";
