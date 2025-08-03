# Raydium CLMM Integration Guide

This guide provides step-by-step instructions for integrating Raydium CLMM fee collection into your Anchor staking program.

## Quick Start

### 1. Core CPI Implementation

The heart of the integration is the `collect_position_fees` function in `instructions.rs`:

```rust
/// Collect fees from Raydium CLMM position via CPI
fn collect_position_fees(ctx: &Context<UnstakeNft>) -> Result<(u64, u64)> {
    // Get initial balances to calculate collected amounts
    let initial_balance_a = ctx.accounts.admin_token_account_a.amount;
    let initial_balance_b = ctx.accounts.admin_token_account_b.amount;
    
    // Prepare CPI accounts for Raydium collect_fees
    let collect_fees_accounts = CollectFeesAccounts {
        position_authority: ctx.accounts.vault_authority.key,      // Your PDA
        position_account: ctx.accounts.position_account.key,       // Raydium position
        position_token_account: ctx.accounts.vault_nft_account.key, // NFT in vault
        pool_state: ctx.accounts.pool_state.key,                   // Raydium pool
        token_vault_0: ctx.accounts.token_vault_a.key,            // Pool's token A vault
        token_vault_1: ctx.accounts.token_vault_b.key,            // Pool's token B vault
        recipient_token_account_0: ctx.accounts.admin_token_account_a.key, // Admin's A account
        recipient_token_account_1: ctx.accounts.admin_token_account_b.key, // Admin's B account
        token_program: ctx.accounts.token_program.key,
    };
    
    // Create the collect_fees instruction
    let collect_fees_ix = create_collect_fees_instruction(
        ctx.accounts.raydium_clmm_program.key,
        &collect_fees_accounts,
        u64::MAX, // Collect all available fees for token A
        u64::MAX, // Collect all available fees for token B
    );
    
    // Execute CPI with proper signer seeds
    let vault_authority_bump = ctx.bumps.vault_authority;
    let vault_authority_seeds = &[b"vault_authority", &[vault_authority_bump]];
    let signer_seeds = &[&vault_authority_seeds[..]];
    
    invoke_signed(&collect_fees_ix, &account_infos, signer_seeds)?;
    
    // Calculate and return collected amounts
    // ... (implementation details in full code)
}
```

### 2. Account Validation

**Critical**: Always validate Raydium accounts before CPI:

```rust
// Validate position matches NFT
let position_data = ctx.accounts.position_account.data.borrow();
let position_state = deserialize_position_state(&position_data)?;

require!(
    validate_position_nft(&position_state, &ctx.accounts.nft_mint.key()),
    StakingError::PositionAccountMismatch
);

// Validate position belongs to correct pool
require!(
    validate_position_pool(&position_state, &ctx.accounts.pool_state.key()),
    StakingError::PoolStateMismatch
);

// Validate token mints match pool
let pool_data = ctx.accounts.pool_state.data.borrow();
let pool_state = deserialize_pool_state(&pool_data)?;

require!(
    pool_state.token_mint_0 == ctx.accounts.token_mint_a.key() ||
    pool_state.token_mint_0 == ctx.accounts.token_mint_b.key(),
    StakingError::InvalidTokenMint
);
```

### 3. Tick Array Calculation

**Essential**: Provide correct tick arrays as remaining accounts:

```typescript
// Client-side tick array calculation
function calculateRequiredTickArrays(
  poolId: PublicKey,
  tickLower: number,
  tickUpper: number,
  tickSpacing: number
): PublicKey[] {
  const TICK_ARRAY_SIZE = 88;
  const tickArrays: PublicKey[] = [];
  
  const tickArrayLower = Math.floor(tickLower / (tickSpacing * TICK_ARRAY_SIZE));
  const tickArrayUpper = Math.floor(tickUpper / (tickSpacing * TICK_ARRAY_SIZE));

  for (let i = tickArrayLower; i <= tickArrayUpper; i++) {
    const [tickArrayPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("tick_array"),
        poolId.toBuffer(),
        Buffer.from(i.toString()),
      ],
      RAYDIUM_CLMM_PROGRAM_ID
    );
    tickArrays.push(tickArrayPda);
  }

  return tickArrays;
}
```

## Complete Integration Checklist

### ✅ Account Setup

1. **Program PDAs**:
   - `staking_state`: `["staking_state"]`
   - `vault_authority`: `["vault_authority"]`
   - `stake_account`: `["stake_account", nft_mint]`

2. **Raydium Account Discovery**:
   ```typescript
   // Position PDA
   const [positionPda] = PublicKey.findProgramAddressSync(
     [Buffer.from("position"), nftMint.toBuffer()],
     RAYDIUM_CLMM_PROGRAM_ID
   );
   
   // Pool PDA (requires amm_config)
   const [poolPda] = PublicKey.findProgramAddressSync(
     [
       Buffer.from("pool"),
       ammConfig.toBuffer(),
       tokenMint0.toBuffer(),
       tokenMint1.toBuffer(),
     ],
     RAYDIUM_CLMM_PROGRAM_ID
   );
   ```

3. **Token Accounts**:
   - User NFT account
   - Vault NFT account (owned by `vault_authority`)
   - Admin token accounts for both tokens in the pair

### ✅ Client Transaction Structure

```typescript
const tx = await program.methods
  .unstakeNft()
  .accounts({
    // Your program accounts
    stakingState: stakingStatePda,
    stakeAccount: stakeAccountPda,
    vaultNftAccount: vaultNftAccount,
    userNftAccount: userNftAccount,
    vaultAuthority: vaultAuthorityPda,
    nftMint: nftMint,
    user: user.publicKey,
    
    // Raydium CLMM accounts
    raydiumClmmProgram: RAYDIUM_CLMM_PROGRAM_ID,
    positionAccount: positionPda,
    poolState: poolPda,
    positionTokenAccount: vaultNftAccount, // Same as vault NFT account
    tokenVaultA: poolTokenVaultA,
    tokenVaultB: poolTokenVaultB,
    
    // Admin recipient accounts
    adminTokenAccountA: adminTokenAccountA,
    adminTokenAccountB: adminTokenAccountB,
    tokenMintA: tokenMintA,
    tokenMintB: tokenMintB,
    
    // Standard programs
    tokenProgram: TOKEN_PROGRAM_ID,
    associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
    systemProgram: SystemProgram.programId,
  })
  .remainingAccounts(
    tickArrays.map(pubkey => ({
      pubkey,
      isWritable: false,
      isSigner: false,
    }))
  )
  .signers([user])
  .rpc();
```

## Common Pitfalls & Solutions

### 🚨 Pitfall 1: Signer Authority

**Problem**: Vault authority is a PDA but needs to sign for Raydium CPI.

**Solution**: Use `invoke_signed` with correct seeds:
```rust
let vault_authority_seeds = &[b"vault_authority", &[vault_authority_bump]];
let signer_seeds = &[&vault_authority_seeds[..]];
invoke_signed(&collect_fees_ix, &account_infos, signer_seeds)
```

### 🚨 Pitfall 2: Missing Tick Arrays

**Problem**: Raydium requires tick arrays but they're not obvious.

**Solution**: Calculate all required tick arrays and pass as `remaining_accounts`:
```rust
// In your instruction handler
require!(
    !ctx.remaining_accounts.is_empty(),
    StakingError::InsufficientTickArrays
);

// Add remaining accounts to CPI
for remaining_account in ctx.remaining_accounts.iter() {
    account_infos.push(remaining_account.to_account_info());
}
```

### 🚨 Pitfall 3: Token Ordering

**Problem**: Raydium uses lexicographic token ordering (token A < token B).

**Solution**: Always order tokens correctly:
```rust
pub fn get_ordered_tokens(token_a: &Pubkey, token_b: &Pubkey) -> (Pubkey, Pubkey) {
    if token_a.to_bytes() < token_b.to_bytes() {
        (*token_a, *token_b)
    } else {
        (*token_b, *token_a)
    }
}
```

### 🚨 Pitfall 4: Account Data Deserialization

**Problem**: Reading Raydium account data without proper size checks.

**Solution**: Safe deserialization with validation:
```rust
pub fn deserialize_position_state(data: &[u8]) -> Result<PositionState> {
    if data.len() < PositionState::LEN {
        return err!(StakingError::DeserializationFailed);
    }
    let position_state = unsafe { &*(data.as_ptr() as *const PositionState) };
    Ok(*position_state)
}
```

### 🚨 Pitfall 5: Incorrect Account Relationships

**Problem**: Position account doesn't match the NFT or pool.

**Solution**: Validate all relationships:
```rust
// Validate NFT matches position
require!(
    position_state.nft_mint == nft_mint.key(),
    StakingError::PositionAccountMismatch
);

// Validate position belongs to pool
require!(
    position_state.pool_id == pool_state.key(),
    StakingError::PoolStateMismatch
);

// Validate token vaults match pool
require!(
    pool_state.token_vault_0 == token_vault_a.key(),
    StakingError::InvalidTokenMint
);
```

## Testing Strategy

### 1. Unit Tests
```bash
# Test individual functions
anchor test --skip-local-validator
```

### 2. Integration Tests with Mainnet Fork
```bash
# Start validator with Raydium accounts
solana-test-validator \
    --clone CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK \
    --clone [specific-position-account] \
    --clone [specific-pool-account] \
    --reset

# Run tests
anchor test --skip-local-validator
```

### 3. Devnet Testing
```bash
# Deploy to devnet
anchor deploy --provider.cluster devnet

# Test with real Raydium positions on devnet
```

## Error Handling

Implement comprehensive error handling for all failure scenarios:

```rust
#[error_code]
pub enum StakingError {
    #[msg("Position account mismatch")]
    PositionAccountMismatch,
    #[msg("Pool state mismatch")]
    PoolStateMismatch,
    #[msg("Insufficient tick arrays provided")]
    InsufficientTickArrays,
    #[msg("Fee collection failed")]
    FeeCollectionFailed,
    #[msg("CPI call failed")]
    CpiCallFailed,
    // ... more errors
}
```

## Production Deployment

### Pre-deployment Checklist

- [ ] Update `declare_id!` with actual program ID
- [ ] Set correct admin public key
- [ ] Verify Raydium CLMM program ID is correct
- [ ] Test with mainnet-forked validator
- [ ] Audit all PDA derivations
- [ ] Test emergency withdrawal functions
- [ ] Verify tick array calculation logic
- [ ] Test with various position types (different tick ranges)
- [ ] Ensure proper error handling for all edge cases
- [ ] Verify fee collection goes to correct admin accounts

### Monitoring

After deployment, monitor for:
- Successful fee collections
- CPI call failures
- Unexpected account mismatches
- Tick array calculation errors

## Support

For issues with this integration:
1. Check account derivations match Raydium's exactly
2. Verify tick arrays are calculated correctly
3. Ensure token ordering is lexicographic
4. Validate all account relationships before CPI
5. Test with actual Raydium positions on devnet first

## Advanced Features

### Dynamic Fee Distribution
```rust
// Split fees between admin and users
let admin_share = collected_fees * admin_percentage / 100;
let user_share = collected_fees - admin_share;
```

### Multiple Pool Support
```rust
// Support different pool types
match pool_state.tick_spacing {
    1 => handle_tick_spacing_1(ctx),
    8 => handle_tick_spacing_8(ctx),
    64 => handle_tick_spacing_64(ctx),
    _ => return err!(StakingError::UnsupportedPool),
}
```

### Batch Operations
```rust
// Unstake multiple NFTs in one transaction
pub fn batch_unstake_nfts(
    ctx: Context<BatchUnstakeNfts>,
    nft_mints: Vec<Pubkey>
) -> Result<()>
```

This integration guide provides everything needed to successfully implement Raydium CLMM fee collection in your Anchor staking program. The key is careful account validation, proper PDA derivation, and correct tick array calculation.