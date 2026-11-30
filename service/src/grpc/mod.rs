//! This service's gRPC server. The health service, the IAM client and the
//! shared contracts are in `zerpto_core::grpc`. A service's own protos are
//! generated here (see `proto/README.md`).

pub mod payment_gateway;
pub mod server;
