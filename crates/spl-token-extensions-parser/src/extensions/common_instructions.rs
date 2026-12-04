use shipstern_core::instruction::InstructionUpdate;
use shipstern_parser::{check_min_accounts_req, Error, Result, ResultExt};
use shipstern_proc_macro::shipstern;
use spl_token_2022::{
    extension::{
        default_account_state, group_member_pointer, group_pointer, interest_bearing_mint,
        metadata_pointer, transfer_hook,
    },
    instruction::decode_instruction_data,
    state::AccountState as SplAccountState,
};

use super::extension::decode_extension_ix_type;
use crate::Pubkey;

#[shipstern(enumeration)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ExtensionWithCommonInstruction {
    CpiGuard = 0,
    DefaultAccountState = 1,
    InterestBearingMint = 2,
    MemoTransfer = 3,
    GroupMemberPointer = 4,
    GroupPointer = 5,
    MetadataPointer = 6,
    TransferHook = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstructionSupported {
    InitAndUpdate,
    EnableAndDisable,
}

impl ExtensionWithCommonInstruction {
    #[must_use]
    pub fn get_instructions_supported(extension: &Self) -> InstructionSupported {
        match extension {
            ExtensionWithCommonInstruction::CpiGuard
            | ExtensionWithCommonInstruction::MemoTransfer => {
                InstructionSupported::EnableAndDisable
            },
            ExtensionWithCommonInstruction::DefaultAccountState
            | ExtensionWithCommonInstruction::InterestBearingMint
            | ExtensionWithCommonInstruction::GroupMemberPointer
            | ExtensionWithCommonInstruction::MetadataPointer
            | ExtensionWithCommonInstruction::TransferHook
            | ExtensionWithCommonInstruction::GroupPointer => InstructionSupported::InitAndUpdate,
        }
    }
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct ExtInitializeAccounts {
    pub mint: Pubkey,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct UpdateAccounts {
    pub mint: Pubkey,
    pub extension_authority: Pubkey,
    pub multisig_signers: Vec<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct EnableAccounts {
    pub account: Pubkey,
    pub owner: Pubkey,
    pub multisig_signers: Vec<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct DisableAccounts {
    pub account: Pubkey,
    pub owner: Pubkey,
    pub multisig_signers: Vec<Pubkey>,
}

#[shipstern(enumeration)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum AccountState {
    Uninitialized = 0,
    Initialized = 1,
    Frozen = 2,
}

/// Data of the `DefaultAccountState` `Initialize` and `Update` instructions.
#[shipstern]
#[derive(Clone, PartialEq)]
pub struct DefaultAccountStateArgs {
    #[hint(enumeration = "AccountState")]
    pub state: i32,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct InterestBearingMintInitializeArgs {
    pub rate_authority: Option<Pubkey>,
    /// Interest rate in basis points.
    pub rate: i32,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct InterestBearingMintUpdateRateArgs {
    /// Interest rate in basis points.
    pub rate: i32,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct MetadataPointerInitializeArgs {
    pub authority: Option<Pubkey>,
    pub metadata_address: Option<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct MetadataPointerUpdateArgs {
    pub metadata_address: Option<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct GroupPointerInitializeArgs {
    pub authority: Option<Pubkey>,
    pub group_address: Option<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct GroupPointerUpdateArgs {
    pub group_address: Option<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct GroupMemberPointerInitializeArgs {
    pub authority: Option<Pubkey>,
    pub member_address: Option<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct GroupMemberPointerUpdateArgs {
    pub member_address: Option<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct TransferHookInitializeArgs {
    pub authority: Option<Pubkey>,
    pub program_id: Option<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct TransferHookUpdateArgs {
    pub program_id: Option<Pubkey>,
}

#[shipstern]
#[derive(Clone, PartialEq)]
pub struct CommonExtensionInstructions {
    #[hint(enumeration = "ExtensionWithCommonInstruction")]
    pub extension: i32,

    #[hint(
        oneof = "common_extension_instructions::Instruction",
        tags = "2, 3, 4, 5"
    )]
    pub instruction: Option<common_extension_instructions::Instruction>,
}

pub mod common_extension_instructions {
    use super::shipstern;

    #[shipstern]
    #[derive(Clone, PartialEq)]
    pub struct Initialize {
        pub accounts: super::ExtInitializeAccounts,

        #[hint(oneof = "initialize::Args", tags = "2, 3, 4, 5, 6, 7")]
        pub args: Option<initialize::Args>,
    }

    pub mod initialize {
        use super::{super::*, shipstern};

        /// The instruction data, typed by the extension it initializes.
        #[shipstern(oneof)]
        #[derive(Clone, PartialEq)]
        pub enum Args {
            #[hint(tag = 2)]
            DefaultAccountState(DefaultAccountStateArgs),
            #[hint(tag = 3)]
            InterestBearingMint(InterestBearingMintInitializeArgs),
            #[hint(tag = 4)]
            MetadataPointer(MetadataPointerInitializeArgs),
            #[hint(tag = 5)]
            GroupPointer(GroupPointerInitializeArgs),
            #[hint(tag = 6)]
            GroupMemberPointer(GroupMemberPointerInitializeArgs),
            #[hint(tag = 7)]
            TransferHook(TransferHookInitializeArgs),
        }
    }

    #[shipstern]
    #[derive(Clone, PartialEq)]
    pub struct Update {
        pub accounts: super::UpdateAccounts,

        #[hint(oneof = "update::Args", tags = "2, 3, 4, 5, 6, 7")]
        pub args: Option<update::Args>,
    }

    pub mod update {
        use super::{super::*, shipstern};

        /// The instruction data, typed by the extension it updates.
        #[shipstern(oneof)]
        #[derive(Clone, PartialEq)]
        pub enum Args {
            #[hint(tag = 2)]
            DefaultAccountState(DefaultAccountStateArgs),
            #[hint(tag = 3)]
            InterestBearingMint(InterestBearingMintUpdateRateArgs),
            #[hint(tag = 4)]
            MetadataPointer(MetadataPointerUpdateArgs),
            #[hint(tag = 5)]
            GroupPointer(GroupPointerUpdateArgs),
            #[hint(tag = 6)]
            GroupMemberPointer(GroupMemberPointerUpdateArgs),
            #[hint(tag = 7)]
            TransferHook(TransferHookUpdateArgs),
        }
    }

    #[shipstern]
    #[derive(Clone, PartialEq)]
    pub struct Enable {
        pub accounts: super::EnableAccounts,
    }

    #[shipstern]
    #[derive(Clone, PartialEq)]
    pub struct Disable {
        pub accounts: super::DisableAccounts,
    }

    #[shipstern(oneof)]
    #[derive(Clone, PartialEq)]
    pub enum Instruction {
        #[hint(tag = 2)]
        Initialize(Initialize),
        #[hint(tag = 3)]
        Update(Update),
        #[hint(tag = 4)]
        Enable(Enable),
        #[hint(tag = 5)]
        Disable(Disable),
    }
}

impl CommonExtensionInstructions {
    pub fn try_parse_extension_instruction(
        extension: ExtensionWithCommonInstruction,
        ix: &InstructionUpdate,
    ) -> Result<Self> {
        // The extension's own instruction type byte, followed by that instruction's data.
        let data = &ix.data[1..];
        let ix_type: u8 = decode_extension_ix_type(data)?;
        let accounts_len = ix.accounts.len();

        use common_extension_instructions as oneof;

        let msg = match ExtensionWithCommonInstruction::get_instructions_supported(&extension) {
            InstructionSupported::InitAndUpdate => match ix_type {
                0 => {
                    check_min_accounts_req(accounts_len, 1)?;
                    CommonExtensionInstructions {
                        extension: extension as i32,
                        instruction: Some(oneof::Instruction::Initialize(oneof::Initialize {
                            accounts: ExtInitializeAccounts {
                                mint: crate::Pubkey::new(ix.accounts[0].0),
                            },
                            args: Some(initialize_args(extension, data)?),
                        })),
                    }
                },
                1 => {
                    check_min_accounts_req(accounts_len, 2)?;
                    CommonExtensionInstructions {
                        extension: extension as i32,
                        instruction: Some(oneof::Instruction::Update(oneof::Update {
                            accounts: UpdateAccounts {
                                mint: crate::Pubkey::new(ix.accounts[0].0),
                                extension_authority: crate::Pubkey::new(ix.accounts[1].0),
                                multisig_signers: ix.accounts[2..]
                                    .iter()
                                    .map(|a| crate::Pubkey::new(a.0))
                                    .collect(),
                            },
                            args: Some(update_args(extension, data)?),
                        })),
                    }
                },
                _ => return Err(Error::new("Invalid instruction")),
            },

            InstructionSupported::EnableAndDisable => match ix_type {
                0 => {
                    check_min_accounts_req(accounts_len, 2)?;
                    CommonExtensionInstructions {
                        extension: extension as i32,
                        instruction: Some(oneof::Instruction::Enable(oneof::Enable {
                            accounts: EnableAccounts {
                                account: crate::Pubkey::new(ix.accounts[0].0),
                                owner: crate::Pubkey::new(ix.accounts[1].0),
                                multisig_signers: ix.accounts[2..]
                                    .iter()
                                    .map(|a| crate::Pubkey::new(a.0))
                                    .collect(),
                            },
                        })),
                    }
                },
                1 => {
                    check_min_accounts_req(accounts_len, 2)?;
                    CommonExtensionInstructions {
                        extension: extension as i32,
                        instruction: Some(oneof::Instruction::Disable(oneof::Disable {
                            accounts: DisableAccounts {
                                account: crate::Pubkey::new(ix.accounts[0].0),
                                owner: crate::Pubkey::new(ix.accounts[1].0),
                                multisig_signers: ix.accounts[2..]
                                    .iter()
                                    .map(|a| crate::Pubkey::new(a.0))
                                    .collect(),
                            },
                        })),
                    }
                },
                _ => return Err(Error::new("Invalid instruction")),
            },
        };

        Ok(msg)
    }
}

/// Decodes extension instruction data with Token-2022's own layout type. Like the program, it
/// rejects data whose length is not exactly the layout's.
fn decode<T: bytemuck::Pod>(data: &[u8]) -> Result<&T> {
    decode_instruction_data(data).parse_err("Error decoding token extension instruction data")
}

fn default_account_state_args(data: &[u8]) -> Result<DefaultAccountStateArgs> {
    let (_, state) = default_account_state::instruction::decode_instruction(data)
        .parse_err("Error decoding default account state instruction data")?;

    let state = match state {
        SplAccountState::Uninitialized => AccountState::Uninitialized,
        SplAccountState::Initialized => AccountState::Initialized,
        SplAccountState::Frozen => AccountState::Frozen,
    };

    Ok(DefaultAccountStateArgs {
        state: state as i32,
    })
}

fn initialize_args(
    extension: ExtensionWithCommonInstruction,
    data: &[u8],
) -> Result<common_extension_instructions::initialize::Args> {
    use common_extension_instructions::initialize::Args;
    use ExtensionWithCommonInstruction as Extension;

    let args = match extension {
        Extension::DefaultAccountState => {
            Args::DefaultAccountState(default_account_state_args(data)?)
        },

        Extension::InterestBearingMint => {
            let data =
                decode::<interest_bearing_mint::instruction::InitializeInstructionData>(data)?;

            Args::InterestBearingMint(InterestBearingMintInitializeArgs {
                rate_authority: data.rate_authority.get().map(|k| Pubkey::new(k.to_bytes())),
                rate: i16::from(data.rate).into(),
            })
        },

        Extension::MetadataPointer => {
            let data = decode::<metadata_pointer::instruction::InitializeInstructionData>(data)?;

            Args::MetadataPointer(MetadataPointerInitializeArgs {
                authority: data.authority.get().map(|k| Pubkey::new(k.to_bytes())),
                metadata_address: data
                    .metadata_address
                    .get()
                    .map(|k| Pubkey::new(k.to_bytes())),
            })
        },

        Extension::GroupPointer => {
            let data = decode::<group_pointer::instruction::InitializeInstructionData>(data)?;

            Args::GroupPointer(GroupPointerInitializeArgs {
                authority: data.authority.get().map(|k| Pubkey::new(k.to_bytes())),
                group_address: data.group_address.get().map(|k| Pubkey::new(k.to_bytes())),
            })
        },

        Extension::GroupMemberPointer => {
            let data =
                decode::<group_member_pointer::instruction::InitializeInstructionData>(data)?;

            Args::GroupMemberPointer(GroupMemberPointerInitializeArgs {
                authority: data.authority.get().map(|k| Pubkey::new(k.to_bytes())),
                member_address: data.member_address.get().map(|k| Pubkey::new(k.to_bytes())),
            })
        },

        Extension::TransferHook => {
            let data = decode::<transfer_hook::instruction::InitializeInstructionData>(data)?;

            Args::TransferHook(TransferHookInitializeArgs {
                authority: data.authority.get().map(|k| Pubkey::new(k.to_bytes())),
                program_id: data.program_id.get().map(|k| Pubkey::new(k.to_bytes())),
            })
        },

        Extension::CpiGuard | Extension::MemoTransfer => {
            return Err(Error::new("Invalid instruction"));
        },
    };

    Ok(args)
}

fn update_args(
    extension: ExtensionWithCommonInstruction,
    data: &[u8],
) -> Result<common_extension_instructions::update::Args> {
    use common_extension_instructions::update::Args;
    use ExtensionWithCommonInstruction as Extension;

    let args = match extension {
        Extension::DefaultAccountState => {
            Args::DefaultAccountState(default_account_state_args(data)?)
        },

        Extension::InterestBearingMint => {
            let rate = decode::<interest_bearing_mint::BasisPoints>(data)?;

            Args::InterestBearingMint(InterestBearingMintUpdateRateArgs {
                rate: i16::from(*rate).into(),
            })
        },

        Extension::MetadataPointer => {
            let data = decode::<metadata_pointer::instruction::UpdateInstructionData>(data)?;

            Args::MetadataPointer(MetadataPointerUpdateArgs {
                metadata_address: data
                    .metadata_address
                    .get()
                    .map(|k| Pubkey::new(k.to_bytes())),
            })
        },

        Extension::GroupPointer => {
            let data = decode::<group_pointer::instruction::UpdateInstructionData>(data)?;

            Args::GroupPointer(GroupPointerUpdateArgs {
                group_address: data.group_address.get().map(|k| Pubkey::new(k.to_bytes())),
            })
        },

        Extension::GroupMemberPointer => {
            let data = decode::<group_member_pointer::instruction::UpdateInstructionData>(data)?;

            Args::GroupMemberPointer(GroupMemberPointerUpdateArgs {
                member_address: data.member_address.get().map(|k| Pubkey::new(k.to_bytes())),
            })
        },

        Extension::TransferHook => {
            let data = decode::<transfer_hook::instruction::UpdateInstructionData>(data)?;

            Args::TransferHook(TransferHookUpdateArgs {
                program_id: data.program_id.get().map(|k| Pubkey::new(k.to_bytes())),
            })
        },

        Extension::CpiGuard | Extension::MemoTransfer => {
            return Err(Error::new("Invalid instruction"));
        },
    };

    Ok(args)
}
