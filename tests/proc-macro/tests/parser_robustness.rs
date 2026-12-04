//!
//! Generated parsers run on untrusted bytes, so every length guard must return
//! `Ok` or `Err` for short, long and wrong buffers, never panic. `truncation_guards`
//! is driven too because `discriminator_guards` has a zero-width arm that
//! shadows every real account window.
//!

use shipstern_proc_macro::include_shipstern_parser;

include_shipstern_parser!("../idls/discriminator_guards.json");
include_shipstern_parser!("../idls/truncation_guards.json");

///
/// Deterministic xorshift64* so a failure reproduces from the seed alone.
///
/// A real fuzzer belongs in a separate long-running job; this is the cheap part
/// that runs on every PR, and it is only useful if CI failures are replayable.
///
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;

        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;

        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn fill(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| (self.next_u64() >> 24) as u8).collect()
    }
}

fn path() -> shipstern_core::instruction::Path { shipstern_core::instruction::Path::new_single(0) }

///
/// Tally of parse outcomes.
///
/// Arms are recorded by name rather than counted. A count cannot tell a
/// corpus that reached several arms from one that tripped the same unconditional
/// arm every time, and an unconditional arm is exactly what a zero-width
/// discriminator generates.
///
#[derive(Default, Debug)]
struct Outcomes {
    ix_ok: usize,
    ix_err: usize,
    ix_arms: std::collections::BTreeSet<&'static str>,
    acct_arms: std::collections::BTreeSet<&'static str>,
    acct_err: usize,
}

///
/// Every parse entry point the IDL generates, driven by one buffer.
///
/// Returning the tally is what keeps these tests honest: "never panicked" is
/// also true of a corpus that bounced off the first length check every time.
///
fn drive(data: &[u8], accounts: &[shipstern_core::Pubkey], seen: &mut Outcomes) {
    match discriminator_guards::resolve_instruction_default(accounts, data, &path()) {
        Ok(parsed) => {
            seen.ix_ok += 1;
            seen.ix_arms.insert(match parsed.instruction {
                discriminator_guards::instruction::Instruction::WellFormedIx { .. } => {
                    "WellFormedIx"
                },
            });
        },
        Err(_) => seen.ix_err += 1,
    }

    match discriminator_guards::DiscriminatorGuardsAccount::try_unpack(data) {
        Ok(parsed) => {
            seen.acct_arms.insert(match parsed.account {
                discriminator_guards::account::Account::SizedOnly(_) => "SizedOnly",
                discriminator_guards::account::Account::EmptyDiscriminator(_) => {
                    "EmptyDiscriminator"
                },
            });
        },
        Err(_) => seen.acct_err += 1,
    }
}

///
/// The same, for the IDL whose account arms all have a real byte window.
///
fn drive_truncation(data: &[u8], seen: &mut Outcomes) {
    match truncation_guards::resolve_instruction_default(&[], data, &path()) {
        Ok(parsed) => {
            seen.ix_ok += 1;
            seen.ix_arms.insert(match parsed.instruction {
                truncation_guards::instruction::Instruction::AlphaIx { .. } => "AlphaIx",
                truncation_guards::instruction::Instruction::BetaIx { .. } => "BetaIx",
            });
        },
        Err(_) => seen.ix_err += 1,
    }

    match truncation_guards::TruncationGuardsAccount::try_unpack(data) {
        Ok(parsed) => {
            seen.acct_arms.insert(match parsed.account {
                truncation_guards::account::Account::WideWindow(_) => "WideWindow",
                truncation_guards::account::Account::LateWindow(_) => "LateWindow",
            });
        },
        Err(_) => seen.acct_err += 1,
    }
}

/// A buffer matching `wideWindow`: 8-byte discriminator at offset 0, then a u64.
fn valid_wide_window() -> Vec<u8> {
    let mut data = vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];

    data.extend_from_slice(&42_u64.to_le_bytes());

    data
}

/// A buffer matching `lateWindow`: 8 bytes of padding, a 4-byte window, then a u8.
fn valid_late_window() -> Vec<u8> {
    let mut data = vec![0_u8; 8];

    data.extend_from_slice(&[0xde, 0xad, 0xbe, 0xef]);
    data.push(1);

    data
}

/// A buffer matching `alphaIx`: its 8-byte discriminator, then a u64 body.
fn valid_alpha_ix() -> Vec<u8> {
    let mut data = truncation_guards::Instructions::ALPHA_IX_DISCRIMINATOR.to_vec();

    data.extend_from_slice(&42_u64.to_le_bytes());

    data
}

/// A buffer that matches `sizedOnly`: u64 + u8, matched purely on length.
fn valid_sized_only() -> Vec<u8> {
    let mut data = 7_u64.to_le_bytes().to_vec();

    data.push(1);

    data
}

///
/// Every prefix of a valid buffer must be handled, including the empty one.
///
/// Truncation is the common shape of hostile input: a length guard that checks
/// `data.len() == N` but then slices `data[..M]` only fails on the prefixes
/// between M and N, which is exactly the range a single happy-path test misses.
///
#[test]
fn truncated_buffers_never_panic() {
    let valid = valid_sized_only();

    let mut seen = Outcomes::default();

    for len in 0..=valid.len() {
        drive(&valid[..len], &[], &mut seen);
    }

    // Discriminator-bearing instructions, truncated through the discriminator.
    let disc = discriminator_guards::Instructions::WELL_FORMED_IX_DISCRIMINATOR;
    let offset = discriminator_guards::Instructions::WELL_FORMED_IX_DISCRIMINATOR_OFFSET;

    let mut full = vec![0_u8; offset];

    full.extend_from_slice(disc);
    full.extend_from_slice(&[0xab; 16]);

    for len in 0..=full.len() {
        drive(&full[..len], &[], &mut seen);
    }

    // `full` is the discriminator at its declared offset followed by a body, so every
    // prefix at least as long as that window must satisfy it. Asserting the count rather
    // than "> 0" means an off-by-one in the guard shows up here instead of passing.
    let window = offset + disc.len();

    assert_eq!(
        seen.ix_ok,
        full.len() + 1 - window,
        "every prefix at least the window long must match: {seen:?}",
    );
}

///
/// Account arms with a real byte window, truncated through it: a guard that
/// checks a length and then indexes past it fails on the prefixes in between.
///
#[test]
fn account_windows_are_truncated_without_panicking() {
    let mut seen = Outcomes::default();

    for buf in [valid_wide_window(), valid_late_window()] {
        for len in 0..=buf.len() {
            drive_truncation(&buf[..len], &mut seen);
        }
    }

    let mut rng = Rng(0x7ca9_0c10_2b3d_4e5f);

    for len in 0..=40_usize {
        for _ in 0..16 {
            drive_truncation(&rng.fill(len), &mut seen);
        }
    }

    assert!(
        seen.acct_arms.contains("WideWindow") && seen.acct_arms.contains("LateWindow"),
        "both real-window arms must be reached, or account truncation is untested: {seen:?}",
    );
}

///
/// Trailing bytes past the described layout must not panic, and must land on a
/// known arm.
///
/// Whether field-discriminated arms *reject* the extra bytes is pinned by
/// `trailing_bytes_are_accepted_today`; this checks every size of the overflow.
///
#[test]
fn oversized_buffers_never_panic() {
    let mut guards = Outcomes::default();
    let mut windows = Outcomes::default();

    for extra in [1_usize, 2, 7, 64, 1024, 8192] {
        let tail = std::iter::repeat_n(0xff_u8, extra);

        drive(
            &[valid_sized_only(), tail.clone().collect()].concat(),
            &[],
            &mut guards,
        );

        drive_truncation(
            &[valid_wide_window(), tail.clone().collect()].concat(),
            &mut windows,
        );
        drive_truncation(&[valid_alpha_ix(), tail.collect()].concat(), &mut windows);
    }

    // `sizedOnly` matches on exact length only, so the oversized buffer falls
    // through to the zero-width `emptyDiscriminator` arm, which matches anything.
    assert_eq!(guards.acct_arms, ["EmptyDiscriminator"].into());
    assert_eq!(guards.acct_err, 0, "{guards:?}");
    assert_eq!(
        guards.ix_ok, 0,
        "no oversized buffer carries an instruction discriminator: {guards:?}"
    );

    // Field-discriminated arms read their prefix and ignore the rest.
    assert_eq!(windows.acct_arms, ["WideWindow"].into(), "{windows:?}");
    assert_eq!(windows.ix_arms, ["AlphaIx"].into(), "{windows:?}");
    assert_eq!(
        windows.ix_ok, 6,
        "every oversized alphaIx must decode: {windows:?}"
    );
}

///
/// Random buffers across the length range where the guards actually branch.
///
#[test]
fn garbage_buffers_never_panic() {
    let mut rng = Rng(0x5eed_1234_abcd_0001);

    let mut seen = Outcomes::default();
    let mut primed_seen = Outcomes::default();

    let alpha = truncation_guards::Instructions::ALPHA_IX_DISCRIMINATOR;

    for len in 0..=72_usize {
        for _ in 0..32 {
            drive(&rng.fill(len), &[], &mut seen);
            drive_truncation(&rng.fill(len), &mut seen);

            // Uniformly random bytes satisfy an 8-byte discriminator with probability
            // 2^-64, so without priming no random buffer reaches a body decoder.
            // `alphaIx` has a u64 body: a primed buffer decodes exactly when at
            // least 8 body bytes follow, and is rejected otherwise.
            let primed = [alpha, &rng.fill(len)[..]].concat();

            drive_truncation(&primed, &mut primed_seen);
        }
    }

    assert_eq!(primed_seen.ix_arms, ["AlphaIx"].into(), "{primed_seen:?}");
    assert_eq!(
        primed_seen.ix_ok,
        65 * 32,
        "bodies of 8..=72 bytes decode: {primed_seen:?}"
    );
    assert_eq!(
        primed_seen.ix_err,
        8 * 32,
        "bodies of 0..8 bytes are rejected: {primed_seen:?}"
    );
}

///
/// An instruction whose discriminator matches but whose body is cut short is
/// rejected with a decode error, not reported as an unknown instruction.
///
#[test]
fn truncated_instruction_body_is_a_decode_error() {
    let valid = valid_alpha_ix();
    let window = truncation_guards::Instructions::ALPHA_IX_DISCRIMINATOR.len();

    for len in window..valid.len() {
        let err = truncation_guards::resolve_instruction_default(&[], &valid[..len], &path())
            .expect_err("a short body must not decode");

        assert!(
            matches!(err, shipstern_core::ParseError::Other(_)),
            "{len} bytes: expected a decode error, got {err:?}",
        );
    }

    let parsed = truncation_guards::resolve_instruction_default(&[], &valid, &path())
        .expect("the full body decodes");

    assert!(
        matches!(
            parsed.instruction,
            truncation_guards::instruction::Instruction::AlphaIx { ref args, .. } if args.amount == 42
        ),
        "{parsed:?}",
    );
}

///
/// A short account vector must not change the outcome.
///
/// Both instructions in `discriminator_guards` declare no accounts, so nothing here
/// indexes the vector. What this pins is that varying it is inert. The case where
/// generated accessors really do index a short vector is covered in `pump_fun.rs`,
/// whose instructions declare real account lists.
///
#[test]
fn short_account_vectors_never_panic() {
    let mut rng = Rng(0xa5a5_0f0f_1111_2222);

    let accounts: Vec<shipstern_core::Pubkey> = (0..8)
        .map(|_| {
            let bytes: [u8; 32] = rng.fill(32).try_into().expect("32 bytes");

            shipstern_core::Pubkey::new(bytes)
        })
        .collect();

    let valid = valid_sized_only();

    let mut seen = Outcomes::default();

    for n in 0..=accounts.len() {
        drive(&valid, &accounts[..n], &mut seen);

        let mut rng = Rng(0xdead_beef_0000_0001 ^ n as u64);

        for len in 0..=24_usize {
            drive(&rng.fill(len), &accounts[..n], &mut seen);
        }
    }

    assert!(
        seen.acct_arms.contains("SizedOnly"),
        "the valid buffer must still parse whatever the account vector holds: {seen:?}",
    );
}

///
/// Field-discriminated arms accept trailing bytes: they decode with
/// `deserialize(&mut &data[..])`, which reads only the prefix it needs. Size
/// arms do not, because they match on the exact length. This pins existing
/// behaviour so a move to canonical decoding is deliberate.
///
#[test]
fn trailing_bytes_are_accepted_today() {
    let parse_account = |data: &[u8]| {
        truncation_guards::TruncationGuardsAccount::try_unpack(data)
            .map(|parsed| parsed.account)
            .expect("wideWindow buffer must parse")
    };

    let exact = parse_account(&valid_wide_window());

    assert!(
        matches!(exact, truncation_guards::account::Account::WideWindow(ref w) if w.amount == 42),
        "the exact-length buffer must parse, or this test proves nothing: {exact:?}",
    );

    let padded = parse_account(&[valid_wide_window(), vec![0xff; 8]].concat());

    assert_eq!(
        padded, exact,
        "trailing bytes are currently ignored; update this test if that changes"
    );

    let ix = truncation_guards::resolve_instruction_default(
        &[],
        &[valid_alpha_ix(), vec![0xaa; 16]].concat(),
        &path(),
    )
    .expect("instruction decoding ignores trailing bytes the same way");

    assert!(
        matches!(
            ix.instruction,
            truncation_guards::instruction::Instruction::AlphaIx { ref args, .. } if args.amount == 42
        ),
        "{ix:?}",
    );

    // A size discriminator is exact: one extra byte and the buffer is no longer
    // `sizedOnly`. It falls through to the zero-width arm, which takes byte 0.
    let sized = [valid_sized_only(), vec![0xff]].concat();
    let parsed = discriminator_guards::DiscriminatorGuardsAccount::try_unpack(&sized)
        .expect("the zero-width arm matches any non-empty buffer");

    assert!(
        matches!(
            parsed.account,
            discriminator_guards::account::Account::EmptyDiscriminator(ref e) if e.flag == 7
        ),
        "{parsed:?}",
    );
}
