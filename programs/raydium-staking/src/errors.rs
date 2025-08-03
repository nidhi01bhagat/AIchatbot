use anchor_lang::prelude::*;

#[error_code]
pub enum StakingError {
    #[msg("Program is currently paused")]
    ProgramPaused,
    
    #[msg("Unauthorized access")]
    Unauthorized,
    
    #[msg("Invalid NFT mint provided")]
    InvalidNftMint,
    
    #[msg("NFT is not staked")]
    NftNotStaked,
    
    #[msg("Invalid position account")]
    InvalidPositionAccount,
    
    #[msg("Invalid pool state")]
    InvalidPoolState,
    
    #[msg("Position account mismatch")]
    PositionAccountMismatch,
    
    #[msg("Pool state mismatch")]
    PoolStateMismatch,
    
    #[msg("Invalid token mint")]
    InvalidTokenMint,
    
    #[msg("Invalid vault authority")]
    InvalidVaultAuthority,
    
    #[msg("Fee collection failed")]
    FeeCollectionFailed,
    
    #[msg("NFT transfer failed")]
    NftTransferFailed,
    
    #[msg("Invalid tick array")]
    InvalidTickArray,
    
    #[msg("Insufficient tick arrays provided")]
    InsufficientTickArrays,
    
    #[msg("CPI call failed")]
    CpiCallFailed,
    
    #[msg("Math overflow")]
    MathOverflow,
    
    #[msg("Invalid admin account")]
    InvalidAdminAccount,
    
    #[msg("Position has no fees to collect")]
    NoFeesToCollect,
    
    #[msg("Invalid Raydium program ID")]
    InvalidRaydiumProgram,
    
    #[msg("Account deserialization failed")]
    DeserializationFailed,
}