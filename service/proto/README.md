# proto/

This service's own gRPC contracts, if it serves any. Layout:
`proto/zerpto/<service>/v1/<name>.proto`.

The shared contracts are **not** here. The health service is owned by
`zerpto-core` (`zerpto_core::grpc`). IAM's authorization call is in
`contract.proto` and used through `zerpto_core::iam`.

To serve your own proto:

1. Add the file under `proto/zerpto/<service>/v1/`.
2. Add `build.rs`:
   ```rust
   fn main() -> Result<(), Box<dyn std::error::Error>> {
       println!("cargo:rerun-if-changed=proto");
       tonic_prost_build::configure()
           .compile_protos(&["proto/zerpto/<service>/v1/<name>.proto"], &["proto"])?;
       Ok(())
   }
   ```
3. Add `tonic-prost = "0.14"`, `prost = "0.14"` to `[dependencies]` and
   `tonic-prost-build = "0.14"` to `[build-dependencies]`.
4. Expose the generated code in `src/grpc/pb.rs` with `tonic::include_proto!`,
   implement it in `src/grpc/<name>.rs`, and add it in `src/grpc/server.rs`.

Never reuse or renumber fields; add new ones. A breaking change is a new `v2`
package. Other services copy your proto into their own `proto/` and generate
only the client.
