use std::{io::Write, process::Command};

use shipstern_core::Pubkey;

/// Parse a base58 public key string.
pub fn p(s: &str) -> Pubkey { s.parse().unwrap() }

/// Validate that a protobuf schema string is syntactically correct by running `protoc`.
///
/// Skipped when the `SKIP_PROTOC` env var is set. When `protoc` is not on `$PATH`
/// the check panics if the `CI` env var is set, and otherwise is skipped with a
/// warning written straight to stderr, so `cargo test` shows it.
///
/// Each invocation uses a unique temp directory to avoid races when tests run
/// in parallel.
///
/// ```sh
/// SKIP_PROTOC=1 cargo test          # skip protoc validation
/// ```
pub fn check_protobuf_format(schema: &str) {
    if std::env::var_os("SKIP_PROTOC").is_some() {
        return;
    }

    let protoc_works = Command::new("protoc")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());

    if !protoc_works {
        assert!(
            std::env::var_os("CI").is_none(),
            "protoc is not on PATH, so the proto schema cannot be validated; install protoc \
             (apt-get install protobuf-compiler) or set SKIP_PROTOC=1"
        );

        static WARN: std::sync::Once = std::sync::Once::new();

        WARN.call_once(|| {
            // `eprintln!` is captured by the test harness; a direct write is not.
            let _ = writeln!(
                std::io::stderr(),
                "warning: protoc not found on PATH, proto schema validation is SKIPPED"
            );
        });

        return;
    }

    let dir = tempfile::tempdir().expect("failed to create temp dir");
    let proto_path = dir.path().join("check.proto");

    let mut f = std::fs::File::create(&proto_path).expect("failed to create temp proto file");

    f.write_all(schema.as_bytes())
        .expect("failed to write proto file");

    let output = Command::new("protoc")
        .arg("--descriptor_set_out=/dev/null")
        .arg(&proto_path)
        .arg(format!("--proto_path={}", dir.path().display()))
        .output()
        .expect("protoc invocation failed");

    assert!(
        output.status.success(),
        "protoc validation failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Normalize whitespace that is irrelevant to the protobuf schema snapshots.
pub fn normalize_protobuf_schema_for_snapshot(schema: &str) -> String {
    schema
        .split('\n')
        .map(|line| line.trim_end_matches([' ', '\t']))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Decode `bytes` as the message `name` (fully qualified, e.g. `program.Instructions`)
/// using only the schema text, the way a Schema Registry consumer does.
///
/// Panics if the schema does not parse or resolve, if `name` is missing, or if the
/// bytes do not decode against it.
pub fn decode_with_schema(schema: &str, name: &str, bytes: &[u8]) -> prost_reflect::DynamicMessage {
    let file = protox_parse::parse("schema.proto", schema).expect("schema parse failed");

    let mut pool = prost_reflect::DescriptorPool::new();

    pool.add_file_descriptor_proto(file)
        .expect("schema does not resolve");

    let descriptor = pool
        .get_message_by_name(name)
        .unwrap_or_else(|| panic!("message {name} missing from schema"));

    prost_reflect::DynamicMessage::decode(descriptor, bytes)
        .expect("bytes do not decode against the schema")
}
