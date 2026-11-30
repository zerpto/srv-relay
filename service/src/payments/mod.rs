//! Taking and returning money through Xendit, the platform's payment provider.
//!
//! Other services reach it through `zerpto.relay.v1`; they never call Xendit
//! themselves. There is no stand-in gateway: tests point
//! `settings.xendit.base_url` at a local server.

pub mod report;
pub mod xendit;
pub mod xendit_error;
