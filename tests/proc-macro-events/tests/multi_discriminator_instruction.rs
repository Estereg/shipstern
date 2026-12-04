//!
//! Instructions with multiple discriminators require every declared discriminator to
//! match, and decode their arguments after the stripped discriminator prefix.
//!

use std::sync::Arc;

use shipstern_core::{
    instruction::{InstructionShared, InstructionUpdate, Path},
    ParseError, Parser, Pubkey,
};
use shipstern_proc_macro::include_shipstern_parser;

include_shipstern_parser!("../idls/multi_discriminator_instruction.json");

const AMOUNT_IN: u64 = 4_242;

fn program_id() -> Pubkey { Pubkey::new(multi_disc_instruction::PROGRAM_ID) }

fn instruction_update(second_tag: u8, inner: Vec<InstructionUpdate>) -> InstructionUpdate {
    // IDL declares `aa`@0 and `bb`@4; payload starts after offset 5.
    let mut data = vec![0xaa, 0x00, 0x00, 0x00, second_tag];
    data.extend_from_slice(&AMOUNT_IN.to_le_bytes());

    InstructionUpdate {
        program: program_id(),
        accounts: vec![program_id()],
        data,
        shared: Arc::new(InstructionShared::default()),
        inner,
        path: Path::new_single(0),
        log_range: 0..0,
    }
}

///
/// Every declared discriminator gates the instruction.
///
/// The IDL declares `aa`@0 and `bb`@4: a payload with `0x00` at offset 4 must be
/// rejected, while one with `0xbb` at offset 4 parses and decodes `amount_in` after it.
///
#[tokio::test]
async fn instruction_checks_all_discriminators() {
    let parser = multi_disc_instruction::InstructionParser;

    let err = parser
        .parse(&instruction_update(0x00, vec![]))
        .await
        .expect_err("instruction with wrong second discriminator must not match");
    assert!(
        matches!(err, ParseError::DiscriminatorNotFound(_)),
        "expected DiscriminatorNotFound, got {err:?}",
    );

    let output = parser
        .parse(&instruction_update(0xbb, vec![]))
        .await
        .expect("instruction matching both discriminators should parse");

    let instruction = output.instruction.expect("an instruction was parsed");

    let multi_disc_instruction::instruction::Instruction::DoubleTagged { args, .. } =
        instruction.instruction;

    assert_eq!(args.amount_in, AMOUNT_IN);
}

/// The envelope is live in the same program, so both paths are exercised.
#[tokio::test]
async fn enveloped_event_still_parses_alongside() {
    let mut event_data = vec![0xfe, 0xf1, 0xf2];
    event_data.extend_from_slice(&AMOUNT_IN.to_le_bytes());

    let shared = Arc::new(InstructionShared::default());

    let inner = InstructionUpdate {
        program: program_id(),
        accounts: vec![],
        data: event_data,
        shared: Arc::clone(&shared),
        inner: vec![],
        path: Path::new_single(0),
        log_range: 0..0,
    };

    let parser = multi_disc_instruction::InstructionParser;
    let output = parser
        .parse(&instruction_update(0xbb, vec![inner]))
        .await
        .expect("should parse");

    assert_eq!(output.program_events.len(), 1);

    let multi_disc_instruction::event::Event::ZetaEvent { args, .. } =
        &output.program_events[0].event;

    assert_eq!(args.amount, AMOUNT_IN);
}
