use prost::Message;
use shipstern_core::Parser;
use shipstern_mock::tx_fixture;
use shipstern_proc_macro::include_shipstern_parser;

include_shipstern_parser!("../idls/dca.json");

/// Transaction that triggered the "unexpected EOF" proto deserialization error
/// due to `withdraw` and `deposit` name collisions between instructions and events.
const DCA_WITHDRAW_TX: &str =
    "XbXyUniNYySCWreUPhqtnXXDtyVXvFnCqAdQupwfzT332biDHq6oBgT1wfdrZ1KhjeEWM5W25YUMn815P76eVfZ";

// ---------------------------------------------------------------------------
// Proto schemas
// ---------------------------------------------------------------------------

#[test]
fn check_protobuf_schema() {
    shipstern_test_utils::check_protobuf_format(dca::PROTOBUF_SCHEMA);
    insta::assert_snapshot!(dca::PROTOBUF_SCHEMA);
}

/// Verify that colliding event types get `Evt` prefix in the proto schema.
#[test]
fn proto_schema_has_evt_prefix_for_colliding_events() {
    let schema = dca::PROTOBUF_SCHEMA;

    // Instruction types keep original names
    assert!(schema.contains("message Withdraw {"));
    assert!(schema.contains("message WithdrawAccounts {"));
    assert!(schema.contains("message WithdrawArgs {"));
    assert!(schema.contains("message Deposit {"));
    assert!(schema.contains("message DepositAccounts {"));
    assert!(schema.contains("message DepositArgs {"));

    // Event types get Evt prefix to avoid collision
    assert!(
        schema.contains("message EvtWithdraw {"),
        "event Withdraw should be renamed to EvtWithdraw in proto"
    );
    assert!(
        schema.contains("message EvtWithdrawAccounts {"),
        "event WithdrawAccounts should be renamed to EvtWithdrawAccounts in proto"
    );
    assert!(
        schema.contains("message EvtWithdrawArgs {"),
        "event WithdrawArgs should be renamed to EvtWithdrawArgs in proto"
    );
    assert!(
        schema.contains("message EvtDeposit {"),
        "event Deposit should be renamed to EvtDeposit in proto"
    );
    assert!(
        schema.contains("message EvtDepositAccounts {"),
        "event DepositAccounts should be renamed to EvtDepositAccounts in proto"
    );
    assert!(
        schema.contains("message EvtDepositArgs {"),
        "event DepositArgs should be renamed to EvtDepositArgs in proto"
    );

    // Non-colliding event types keep their original names
    assert!(schema.contains("message CollectedFee {"));
    assert!(schema.contains("message Filled {"));
    assert!(schema.contains("message Opened {"));
    assert!(schema.contains("message Closed {"));
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

/// The anchor `emit_cpi!` tag that wraps every self-CPI event payload.
const EVENT_IX_TAG: [u8; 8] = [0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d];

///
/// Decode the self-CPI event payloads stored in the fixture, in fixture order.
///
/// The fixture lists the event CPIs as top-level entries with no `inner`
/// nesting, so the parser never attaches them to their parent instruction.
/// The payloads are decoded here directly instead.
///
fn cpi_events_from_fixture() -> Vec<dca::Events> {
    let path = shipstern_mock::fixture_path(DCA_WITHDRAW_TX).unwrap();
    let data = std::fs::read(&path).unwrap();

    let shipstern_mock::FixtureData::Instructions(fixture) =
        shipstern_mock::read_instructions_fixture(&data).unwrap()
    else {
        panic!("expected instructions fixture");
    };

    fixture
        .instructions
        .iter()
        .filter_map(|ix| ix.data.strip_prefix(&EVENT_IX_TAG[..]))
        .map(|payload| dca::resolve_event_default(&[], payload).expect("event payload decodes"))
        .collect()
}

#[tokio::test]
async fn parse_dca_withdraw_transaction() {
    let parser = dca::InstructionParser;

    let ixs = tx_fixture!(DCA_WITHDRAW_TX, &parser);

    let parsed: Vec<_> = ixs
        .iter()
        .map(|out| {
            let out = out.as_ref()?;

            assert!(out.program_events.is_empty(), "the fixture nests no inner instructions");

            Some(match out.instruction.as_ref()?.instruction {
                dca::instruction::Instruction::InitiateFlashFill { .. } => "InitiateFlashFill",
                dca::instruction::Instruction::FulfillFlashFill { .. } => "FulfillFlashFill",
                dca::instruction::Instruction::Transfer { .. } => "Transfer",
                ref other => panic!("unexpected instruction {other:?}"),
            })
        })
        .collect();

    // The three trailing entries are standalone event CPIs, which the parser skips.
    assert_eq!(parsed, [
        Some("InitiateFlashFill"),
        Some("FulfillFlashFill"),
        Some("Transfer"),
        None,
        None,
        None,
    ]);

    let events: Vec<_> = cpi_events_from_fixture()
        .into_iter()
        .map(|ev| match ev.event {
            dca::event::Event::CollectedFee { .. } => "CollectedFee",
            dca::event::Event::Filled { .. } => "Filled",
            dca::event::Event::Withdraw { .. } => "Withdraw",
            other => panic!("unexpected event {other:?}"),
        })
        .collect();

    assert_eq!(events, ["CollectedFee", "Filled", "Withdraw"]);
}

// ---------------------------------------------------------------------------
// Proto encode round-trip
// ---------------------------------------------------------------------------

///
/// Proto round-trip for the combined `ProgramEventOutput` wrapper.
///
/// This is the core regression test for the `Withdraw`/`Deposit` name collision
/// between instructions and events: the colliding schema made consumers such as
/// Redpanda Console fail with "unexpected EOF". The wrapper bytes must decode
/// against `PROTOBUF_SCHEMA`, the `withdraw` event must resolve to `EvtWithdraw`,
/// and every decoded part must decode back to the original generated value.
///
#[tokio::test]
async fn proto_round_trip() {
    let parser = dca::InstructionParser;

    let ixs = tx_fixture!(DCA_WITHDRAW_TX, &parser);

    let instruction = ixs
        .iter()
        .flatten()
        .find_map(|out| {
            let ix = out.instruction.as_ref()?;

            matches!(ix.instruction, dca::instruction::Instruction::Transfer { .. }).then(|| ix.clone())
        })
        .expect("no Transfer instruction");

    let output = dca::ProgramEventOutput {
        instruction: Some(instruction),
        program_events: cpi_events_from_fixture(),
    };

    let buf = output.encode_to_vec();

    assert_eq!(output.encoded_len(), buf.len(), "encoded_len() must match actual encoded size");

    let dynamic =
        shipstern_test_utils::decode_with_schema(dca::PROTOBUF_SCHEMA, "dca.ProgramEventOutput", &buf);

    // Instruction: the oneof picks `transfer`, and the bytes decode back.
    let ix_msg = dynamic
        .get_field_by_name("instruction")
        .expect("instruction field missing");
    let ix_msg = ix_msg.as_message().expect("instruction is a message");

    let ix_fields: Vec<_> = ix_msg.fields().map(|(f, _)| (f.name().to_owned(), f.number())).collect();

    assert_eq!(ix_fields, [("transfer".to_owned(), 11)]);

    let mut decoded_ix = dca::Instructions {
        instruction: dca::instruction::Instruction::OpenDca {
            accounts: Default::default(),
            args: Default::default(),
        },
    };

    decoded_ix
        .merge(ix_msg.encode_to_vec().as_slice())
        .expect("instruction decodes with the generated type");

    assert_eq!(Some(decoded_ix), output.instruction);

    // Events: each oneof field and its schema message, then the generated decode.
    let events = dynamic
        .get_field_by_name("program_events")
        .expect("program_events field missing");
    let events = events.as_list().expect("program_events is a list");

    let mut picked = Vec::new();
    let mut decoded_events = Vec::new();

    for event in events {
        let event = event.as_message().expect("event is a message");

        for (field, _) in event.fields() {
            let message = field.kind();
            let message = message.as_message().expect("event payload is a message");

            picked.push((field.name().to_owned(), message.full_name().to_owned()));
        }

        let mut decoded = dca::Events {
            event: dca::event::Event::Opened {
                accounts: Default::default(),
                args: Default::default(),
            },
        };

        decoded
            .merge(event.encode_to_vec().as_slice())
            .expect("event decodes with the generated type");

        decoded_events.push(decoded);
    }

    assert_eq!(picked, [
        ("collected_fee".to_owned(), "dca.CollectedFee".to_owned()),
        ("filled".to_owned(), "dca.Filled".to_owned()),
        ("withdraw".to_owned(), "dca.EvtWithdraw".to_owned()),
    ]);

    assert_eq!(decoded_events, output.program_events);
}

#[test]
fn check_json_serialization() {
    let dca = dca::event::DepositAccounts::default();
    let json_str = serde_json::to_string(&dca).expect("failed to json serialize");
    let _: dca::event::DepositAccounts =
        serde_json::from_str(&json_str).expect("failed to json deserialize");
}
