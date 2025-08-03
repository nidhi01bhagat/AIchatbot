use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct StakingState {
    /// The admin authority for the staking program
    pub admin: Pubkey,
    /// Bump seed for the PDA
    pub bump: u8,
    /// Total number of staked NFTs
    pub total_staked: u64,
    /// Program pause state (for emergency)
    pub is_paused: bool,
    /// Reserved space for future upgrades
    pub reserved: [u8; 64],
}

#[account]
#[derive(InitSpace)]
pub struct StakeAccount {
    /// The NFT mint being staked
    pub nft_mint: Pubkey,
    /// The user who staked the NFT
    pub staker: Pubkey,
    /// Timestamp when NFT was staked
    pub stake_timestamp: i64,
    /// The Raydium position account associated with this NFT
    pub position_account: Pubkey,
    /// The pool state this position belongs to
    pub pool_state: Pubkey,
    /// Bump seed for the PDA
    pub bump: u8,
    /// Reserved space for future upgrades
    pub reserved: [u8; 32],
}

impl StakingState {
    pub const INIT_SPACE: usize = 32 + 1 + 8 + 1 + 64; // admin + bump + total_staked + is_paused + reserved
}

impl StakeAccount {
    pub const INIT_SPACE: usize = 32 + 32 + 8 + 32 + 32 + 1 + 32; // nft_mint + staker + timestamp + position + pool + bump + reserved
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct PositionInfo {
    /// The NFT mint of the position
    pub nft_mint: Pubkey,
    /// The pool state
    pub pool_state: Pubkey,
    /// Lower tick of the position
    pub tick_lower: i32,
    /// Upper tick of the position
    pub tick_upper: i32,
    /// Liquidity amount
    pub liquidity: u128,
    /// Fee owed in token A
    pub fee_owed_a: u64,
    /// Fee owed in token B
    pub fee_owed_b: u64,
}

/// Events emitted by the program
#[event]
pub struct NftStaked {
    pub user: Pubkey,
    pub nft_mint: Pubkey,
    pub position_account: Pubkey,
    pub pool_state: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct NftUnstaked {
    pub user: Pubkey,
    pub nft_mint: Pubkey,
    pub position_account: Pubkey,
    pub fees_collected_a: u64,
    pub fees_collected_b: u64,
    pub timestamp: i64,
}

#[event]
pub struct FeesCollected {
    pub position_account: Pubkey,
    pub admin: Pubkey,
    pub token_a_amount: u64,
    pub token_b_amount: u64,
    pub timestamp: i64,
}