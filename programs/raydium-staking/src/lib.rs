use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{self, Mint, Token, TokenAccount, Transfer},
};
use solana_program::{
    program::{invoke, invoke_signed},
    system_instruction,
};

declare_id!("StakeProgramIDPlaceholder111111111111111111");

pub mod errors;
pub mod instructions;
pub mod state;
pub mod raydium;
pub mod utils;

use errors::*;
use instructions::*;
use state::*;

#[program]
pub mod raydium_staking {
    use super::*;

    /// Initialize the staking program
    pub fn initialize(ctx: Context<Initialize>, admin: Pubkey) -> Result<()> {
        instructions::initialize(ctx, admin)
    }

    /// Stake a Raydium CLMM position NFT
    pub fn stake_nft(ctx: Context<StakeNft>) -> Result<()> {
        instructions::stake_nft(ctx)
    }

    /// Unstake NFT and collect all accumulated fees to admin accounts
    pub fn unstake_nft(ctx: Context<UnstakeNft>) -> Result<()> {
        instructions::unstake_nft(ctx)
    }

    /// Emergency admin functions
    pub fn emergency_withdraw(ctx: Context<EmergencyWithdraw>) -> Result<()> {
        instructions::emergency_withdraw(ctx)
    }
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init,
        payer = payer,
        space = 8 + StakingState::INIT_SPACE,
        seeds = [b"staking_state"],
        bump
    )]
    pub staking_state: Account<'info, StakingState>,
    
    #[account(mut)]
    pub payer: Signer<'info>,
    
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct StakeNft<'info> {
    #[account(
        mut,
        seeds = [b"staking_state"],
        bump = staking_state.bump
    )]
    pub staking_state: Account<'info, StakingState>,

    #[account(
        init,
        payer = user,
        space = 8 + StakeAccount::INIT_SPACE,
        seeds = [b"stake_account", nft_mint.key().as_ref()],
        bump
    )]
    pub stake_account: Account<'info, StakeAccount>,

    #[account(
        init,
        payer = user,
        associated_token::mint = nft_mint,
        associated_token::authority = vault_authority,
    )]
    pub vault_nft_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        associated_token::mint = nft_mint,
        associated_token::authority = user,
    )]
    pub user_nft_account: Account<'info, TokenAccount>,

    /// CHECK: This is the vault authority PDA
    #[account(
        seeds = [b"vault_authority"],
        bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    pub nft_mint: Account<'info, Mint>,
    
    #[account(mut)]
    pub user: Signer<'info>,
    
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct UnstakeNft<'info> {
    #[account(
        mut,
        seeds = [b"staking_state"],
        bump = staking_state.bump
    )]
    pub staking_state: Account<'info, StakingState>,

    #[account(
        mut,
        seeds = [b"stake_account", nft_mint.key().as_ref()],
        bump = stake_account.bump,
        close = user
    )]
    pub stake_account: Account<'info, StakeAccount>,

    #[account(
        mut,
        associated_token::mint = nft_mint,
        associated_token::authority = vault_authority,
    )]
    pub vault_nft_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        associated_token::mint = nft_mint,
        associated_token::authority = user,
    )]
    pub user_nft_account: Account<'info, TokenAccount>,

    /// CHECK: This is the vault authority PDA
    #[account(
        seeds = [b"vault_authority"],
        bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    pub nft_mint: Account<'info, Mint>,
    
    #[account(mut)]
    pub user: Signer<'info>,
    
    // Raydium CLMM accounts for fee collection
    /// CHECK: Raydium CLMM program
    #[account(address = raydium::RAYDIUM_CLMM_PROGRAM_ID)]
    pub raydium_clmm_program: UncheckedAccount<'info>,

    /// CHECK: Position account from Raydium CLMM
    #[account(mut)]
    pub position_account: UncheckedAccount<'info>,

    /// CHECK: Pool state account from Raydium CLMM
    #[account(mut)]
    pub pool_state: UncheckedAccount<'info>,

    /// CHECK: Position token account (should match NFT mint)
    #[account(mut)]
    pub position_token_account: UncheckedAccount<'info>,

    // Token vaults in the pool
    /// CHECK: Token vault A in the pool
    #[account(mut)]
    pub token_vault_a: UncheckedAccount<'info>,

    /// CHECK: Token vault B in the pool
    #[account(mut)]
    pub token_vault_b: UncheckedAccount<'info>,

    // Admin recipient accounts for fees
    #[account(
        mut,
        associated_token::mint = token_mint_a,
        associated_token::authority = staking_state.admin,
    )]
    pub admin_token_account_a: Account<'info, TokenAccount>,

    #[account(
        mut,
        associated_token::mint = token_mint_b,
        associated_token::authority = staking_state.admin,
    )]
    pub admin_token_account_b: Account<'info, TokenAccount>,

    pub token_mint_a: Account<'info, Mint>,
    pub token_mint_b: Account<'info, Mint>,

    // Standard programs
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,

    // Remaining accounts for tick arrays (dynamic)
    // These will be passed as remaining_accounts
}

#[derive(Accounts)]
pub struct EmergencyWithdraw<'info> {
    #[account(
        seeds = [b"staking_state"],
        bump = staking_state.bump,
        has_one = admin
    )]
    pub staking_state: Account<'info, StakingState>,

    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(
        mut,
        associated_token::mint = nft_mint,
        associated_token::authority = vault_authority,
    )]
    pub vault_nft_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        associated_token::mint = nft_mint,
        associated_token::authority = admin,
    )]
    pub admin_nft_account: Account<'info, TokenAccount>,

    /// CHECK: This is the vault authority PDA
    #[account(
        seeds = [b"vault_authority"],
        bump
    )]
    pub vault_authority: UncheckedAccount<'info>,

    pub nft_mint: Account<'info, Mint>,
    pub token_program: Program<'info, Token>,
}