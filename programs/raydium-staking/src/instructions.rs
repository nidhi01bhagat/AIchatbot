use anchor_lang::prelude::*;
use anchor_spl::token::{self, Transfer};
use solana_program::{
    program::invoke_signed,
    instruction::AccountMeta,
};

use crate::{
    errors::StakingError,
    state::*,
    raydium::*,
    *,
};

/// Initialize the staking program
pub fn initialize(ctx: Context<Initialize>, admin: Pubkey) -> Result<()> {
    let staking_state = &mut ctx.accounts.staking_state;
    
    staking_state.admin = admin;
    staking_state.bump = ctx.bumps.staking_state;
    staking_state.total_staked = 0;
    staking_state.is_paused = false;
    staking_state.reserved = [0; 64];
    
    msg!("Staking program initialized with admin: {}", admin);
    Ok(())
}

/// Stake a Raydium CLMM position NFT
pub fn stake_nft(ctx: Context<StakeNft>) -> Result<()> {
    let staking_state = &mut ctx.accounts.staking_state;
    let stake_account = &mut ctx.accounts.stake_account;
    
    // Check if program is paused
    require!(!staking_state.is_paused, StakingError::ProgramPaused);
    
    // Verify NFT mint has supply of 1 (is actually an NFT)
    require!(ctx.accounts.nft_mint.supply == 1, StakingError::InvalidNftMint);
    
    // Transfer NFT from user to vault
    let transfer_instruction = Transfer {
        from: ctx.accounts.user_nft_account.to_account_info(),
        to: ctx.accounts.vault_nft_account.to_account_info(),
        authority: ctx.accounts.user.to_account_info(),
    };
    
    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            transfer_instruction,
        ),
        1, // NFT amount is always 1
    )?;
    
    // Initialize stake account
    stake_account.nft_mint = ctx.accounts.nft_mint.key();
    stake_account.staker = ctx.accounts.user.key();
    stake_account.stake_timestamp = Clock::get()?.unix_timestamp;
    stake_account.bump = ctx.bumps.stake_account;
    stake_account.reserved = [0; 32];
    
    // Update staking state
    staking_state.total_staked = staking_state
        .total_staked
        .checked_add(1)
        .ok_or(StakingError::MathOverflow)?;
    
    // Emit staking event
    emit!(NftStaked {
        user: ctx.accounts.user.key(),
        nft_mint: ctx.accounts.nft_mint.key(),
        position_account: stake_account.position_account,
        pool_state: stake_account.pool_state,
        timestamp: stake_account.stake_timestamp,
    });
    
    Ok(())
}

/// Unstake NFT and collect all accumulated fees to admin accounts
/// This is the main handler that performs CPI to Raydium CLMM
pub fn unstake_nft(ctx: Context<UnstakeNft>) -> Result<()> {
    let staking_state = &mut ctx.accounts.staking_state;
    let stake_account = &ctx.accounts.stake_account;
    
    // Check if program is paused
    require!(!staking_state.is_paused, StakingError::ProgramPaused);
    
    // Verify the user is the original staker
    require!(
        stake_account.staker == ctx.accounts.user.key(),
        StakingError::Unauthorized
    );
    
    // Get position account data and validate
    let position_data = ctx.accounts.position_account.data.borrow();
    let position_state = deserialize_position_state(&position_data)?;
    
    // Validate position matches our records
    require!(
        validate_position_nft(&position_state, &ctx.accounts.nft_mint.key()),
        StakingError::PositionAccountMismatch
    );
    
    require!(
        validate_position_pool(&position_state, &ctx.accounts.pool_state.key()),
        StakingError::PoolStateMismatch
    );
    
    // Get pool state data and validate tokens
    let pool_data = ctx.accounts.pool_state.data.borrow();
    let pool_state = deserialize_pool_state(&pool_data)?;
    
    require!(
        pool_state.token_mint_0 == ctx.accounts.token_mint_a.key() ||
        pool_state.token_mint_0 == ctx.accounts.token_mint_b.key(),
        StakingError::InvalidTokenMint
    );
    
    require!(
        pool_state.token_mint_1 == ctx.accounts.token_mint_a.key() ||
        pool_state.token_mint_1 == ctx.accounts.token_mint_b.key(),
        StakingError::InvalidTokenMint
    );
    
    // Collect fees before transferring NFT back
    let fees_collected = collect_position_fees(&ctx)?;
    
    // Transfer NFT back to user
    transfer_nft_back_to_user(&ctx)?;
    
    // Update staking state
    staking_state.total_staked = staking_state
        .total_staked
        .checked_sub(1)
        .ok_or(StakingError::MathOverflow)?;
    
    // Emit unstaking event
    emit!(NftUnstaked {
        user: ctx.accounts.user.key(),
        nft_mint: ctx.accounts.nft_mint.key(),
        position_account: ctx.accounts.position_account.key(),
        fees_collected_a: fees_collected.0,
        fees_collected_b: fees_collected.1,
        timestamp: Clock::get()?.unix_timestamp,
    });
    
    Ok(())
}

/// Collect fees from Raydium CLMM position via CPI
fn collect_position_fees(ctx: &Context<UnstakeNft>) -> Result<(u64, u64)> {
    // Get initial balances to calculate collected amounts
    let initial_balance_a = ctx.accounts.admin_token_account_a.amount;
    let initial_balance_b = ctx.accounts.admin_token_account_b.amount;
    
    // Prepare CPI accounts for Raydium collect_fees
    let collect_fees_accounts = CollectFeesAccounts {
        position_authority: ctx.accounts.vault_authority.key,
        position_account: ctx.accounts.position_account.key,
        position_token_account: ctx.accounts.vault_nft_account.key,
        pool_state: ctx.accounts.pool_state.key,
        token_vault_0: ctx.accounts.token_vault_a.key,
        token_vault_1: ctx.accounts.token_vault_b.key,
        recipient_token_account_0: ctx.accounts.admin_token_account_a.key,
        recipient_token_account_1: ctx.accounts.admin_token_account_b.key,
        token_program: ctx.accounts.token_program.key,
    };
    
    // Create the collect_fees instruction
    let collect_fees_ix = create_collect_fees_instruction(
        ctx.accounts.raydium_clmm_program.key,
        &collect_fees_accounts,
        u64::MAX, // Collect all available fees for token A
        u64::MAX, // Collect all available fees for token B
    );
    
    // Prepare account infos for CPI
    let mut account_infos = vec![
        ctx.accounts.vault_authority.to_account_info(),
        ctx.accounts.position_account.to_account_info(),
        ctx.accounts.vault_nft_account.to_account_info(),
        ctx.accounts.pool_state.to_account_info(),
        ctx.accounts.token_vault_a.to_account_info(),
        ctx.accounts.token_vault_b.to_account_info(),
        ctx.accounts.admin_token_account_a.to_account_info(),
        ctx.accounts.admin_token_account_b.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
    ];
    
    // Add remaining accounts (tick arrays) if provided
    for remaining_account in ctx.remaining_accounts.iter() {
        account_infos.push(remaining_account.to_account_info());
    }
    
    // Generate signer seeds for vault authority
    let vault_authority_bump = ctx.bumps.vault_authority;
    let vault_authority_seeds = &[
        b"vault_authority",
        &[vault_authority_bump],
    ];
    let signer_seeds = &[&vault_authority_seeds[..]];
    
    // Execute CPI call to Raydium CLMM
    invoke_signed(
        &collect_fees_ix,
        &account_infos,
        signer_seeds,
    ).map_err(|_| StakingError::FeeCollectionFailed)?;
    
    // Reload accounts to get updated balances
    ctx.accounts.admin_token_account_a.reload()?;
    ctx.accounts.admin_token_account_b.reload()?;
    
    // Calculate collected amounts
    let collected_a = ctx.accounts.admin_token_account_a.amount
        .checked_sub(initial_balance_a)
        .ok_or(StakingError::MathOverflow)?;
    
    let collected_b = ctx.accounts.admin_token_account_b.amount
        .checked_sub(initial_balance_b)
        .ok_or(StakingError::MathOverflow)?;
    
    // Emit fee collection event
    emit!(FeesCollected {
        position_account: ctx.accounts.position_account.key(),
        admin: ctx.accounts.staking_state.admin,
        token_a_amount: collected_a,
        token_b_amount: collected_b,
        timestamp: Clock::get()?.unix_timestamp,
    });
    
    Ok((collected_a, collected_b))
}

/// Transfer NFT back to user after fee collection
fn transfer_nft_back_to_user(ctx: &Context<UnstakeNft>) -> Result<()> {
    let transfer_instruction = Transfer {
        from: ctx.accounts.vault_nft_account.to_account_info(),
        to: ctx.accounts.user_nft_account.to_account_info(),
        authority: ctx.accounts.vault_authority.to_account_info(),
    };
    
    // Generate signer seeds for vault authority
    let vault_authority_bump = ctx.bumps.vault_authority;
    let vault_authority_seeds = &[
        b"vault_authority",
        &[vault_authority_bump],
    ];
    let signer_seeds = &[&vault_authority_seeds[..]];
    
    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_instruction,
            signer_seeds,
        ),
        1, // NFT amount is always 1
    ).map_err(|_| StakingError::NftTransferFailed)?;
    
    Ok(())
}

/// Emergency withdrawal function for admin
pub fn emergency_withdraw(ctx: Context<EmergencyWithdraw>) -> Result<()> {
    // Transfer NFT to admin
    let transfer_instruction = Transfer {
        from: ctx.accounts.vault_nft_account.to_account_info(),
        to: ctx.accounts.admin_nft_account.to_account_info(),
        authority: ctx.accounts.vault_authority.to_account_info(),
    };
    
    // Generate signer seeds for vault authority
    let vault_authority_bump = ctx.bumps.vault_authority;
    let vault_authority_seeds = &[
        b"vault_authority",
        &[vault_authority_bump],
    ];
    let signer_seeds = &[&vault_authority_seeds[..]];
    
    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_instruction,
            signer_seeds,
        ),
        1,
    )?;
    
    msg!("Emergency withdrawal completed for NFT: {}", ctx.accounts.nft_mint.key());
    Ok(())
}

/// Helper function to validate tick arrays
pub fn validate_tick_arrays(
    remaining_accounts: &[AccountInfo],
    tick_lower: i32,
    tick_upper: i32,
    tick_spacing: u16,
) -> Result<()> {
    // Basic validation - in production you'd want more sophisticated checks
    require!(
        !remaining_accounts.is_empty(),
        StakingError::InsufficientTickArrays
    );
    
    // Additional tick array validation logic would go here
    // This is simplified for brevity
    
    Ok(())
}