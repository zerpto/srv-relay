//! This service's HTTP API, one directory per version. The error type, response
//! envelope, paging, ids and the session extractor come from `zerpto_core::http`.

pub mod ids;
pub mod manifest;
pub mod v1;
