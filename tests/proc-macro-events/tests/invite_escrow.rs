use prost::Message;
use shipstern_test_utils::{check_protobuf_format, p};
use shipstern_core::Parser;
use shipstern_mock::tx_fixture;
use shipstern_proc_macro::include_shipstern_parser;

include_shipstern_parser!("../idls/invite_escrow.json");

// ---------------------------------------------------------------------------
// Proto schemas
// ---------------------------------------------------------------------------

#[test]
fn check_protobuf_schema() {
    check_protobuf_format(invite_escrow::PROTOBUF_SCHEMA);
    insta::assert_snapshot!(invite_escrow::PROTOBUF_SCHEMA);
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

#[tokio::test]
async fn parse_initialize_token_transaction() {
    let parser = invite_escrow::InstructionParser;

    let ixs = tx_fixture!(
        "5esX3MC2s6rQcG1y9npt2jL5HjtUUSSXst1v16vuSng3wAv9uaskiL47kxb5zFnNZVqZVKYdYQVM92hXRKYkYU8x",
        &parser
    );

    let output = ixs
        .iter()
        .find_map(|out| out.as_ref())
        .expect("no parsed output");

    let expected = invite_escrow::ProgramEventOutput {
        instruction: Some(invite_escrow::Instructions {
            instruction: invite_escrow::instruction::Instruction::Initialize {
                accounts: invite_escrow::instruction::InitializeAccounts {
                    sender: p("6fPYzB3LD8XNFFeNs2RuLgyS2YT6zk5zpHE563YvWSGs"),
                    invite_signer: p("EndSeFWW1yEVgSwmehUv4TkqPMsVzyGyKrrxgzsgf74D"),
                    invite_info: p("7ov3L76oTX33PbNQd3T95V7FBEn8J23hdwMAXPV5Cs4K"),
                    system_program: p("11111111111111111111111111111111"),
                    remaining_accounts: vec![],
                },
                args: invite_escrow::instruction::InitializeArgs {
                    expiry: 1_774_449_361,
                    amount: 1_004_273_804,
                },
            },
        }),
        program_events: vec![invite_escrow::Events {
            event: invite_escrow::event::Event::Initialize {
                accounts: invite_escrow::event::InitializeAccounts {
                    remaining_accounts: vec![],
                },
                args: invite_escrow::event::InitializeArgs {
                    sender: p("6fPYzB3LD8XNFFeNs2RuLgyS2YT6zk5zpHE563YvWSGs"),
                    invite_signer: p("EndSeFWW1yEVgSwmehUv4TkqPMsVzyGyKrrxgzsgf74D"),
                    amount: 1_004_273_804,
                    expiration: 1_774_449_361,
                },
            },
        }],
    };

    assert_eq!(output, &expected);
}

// ---------------------------------------------------------------------------
// Proto encode round-trip
// ---------------------------------------------------------------------------

///
/// The `ProgramEventOutput` bytes decode against `PROTOBUF_SCHEMA`, and the
/// instruction and event inside decode back to the original generated values.
///
#[tokio::test]
async fn proto_round_trip() {
    let parser = invite_escrow::InstructionParser;

    let ixs = tx_fixture!(
        "5esX3MC2s6rQcG1y9npt2jL5HjtUUSSXst1v16vuSng3wAv9uaskiL47kxb5zFnNZVqZVKYdYQVM92hXRKYkYU8x",
        &parser
    );

    let output = ixs
        .iter()
        .find_map(|out| out.as_ref())
        .expect("no parsed output");

    let buf = output.encode_to_vec();

    assert_eq!(output.encoded_len(), buf.len());

    let dynamic = shipstern_test_utils::decode_with_schema(
        invite_escrow::PROTOBUF_SCHEMA,
        "invite_escrow.ProgramEventOutput",
        &buf,
    );

    let ix = dynamic.get_field_by_name("instruction").expect("instruction field missing");
    let ix = ix.as_message().expect("instruction is a message");

    let ix_fields: Vec<_> = ix.fields().map(|(f, _)| f.name().to_owned()).collect();

    assert_eq!(ix_fields, ["initialize"]);

    // The generated types have no `Default`: decode into another variant,
    // which the decoded oneof must replace entirely.
    let mut decoded_ix = invite_escrow::Instructions {
        instruction: invite_escrow::instruction::Instruction::Claim {
            accounts: Default::default(),
            args: Default::default(),
        },
    };

    decoded_ix.merge(ix.encode_to_vec().as_slice()).expect("instruction decodes");

    assert_eq!(Some(&decoded_ix), output.instruction.as_ref());

    let events = dynamic.get_field_by_name("program_events").expect("program_events missing");
    let events = events.as_list().expect("program_events is a list");

    let decoded_events: Vec<_> = events
        .iter()
        .map(|event| {
            let event = event.as_message().expect("event is a message");

            let mut decoded = invite_escrow::Events {
                event: invite_escrow::event::Event::Claim {
                    accounts: Default::default(),
                    args: Default::default(),
                },
            };

            decoded.merge(event.encode_to_vec().as_slice()).expect("event decodes");

            decoded
        })
        .collect();

    assert_eq!(decoded_events, output.program_events);
}

#[test]
fn check_json_serialization() {
    let info = invite_escrow::event::InitializeArgs::default();
    let json_str = serde_json::to_string(&info).expect("failed to json serialize");
    let _: invite_escrow::event::InitializeArgs =
        serde_json::from_str(&json_str).expect("failed to json deserialize");
}
