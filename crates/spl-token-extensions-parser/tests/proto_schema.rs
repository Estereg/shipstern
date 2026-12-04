//! The hand-written Rust types must encode to the wire layout that `token.proto` and
//! `token_extensions.proto` publish, because schema-based consumers decode with those files.

#![cfg(feature = "proto")]

use prost::{
    encoding::{decode_key, encode_key, encode_varint, WireType},
    Message,
};
use prost_types::{field_descriptor_proto::Type, DescriptorProto, FileDescriptorSet};
use shipstern_proto::parser::token_extensions as schema;
use shipstern_spl_token_extensions_parser as ext;
use shipstern_spl_token_parser as token;

fn pk(n: u8) -> ext::Pubkey { ext::Pubkey::new([n; 32]) }

fn common(
    extension: ext::ExtensionWithCommonInstruction,
    instruction: ext::common_extension_instructions::Instruction,
) -> ext::CommonExtensionInstructions {
    ext::CommonExtensionInstructions {
        extension: extension as i32,
        instruction: Some(instruction),
    }
}

/// Encodes with the Rust type and decodes with the type prost generates from the `.proto`.
fn through_schema(ix: &ext::CommonExtensionInstructions) -> schema::CommonExtensionInstructions {
    let bytes = ix.encode_to_vec();

    assert_eq!(
        ext::CommonExtensionInstructions::decode(bytes.as_slice()).as_ref(),
        Ok(ix),
        "the Rust type must decode its own encoding",
    );

    schema::CommonExtensionInstructions::decode(bytes.as_slice())
        .expect("the published schema must decode the Rust encoding")
}

#[test]
fn common_extension_initialize_decodes_as_initialize_through_the_schema() {
    use ext::common_extension_instructions as rust;
    use schema::common_extension_instructions::Instruction as Published;

    let decoded = through_schema(&common(
        ext::ExtensionWithCommonInstruction::MetadataPointer,
        rust::Instruction::Initialize(rust::Initialize {
            accounts: ext::ExtInitializeAccounts { mint: pk(1) },
            args: Some(rust::initialize::Args::MetadataPointer(
                ext::MetadataPointerInitializeArgs {
                    authority: Some(pk(2)),
                    metadata_address: Some(pk(3)),
                },
            )),
        }),
    ));

    assert_eq!(
        decoded.extension,
        schema::ExtensionWithCommonInstruction::MetadataPointer as i32
    );

    let Some(Published::Initialize(initialize)) = decoded.instruction else {
        panic!("expected `initialize`, got {:?}", decoded.instruction);
    };

    assert_eq!(initialize.accounts.unwrap().mint.unwrap().value, vec![
        1;
        32
    ]);

    let Some(schema::common_extension_instructions::initialize::Args::MetadataPointer(args)) =
        initialize.args
    else {
        panic!(
            "expected `metadata_pointer` args, got {:?}",
            initialize.args
        );
    };

    assert_eq!(args.authority.unwrap().value, vec![2; 32]);
    assert_eq!(args.metadata_address.unwrap().value, vec![3; 32]);
}

#[test]
fn common_extension_update_decodes_as_update_through_the_schema() {
    use ext::common_extension_instructions as rust;
    use schema::common_extension_instructions::Instruction as Published;

    let decoded = through_schema(&common(
        ext::ExtensionWithCommonInstruction::TransferHook,
        rust::Instruction::Update(rust::Update {
            accounts: ext::UpdateAccounts {
                mint: pk(1),
                extension_authority: pk(2),
                multisig_signers: vec![pk(3)],
            },
            args: Some(rust::update::Args::TransferHook(
                ext::TransferHookUpdateArgs {
                    program_id: Some(pk(4)),
                },
            )),
        }),
    ));

    let Some(Published::Update(update)) = decoded.instruction else {
        panic!("expected `update`, got {:?}", decoded.instruction);
    };

    assert_eq!(
        update.accounts.unwrap().extension_authority.unwrap().value,
        vec![2; 32]
    );

    let Some(schema::common_extension_instructions::update::Args::TransferHook(args)) = update.args
    else {
        panic!("expected `transfer_hook` args, got {:?}", update.args);
    };

    assert_eq!(args.program_id.unwrap().value, vec![4; 32]);
}

#[test]
fn common_extension_enable_decodes_as_enable_through_the_schema() {
    use ext::common_extension_instructions as rust;
    use schema::common_extension_instructions::Instruction as Published;

    let decoded = through_schema(&common(
        ext::ExtensionWithCommonInstruction::CpiGuard,
        rust::Instruction::Enable(rust::Enable {
            accounts: ext::EnableAccounts {
                account: pk(1),
                owner: pk(2),
                multisig_signers: vec![],
            },
        }),
    ));

    let Some(Published::Enable(enable)) = decoded.instruction else {
        panic!("expected `enable`, got {:?}", decoded.instruction);
    };

    assert_eq!(enable.accounts.unwrap().owner.unwrap().value, vec![2; 32]);
}

#[test]
fn common_extension_disable_decodes_as_disable_through_the_schema() {
    use ext::common_extension_instructions as rust;
    use schema::common_extension_instructions::Instruction as Published;

    let decoded = through_schema(&common(
        ext::ExtensionWithCommonInstruction::MemoTransfer,
        rust::Instruction::Disable(rust::Disable {
            accounts: ext::DisableAccounts {
                account: pk(1),
                owner: pk(2),
                multisig_signers: vec![],
            },
        }),
    ));

    let Some(Published::Disable(disable)) = decoded.instruction else {
        panic!("expected `disable`, got {:?}", decoded.instruction);
    };

    assert_eq!(disable.accounts.unwrap().owner.unwrap().value, vec![2; 32]);
}

/// What a Rust type made of one protobuf field: the oneof variant it decoded to, and the
/// bytes it encodes that variant back to.
struct Probed {
    variant: Option<String>,
    reencoded: Vec<u8>,
}

type Probe = fn(&[u8]) -> Result<Probed, prost::DecodeError>;

/// Builds the [`Probe`] of a Rust message type whose `$field` holds a oneof.
macro_rules! probe {
    ($ty:ty, $field:ident) => {
        |bytes: &[u8]| {
            let message = <$ty>::decode(bytes)?;

            let variant = message.$field.as_ref().map(|variant| {
                let debug = format!("{variant:?}");
                let name_len = debug.find('(').unwrap_or(debug.len());

                debug[..name_len].to_owned()
            });

            Ok(Probed {
                variant,
                reencoded: message.encode_to_vec(),
            })
        }
    };
}

/// Every oneof of the published schema, as `<message full name>.<oneof name>`, with the Rust
/// type that encodes it.
fn rust_oneofs() -> Vec<(&'static str, Probe)> {
    use ext::common_extension_instructions as common;

    vec![
        (
            "shipstern.parser.token.TokenProgramState.state",
            probe!(token::TokenProgramState, account),
        ),
        (
            "shipstern.parser.token.TokenProgram.instruction",
            probe!(token::TokenProgram, instruction),
        ),
        (
            "shipstern.parser.token_extensions.TokenExtensionState.state",
            probe!(ext::TokenExtensionState, account),
        ),
        (
            "shipstern.parser.token_extensions.CommonExtensionInstructions.instruction",
            probe!(ext::CommonExtensionInstructions, instruction),
        ),
        (
            "shipstern.parser.token_extensions.CommonExtensionInstructions.Initialize.args",
            probe!(common::Initialize, args),
        ),
        (
            "shipstern.parser.token_extensions.CommonExtensionInstructions.Update.args",
            probe!(common::Update, args),
        ),
        (
            "shipstern.parser.token_extensions.TransferFeeIx.instruction",
            probe!(ext::TransferFeeIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.ScaledUiAmountIx.instruction",
            probe!(ext::ScaledUiAmountIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.PausableIx.instruction",
            probe!(ext::PausableIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.ConfidentialMintBurnIx.instruction",
            probe!(ext::ConfidentialMintBurnIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.PermissionedBurnIx.instruction",
            probe!(ext::PermissionedBurnIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.TokenMetadataIx.instruction",
            probe!(ext::TokenMetadataIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.TokenGroupIx.instruction",
            probe!(ext::TokenGroupIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.ConfidentialTransferIx.instruction",
            probe!(ext::ConfidentialTransferIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.ConfidentialTransferFeeIx.instruction",
            probe!(ext::ConfidentialTransferFeeIx, instruction),
        ),
        (
            "shipstern.parser.token_extensions.TokenExtensionProgram.instruction",
            probe!(ext::TokenExtensionProgram, instruction),
        ),
    ]
}

struct SchemaOneof {
    name: String,
    /// `(field name, field number, field type)` of each member.
    members: Vec<(String, u32, Type)>,
    /// Every field number the owning message declares, members included.
    message_numbers: Vec<u32>,
}

fn collect_oneofs(scope: &str, message: &DescriptorProto, out: &mut Vec<SchemaOneof>) {
    let message_name = format!("{scope}.{}", message.name());
    let message_numbers: Vec<u32> = message.field.iter().map(|f| f.number() as u32).collect();

    for (index, oneof) in message.oneof_decl.iter().enumerate() {
        // A proto3 `optional` field is declared as a oneof of its own.
        let members: Vec<_> = message
            .field
            .iter()
            .filter(|f| f.oneof_index == Some(index as i32) && !f.proto3_optional())
            .map(|f| (f.name().to_owned(), f.number() as u32, f.r#type()))
            .collect();

        if members.is_empty() {
            continue;
        }

        out.push(SchemaOneof {
            name: format!("{message_name}.{}", oneof.name()),
            members,
            message_numbers: message_numbers.clone(),
        });
    }

    for nested in &message.nested_type {
        collect_oneofs(&message_name, nested, out);
    }
}

fn schema_oneofs() -> Vec<SchemaOneof> {
    let set = FileDescriptorSet::decode(schema::DESCRIPTOR_SET).expect("descriptor set decodes");
    let mut out = Vec::new();

    for file in &set.file {
        for message in &file.message_type {
            collect_oneofs(file.package(), message, &mut out);
        }
    }

    out
}

/// The smallest valid encoding of field `number` with the given wire type: an empty
/// length-delimited value, or the varint zero.
fn empty_field(number: u32, wire_type: WireType) -> Vec<u8> {
    let mut bytes = Vec::new();

    encode_key(number, wire_type, &mut bytes);
    encode_varint(0, &mut bytes);

    bytes
}

fn wire_type_of(field_type: Type) -> WireType {
    match field_type {
        Type::Message | Type::Bytes | Type::String => WireType::LengthDelimited,
        Type::Int32
        | Type::Int64
        | Type::Uint32
        | Type::Uint64
        | Type::Sint32
        | Type::Sint64
        | Type::Bool
        | Type::Enum => WireType::Varint,
        other => panic!("oneof members of type {other:?} are not handled by this test"),
    }
}

fn upper_camel(snake: &str) -> String {
    snake
        .split('_')
        .map(|word| {
            let mut chars = word.chars();

            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// Guards every oneof against tag drift between the Rust types and the `.proto` files, in
/// both directions:
///
/// - each field number the schema puts in a oneof must decode to the Rust variant of the
///   same name, and that variant must encode back to the same number;
/// - no Rust variant may use a number the schema does not declare.
#[test]
fn rust_oneof_tags_match_the_published_schema() {
    let rust = rust_oneofs();
    let published = schema_oneofs();

    for oneof in &published {
        let name = oneof.name.as_str();

        let (_, probe) = rust
            .iter()
            .find(|(rust_name, _)| *rust_name == name)
            .unwrap_or_else(|| panic!("no Rust type is registered in this test for `{name}`"));

        for (field, number, field_type) in &oneof.members {
            let probed =
                probe(&empty_field(*number, wire_type_of(*field_type))).unwrap_or_else(|e| {
                    panic!("`{name}`: Rust cannot decode `{field}` = {number}: {e}")
                });

            assert_eq!(
                probed.variant.as_deref().map(str::to_ascii_lowercase),
                Some(upper_camel(field).to_ascii_lowercase()),
                "`{name}`: field {number} is `{field}` in the schema",
            );

            let mut buf = probed.reencoded.as_slice();
            let mut encoded_numbers = Vec::new();
            while !buf.is_empty() {
                let (encoded_number, wire_type) = decode_key(&mut buf).unwrap();
                encoded_numbers.push(encoded_number);
                prost::encoding::skip_field(
                    wire_type,
                    encoded_number,
                    &mut buf,
                    Default::default(),
                )
                .unwrap();
            }

            assert!(
                encoded_numbers.contains(number),
                "`{name}`: Rust encodes `{field}` with field numbers {encoded_numbers:?}, \
                 expected {number}",
            );
        }

        let highest = oneof.message_numbers.iter().max().copied().unwrap_or(0);

        for number in (1..=highest + 16).filter(|n| !oneof.message_numbers.contains(n)) {
            for wire_type in [WireType::LengthDelimited, WireType::Varint] {
                let Ok(probed) = probe(&empty_field(number, wire_type)) else {
                    continue;
                };

                assert_eq!(
                    probed.variant, None,
                    "`{name}`: Rust has a variant with field number {number}, which the schema \
                     does not declare",
                );
            }
        }
    }

    for (rust_name, _) in &rust {
        assert!(
            published.iter().any(|oneof| oneof.name == *rust_name),
            "`{rust_name}` is registered in this test but is not a oneof of the schema",
        );
    }
}
