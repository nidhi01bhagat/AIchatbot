use anchor_lang::prelude::*;
use solana_program::program_pack::Pack;

/// Raydium CLMM Program ID
pub const RAYDIUM_CLMM_PROGRAM_ID: Pubkey = pubkey!("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK");

/// Discriminator for collect_fees instruction in Raydium CLMM
pub const COLLECT_FEES_DISCRIMINATOR: [u8; 8] = [0x4f, 0x3b, 0x6e, 0xa0, 0xb9, 0x49, 0x1e, 0xf8];

/// Account layout for Raydium CLMM Pool State
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct PoolState {
    /// Bump to identify PDA
    pub bump: [u8; 1],
    /// Which config the pool belongs to
    pub amm_config: Pubkey,
    /// Pool creator
    pub pool_creator: Pubkey,
    /// Token A
    pub token_mint_0: Pubkey,
    /// Token B
    pub token_mint_1: Pubkey,
    /// Token A vault
    pub token_vault_0: Pubkey,
    /// Token B vault
    pub token_vault_1: Pubkey,
    /// Pool observation account to store oracle data
    pub observation_key: Pubkey,
    /// mint0 and mint1 decimal
    pub mint_decimals: [u8; 2],
    /// The trade fee rate, denominated in hundredths of a bip (10^-6)
    pub trade_fee_rate: u64,
    /// The protocol fee rate
    pub protocol_fee_rate: u64,
    /// The liquidity currently in range
    pub liquidity: u128,
    /// The current price
    pub sqrt_price_x64: u128,
    /// The current tick
    pub tick_current: i32,
    /// The protocol fee for token_0
    pub protocol_fees_token_0: u64,
    /// The protocol fee for token_1
    pub protocol_fees_token_1: u64,
    /// The swap fee for token_0
    pub swap_fee_owed_0: u64,
    /// The swap fee for token_1
    pub swap_fee_owed_1: u64,
    /// The minimum number of ticks between initialized ticks
    pub tick_spacing: u16,
    /// Reserve space for future use
    pub fund_fees_token_0: u64,
    /// Reserve space for future use
    pub fund_fees_token_1: u64,
    /// The timestamp allowed for swap in the pool
    pub open_time: u64,
    /// Recent epoch
    pub recent_epoch: u64,
    /// Padding for alignment
    pub padding: [u64; 26],
}

/// Account layout for Raydium CLMM Position Account
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct PositionState {
    /// Bump to identify PDA
    pub bump: u8,
    /// The ID of the position represented by NFT
    pub nft_mint: Pubkey,
    /// The pool with which this position is associated
    pub pool_id: Pubkey,
    /// The lower bound tick of the position
    pub tick_lower_index: i32,
    /// The upper bound tick of the position
    pub tick_upper_index: i32,
    /// The amount of liquidity owned by this position
    pub liquidity: u128,
    /// Fee growth per unit of liquidity as of the last update to liquidity or fees owed
    pub fee_growth_inside_0_last_x64: u128,
    pub fee_growth_inside_1_last_x64: u128,
    /// The fees owed to the position owner in token0/token1
    pub token_fees_owed_0: u64,
    pub token_fees_owed_1: u64,
    /// The amount of token_0 owed to the position by tokensOwed0
    pub token_0_owed: u64,
    /// The amount of token_1 owed to the position by tokensOwed1
    pub token_1_owed: u64,
    /// padding for feature update
    pub padding: [u64; 8],
}

impl PoolState {
    pub const LEN: usize = std::mem::size_of::<Self>();
}

impl PositionState {
    pub const LEN: usize = std::mem::size_of::<Self>();
}

/// Instruction data for collect_fees
#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct CollectFeesInstruction {
    /// The maximum amount of token_0 to collect
    pub amount_0_max: u64,
    /// The maximum amount of token_1 to collect
    pub amount_1_max: u64,
}

/// Helper to create collect_fees CPI instruction
pub fn create_collect_fees_instruction(
    program_id: &Pubkey,
    accounts: &CollectFeesAccounts,
    amount_0_max: u64,
    amount_1_max: u64,
) -> solana_program::instruction::Instruction {
    let data = CollectFeesInstruction {
        amount_0_max,
        amount_1_max,
    };
    
    let mut instruction_data = COLLECT_FEES_DISCRIMINATOR.to_vec();
    instruction_data.extend_from_slice(&data.try_to_vec().unwrap());

    solana_program::instruction::Instruction {
        program_id: *program_id,
        accounts: accounts.to_account_metas(),
        data: instruction_data,
    }
}

/// Accounts required for collect_fees CPI
pub struct CollectFeesAccounts<'a> {
    /// Position owner or delegated authority
    pub position_authority: &'a Pubkey,
    /// Position account
    pub position_account: &'a Pubkey,
    /// Position token account
    pub position_token_account: &'a Pubkey,
    /// Pool state
    pub pool_state: &'a Pubkey,
    /// Token vault A
    pub token_vault_0: &'a Pubkey,
    /// Token vault B
    pub token_vault_1: &'a Pubkey,
    /// Recipient token account A
    pub recipient_token_account_0: &'a Pubkey,
    /// Recipient token account B
    pub recipient_token_account_1: &'a Pubkey,
    /// Token program
    pub token_program: &'a Pubkey,
}

impl<'a> CollectFeesAccounts<'a> {
    pub fn to_account_metas(&self) -> Vec<solana_program::instruction::AccountMeta> {
        vec![
            solana_program::instruction::AccountMeta::new_readonly(*self.position_authority, true),
            solana_program::instruction::AccountMeta::new(*self.position_account, false),
            solana_program::instruction::AccountMeta::new(*self.position_token_account, false),
            solana_program::instruction::AccountMeta::new(*self.pool_state, false),
            solana_program::instruction::AccountMeta::new(*self.token_vault_0, false),
            solana_program::instruction::AccountMeta::new(*self.token_vault_1, false),
            solana_program::instruction::AccountMeta::new(*self.recipient_token_account_0, false),
            solana_program::instruction::AccountMeta::new(*self.recipient_token_account_1, false),
            solana_program::instruction::AccountMeta::new_readonly(*self.token_program, false),
        ]
    }
}

/// Validates that a position belongs to the expected pool
pub fn validate_position_pool(position: &PositionState, pool_id: &Pubkey) -> bool {
    position.pool_id == *pool_id
}

/// Validates that the position NFT mint matches
pub fn validate_position_nft(position: &PositionState, nft_mint: &Pubkey) -> bool {
    position.nft_mint == *nft_mint
}

/// Helper to deserialize pool state
pub fn deserialize_pool_state(data: &[u8]) -> Result<PoolState> {
    if data.len() < PoolState::LEN {
        return err!(crate::errors::StakingError::DeserializationFailed);
    }
    
    let pool_state = unsafe { &*(data.as_ptr() as *const PoolState) };
    Ok(*pool_state)
}

/// Helper to deserialize position state
pub fn deserialize_position_state(data: &[u8]) -> Result<PositionState> {
    if data.len() < PositionState::LEN {
        return err!(crate::errors::StakingError::DeserializationFailed);
    }
    
    let position_state = unsafe { &*(data.as_ptr() as *const PositionState) };
    Ok(*position_state)
}