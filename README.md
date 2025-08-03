# Raydium CLMM NFT Staking Program

A comprehensive Solana Anchor program that allows users to stake their Raydium CLMM position NFTs while automatically collecting trading fees to admin accounts during unstaking.

## Overview

This program implements a staking mechanism for Raydium Concentrated Liquidity Market Maker (CLMM) position NFTs. Users can stake their position NFTs, and when they unstake, the program automatically collects all accumulated trading fees and sends them to the admin's token accounts before returning the NFT to the user.

## Key Features

- **NFT Staking**: Users can stake their Raydium CLMM position NFTs
- **Automatic Fee Collection**: Fees are automatically collected via CPI to Raydium CLMM during unstaking
- **Admin Fee Management**: All collected fees go directly to admin token accounts
- **Secure Vault System**: NFTs are held in program-controlled PDAs with proper authority management
- **Event Emission**: Comprehensive events for tracking staking and fee collection activities
- **Emergency Controls**: Admin can pause the program and perform emergency withdrawals

## Architecture

### Account Relationships

```
┌─────────────────┐    ┌──────────────────┐    ┌─────────────────┐
│   User Wallet   │    │   Staking State  │    │   Admin Wallet  │
│                 │    │     (PDA)        │    │                 │
│ ┌─────────────┐ │    │ ┌──────────────┐ │    │ ┌─────────────┐ │
│ │ Position NFT│ │    │ │ Admin        │ │    │ │ Token Acc A │ │
│ │             │ │    │ │ Total Staked │ │    │ │ Token Acc B │ │
│ │             │ │    │ │ Is Paused    │ │    │ │             │ │
│ └─────────────┘ │    │ └──────────────┘ │    │ └─────────────┘ │
└─────────────────┘    └──────────────────┘    └─────────────────┘
         │                        │                        ▲
         │                        │                        │
         ▼                        ▼                        │
┌─────────────────┐    ┌──────────────────┐    ┌─────────────────┐
│ Vault Authority │    │  Stake Account   │    │ Raydium CLMM    │
│     (PDA)       │    │     (PDA)        │    │    Program      │
│                 │    │ ┌──────────────┐ │    │                 │
│ ┌─────────────┐ │    │ │ NFT Mint     │ │    │ ┌─────────────┐ │
│ │ NFT Vault   │ │    │ │ Staker       │ │    │ │ Position    │ │
│ │ Token Acc   │ │    │ │ Timestamp    │ │    │ │ Account     │ │
│ │             │ │    │ │ Position Key │ │    │ │             │ │
│ └─────────────┘ │    │ │ Pool Key     │ │    │ │ Pool State  │ │
└─────────────────┘    │ └──────────────┘ │    │ │             │ │
                       └──────────────────┘    │ └─────────────┘ │
                                               └─────────────────┘
```

### PDA Seeds

| Account | Seeds |
|---------|-------|
| `staking_state` | `["staking_state"]` |
| `vault_authority` | `["vault_authority"]` |
| `stake_account` | `["stake_account", nft_mint]` |

## Transaction Flow

### 1. Staking Flow

```mermaid
sequenceDiagram
    participant User
    participant StakingProgram
    participant TokenProgram
    participant VaultAuthority

    User->>StakingProgram: stake_nft()
    StakingProgram->>StakingProgram: Validate NFT
    StakingProgram->>TokenProgram: Transfer NFT to Vault
    TokenProgram->>VaultAuthority: NFT stored in vault
    StakingProgram->>StakingProgram: Create stake_account
    StakingProgram->>StakingProgram: Update staking_state
    StakingProgram->>User: Emit NftStaked event
```

### 2. Unstaking Flow with Fee Collection

```mermaid
sequenceDiagram
    participant User
    participant StakingProgram
    participant RaydiumCLMM
    participant AdminWallet
    participant TokenProgram

    User->>StakingProgram: unstake_nft()
    StakingProgram->>StakingProgram: Validate user authority
    StakingProgram->>StakingProgram: Validate position data
    StakingProgram->>RaydiumCLMM: CPI: collect_fees()
    RaydiumCLMM->>AdminWallet: Transfer fees to admin accounts
    StakingProgram->>TokenProgram: Transfer NFT back to user
    StakingProgram->>StakingProgram: Close stake_account
    StakingProgram->>User: Emit NftUnstaked event
```

## Core Instructions

### `initialize`

Initializes the staking program with an admin authority.

```rust
pub fn initialize(ctx: Context<Initialize>, admin: Pubkey) -> Result<()>
```

### `stake_nft`

Stakes a Raydium CLMM position NFT.

**Accounts Required:**
- `staking_state`: Program state account
- `stake_account`: New stake account (PDA)
- `vault_nft_account`: Vault token account for NFT
- `user_nft_account`: User's NFT token account
- `vault_authority`: Vault authority PDA
- `nft_mint`: The NFT mint
- `user`: User wallet (signer)

### `unstake_nft` ⭐

The main instruction that unstakes NFT and collects fees via CPI.

**Accounts Required:**
- `staking_state`: Program state account
- `stake_account`: Stake account to close
- `vault_nft_account`: Vault token account for NFT
- `user_nft_account`: User's NFT token account
- `vault_authority`: Vault authority PDA
- `nft_mint`: The NFT mint
- `user`: User wallet (signer)
- `raydium_clmm_program`: Raydium CLMM program
- `position_account`: Raydium position account
- `pool_state`: Raydium pool state
- `position_token_account`: Position token account
- `token_vault_a`: Pool's token A vault
- `token_vault_b`: Pool's token B vault
- `admin_token_account_a`: Admin's token A account
- `admin_token_account_b`: Admin's token B account
- `token_mint_a`: Token A mint
- `token_mint_b`: Token B mint

**Remaining Accounts:**
- Tick arrays (dynamic, based on position range)

## Raydium CLMM Integration

### CPI Call Structure

The program makes a Cross-Program Invocation (CPI) to Raydium CLMM's `collect_fees` instruction:

```rust
// Instruction discriminator for collect_fees
const COLLECT_FEES_DISCRIMINATOR: [u8; 8] = [0x4f, 0x3b, 0x6e, 0xa0, 0xb9, 0x49, 0x1e, 0xf8];

// CPI accounts structure
pub struct CollectFeesAccounts {
    pub position_authority: Pubkey,  // Our vault_authority PDA
    pub position_account: Pubkey,    // Raydium position account
    pub position_token_account: Pubkey, // NFT token account in vault
    pub pool_state: Pubkey,          // Raydium pool state
    pub token_vault_0: Pubkey,       // Pool's token A vault
    pub token_vault_1: Pubkey,       // Pool's token B vault
    pub recipient_token_account_0: Pubkey, // Admin's token A account
    pub recipient_token_account_1: Pubkey, // Admin's token B account
    pub token_program: Pubkey,       // SPL Token program
}
```

### Critical Account Validation

1. **Position Account Validation**
   ```rust
   let position_state = deserialize_position_state(&position_data)?;
   require!(
       validate_position_nft(&position_state, &nft_mint.key()),
       StakingError::PositionAccountMismatch
   );
   ```

2. **Pool State Validation**
   ```rust
   require!(
       validate_position_pool(&position_state, &pool_state.key()),
       StakingError::PoolStateMismatch
   );
   ```

3. **Token Mint Validation**
   ```rust
   let pool_state = deserialize_pool_state(&pool_data)?;
   require!(
       pool_state.token_mint_0 == token_mint_a.key() ||
       pool_state.token_mint_0 == token_mint_b.key(),
       StakingError::InvalidTokenMint
   );
   ```

## Common Pitfalls and Solutions

### 1. Signer Authority Issues

**Problem**: Vault authority must sign for fee collection but it's a PDA.

**Solution**: Use `invoke_signed` with proper seeds:
```rust
let vault_authority_seeds = &[b"vault_authority", &[vault_authority_bump]];
let signer_seeds = &[&vault_authority_seeds[..]];

invoke_signed(&collect_fees_ix, &account_infos, signer_seeds)
```

### 2. Remaining Accounts for Tick Arrays

**Problem**: Raydium CLMM requires tick array accounts for fee collection.

**Solution**: Calculate and provide required tick arrays:
```rust
let required_tick_arrays = calculate_tick_arrays(
    &pool_id,
    position_state.tick_lower_index,
    position_state.tick_upper_index,
    pool_state.tick_spacing,
)?;

// Pass as remaining_accounts in the transaction
```

### 3. Token Ordering

**Problem**: Raydium uses lexicographic token ordering.

**Solution**: Always order tokens correctly:
```rust
let (token_0, token_1) = get_ordered_tokens(&token_a, &token_b);
```

### 4. Account Data Deserialization

**Problem**: Reading Raydium account data safely.

**Solution**: Use safe deserialization with size checks:
```rust
pub fn deserialize_position_state(data: &[u8]) -> Result<PositionState> {
    if data.len() < PositionState::LEN {
        return err!(StakingError::DeserializationFailed);
    }
    let position_state = unsafe { &*(data.as_ptr() as *const PositionState) };
    Ok(*position_state)
}
```

## Testing

### Local Testing Setup

1. **Start Test Validator with Raydium Accounts**:
```bash
solana-test-validator \
    --clone CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK \
    --clone 675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8 \
    --reset
```

2. **Deploy Program**:
```bash
anchor build
anchor deploy
```

3. **Run Tests**:
```bash
anchor test --skip-local-validator
```

### Test Scenarios

1. **Basic Staking/Unstaking**
2. **Fee Collection Validation**
3. **Error Handling**
4. **Admin Functions**
5. **Emergency Scenarios**

## Client Integration Example

```typescript
import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { RaydiumStaking } from "../target/types/raydium_staking";

// Initialize program
const program = anchor.workspace.RaydiumStaking as Program<RaydiumStaking>;

// Unstake NFT with fee collection
async function unstakeNft(
  user: anchor.web3.Keypair,
  nftMint: anchor.web3.PublicKey,
  positionAccount: anchor.web3.PublicKey,
  poolState: anchor.web3.PublicKey,
  tokenMintA: anchor.web3.PublicKey,
  tokenMintB: anchor.web3.PublicKey,
  tickArrays: anchor.web3.PublicKey[]
) {
  const tx = await program.methods
    .unstakeNft()
    .accounts({
      stakingState: stakingStatePda,
      stakeAccount: stakeAccountPda,
      vaultNftAccount: vaultNftAccount,
      userNftAccount: userNftAccount,
      vaultAuthority: vaultAuthorityPda,
      nftMint: nftMint,
      user: user.publicKey,
      raydiumClmmProgram: RAYDIUM_CLMM_PROGRAM_ID,
      positionAccount: positionAccount,
      poolState: poolState,
      positionTokenAccount: vaultNftAccount,
      tokenVaultA: tokenVaultA,
      tokenVaultB: tokenVaultB,
      adminTokenAccountA: adminTokenAccountA,
      adminTokenAccountB: adminTokenAccountB,
      tokenMintA: tokenMintA,
      tokenMintB: tokenMintB,
      tokenProgram: TOKEN_PROGRAM_ID,
      associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      systemProgram: anchor.web3.SystemProgram.programId,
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

  return tx;
}
```

## Security Considerations

1. **Authority Validation**: Always verify the user is the original staker
2. **Account Validation**: Validate all Raydium accounts match expected values
3. **PDA Security**: Use proper seeds and bumps for all PDAs
4. **Fee Collection**: Ensure fees go to correct admin accounts
5. **Emergency Controls**: Admin can pause and perform emergency withdrawals

## Deployment Checklist

- [ ] Update program ID in `declare_id!`
- [ ] Set correct admin address
- [ ] Verify Raydium CLMM program ID
- [ ] Test with mainnet-forked validator
- [ ] Verify all account derivations
- [ ] Test emergency functions
- [ ] Audit tick array calculations
- [ ] Verify token ordering logic

## License

This program is provided as-is for educational and development purposes. Please conduct thorough testing and auditing before mainnet deployment.
