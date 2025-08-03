use anchor_lang::prelude::*;
use crate::{errors::StakingError, raydium::*};

/// Calculate tick array addresses needed for a position
pub fn calculate_tick_arrays(
    pool_id: &Pubkey,
    tick_lower: i32,
    tick_upper: i32,
    tick_spacing: u16,
) -> Result<Vec<Pubkey>> {
    let mut tick_arrays = Vec::new();
    
    // Calculate the tick array indices
    let tick_array_lower = tick_lower / (tick_spacing as i32 * 88);
    let tick_array_upper = tick_upper / (tick_spacing as i32 * 88);
    
    // Add tick arrays for the range
    for i in tick_array_lower..=tick_array_upper {
        let tick_array_seeds = &[
            b"tick_array",
            pool_id.as_ref(),
            &i.to_le_bytes(),
        ];
        
        let (tick_array_pda, _) = Pubkey::find_program_address(
            tick_array_seeds,
            &RAYDIUM_CLMM_PROGRAM_ID,
        );
        
        tick_arrays.push(tick_array_pda);
    }
    
    Ok(tick_arrays)
}

/// Validate that all required tick arrays are provided
pub fn validate_required_tick_arrays(
    remaining_accounts: &[AccountInfo],
    required_tick_arrays: &[Pubkey],
) -> Result<()> {
    require!(
        remaining_accounts.len() >= required_tick_arrays.len(),
        StakingError::InsufficientTickArrays
    );
    
    for (i, required_tick_array) in required_tick_arrays.iter().enumerate() {
        require!(
            remaining_accounts[i].key() == *required_tick_array,
            StakingError::InvalidTickArray
        );
    }
    
    Ok(())
}

/// Get position PDA address for a given NFT mint
pub fn get_position_pda(nft_mint: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[b"position", nft_mint.as_ref()],
        &RAYDIUM_CLMM_PROGRAM_ID,
    )
}

/// Get pool state PDA address
pub fn get_pool_pda(
    amm_config: &Pubkey,
    token_mint_0: &Pubkey,
    token_mint_1: &Pubkey,
) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[
            b"pool",
            amm_config.as_ref(),
            token_mint_0.as_ref(),
            token_mint_1.as_ref(),
        ],
        &RAYDIUM_CLMM_PROGRAM_ID,
    )
}

/// Validate that an NFT is a valid Raydium CLMM position NFT
pub fn validate_raydium_position_nft(
    nft_mint: &Pubkey,
    position_account: &AccountInfo,
) -> Result<bool> {
    // Check if the position account matches the expected PDA
    let (expected_position_pda, _) = get_position_pda(nft_mint);
    
    if position_account.key() != expected_position_pda {
        return Ok(false);
    }
    
    // Additional validation could include:
    // - Checking the position account's owner
    // - Validating the position account data structure
    // - Ensuring the NFT mint matches the position's nft_mint field
    
    Ok(true)
}

/// Convert token amounts based on decimals
pub fn convert_token_amount(amount: u64, from_decimals: u8, to_decimals: u8) -> Result<u64> {
    if from_decimals == to_decimals {
        return Ok(amount);
    }
    
    if from_decimals > to_decimals {
        let divisor = 10u64.pow((from_decimals - to_decimals) as u32);
        Ok(amount / divisor)
    } else {
        let multiplier = 10u64.pow((to_decimals - from_decimals) as u32);
        amount.checked_mul(multiplier).ok_or(StakingError::MathOverflow)
    }
}

/// Calculate fees earned by a position (simplified calculation)
pub fn calculate_position_fees(
    liquidity: u128,
    fee_growth_inside_0: u128,
    fee_growth_inside_1: u128,
    fee_growth_inside_0_last: u128,
    fee_growth_inside_1_last: u128,
) -> Result<(u64, u64)> {
    let fee_0 = liquidity
        .checked_mul(fee_growth_inside_0.saturating_sub(fee_growth_inside_0_last))
        .ok_or(StakingError::MathOverflow)?
        / (2u128.pow(64));
    
    let fee_1 = liquidity
        .checked_mul(fee_growth_inside_1.saturating_sub(fee_growth_inside_1_last))
        .ok_or(StakingError::MathOverflow)?
        / (2u128.pow(64));
    
    Ok((fee_0 as u64, fee_1 as u64))
}

/// Validate token ordering (Raydium uses lexicographic ordering)
pub fn validate_token_ordering(token_a: &Pubkey, token_b: &Pubkey) -> bool {
    token_a.to_bytes() < token_b.to_bytes()
}

/// Get the correct token order for Raydium
pub fn get_ordered_tokens(token_a: &Pubkey, token_b: &Pubkey) -> (Pubkey, Pubkey) {
    if validate_token_ordering(token_a, token_b) {
        (*token_a, *token_b)
    } else {
        (*token_b, *token_a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_token_ordering() {
        let token_a = Pubkey::new_unique();
        let token_b = Pubkey::new_unique();
        
        let (ordered_a, ordered_b) = get_ordered_tokens(&token_a, &token_b);
        assert!(validate_token_ordering(&ordered_a, &ordered_b));
    }
    
    #[test]
    fn test_convert_token_amount() {
        // Test same decimals
        assert_eq!(convert_token_amount(1000, 6, 6).unwrap(), 1000);
        
        // Test conversion down
        assert_eq!(convert_token_amount(1000000, 6, 3).unwrap(), 1000);
        
        // Test conversion up
        assert_eq!(convert_token_amount(1000, 3, 6).unwrap(), 1000000);
    }
}