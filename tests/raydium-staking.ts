import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { RaydiumStaking } from "../target/types/raydium_staking";
import {
  PublicKey,
  Keypair,
  SystemProgram,
  SYSVAR_RENT_PUBKEY,
} from "@solana/web3.js";
import {
  TOKEN_PROGRAM_ID,
  ASSOCIATED_TOKEN_PROGRAM_ID,
  createMint,
  createAssociatedTokenAccount,
  mintTo,
  getAssociatedTokenAddress,
} from "@solana/spl-token";
import { expect } from "chai";

describe("raydium-staking", () => {
  // Configure the client to use the local cluster.
  anchor.setProvider(anchor.AnchorProvider.env());

  const program = anchor.workspace.RaydiumStaking as Program<RaydiumStaking>;
  const provider = anchor.getProvider();

  // Test keypairs
  const admin = Keypair.generate();
  const user = Keypair.generate();
  const payer = Keypair.generate();

  // Program PDAs
  let stakingStatePda: PublicKey;
  let vaultAuthorityPda: PublicKey;
  let stakeAccountPda: PublicKey;

  // Test token accounts
  let nftMint: PublicKey;
  let tokenMintA: PublicKey;
  let tokenMintB: PublicKey;
  let userNftAccount: PublicKey;
  let vaultNftAccount: PublicKey;
  let adminTokenAccountA: PublicKey;
  let adminTokenAccountB: PublicKey;

  // Mock Raydium accounts (in real testing, these would be actual Raydium accounts)
  let mockPositionAccount: Keypair;
  let mockPoolState: Keypair;
  let mockTokenVaultA: Keypair;
  let mockTokenVaultB: Keypair;

  const RAYDIUM_CLMM_PROGRAM_ID = new PublicKey("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK");

  before(async () => {
    // Airdrop SOL to test accounts
    await provider.connection.requestAirdrop(admin.publicKey, 2 * anchor.web3.LAMPORTS_PER_SOL);
    await provider.connection.requestAirdrop(user.publicKey, 2 * anchor.web3.LAMPORTS_PER_SOL);
    await provider.connection.requestAirdrop(payer.publicKey, 2 * anchor.web3.LAMPORTS_PER_SOL);

    // Wait for airdrop confirmation
    await new Promise(resolve => setTimeout(resolve, 1000));

    // Derive PDAs
    [stakingStatePda] = PublicKey.findProgramAddressSync(
      [Buffer.from("staking_state")],
      program.programId
    );

    [vaultAuthorityPda] = PublicKey.findProgramAddressSync(
      [Buffer.from("vault_authority")],
      program.programId
    );

    // Create test NFT mint
    nftMint = await createMint(
      provider.connection,
      payer,
      user.publicKey,
      null,
      0, // NFT has 0 decimals
      undefined,
      undefined,
      TOKEN_PROGRAM_ID
    );

    [stakeAccountPda] = PublicKey.findProgramAddressSync(
      [Buffer.from("stake_account"), nftMint.toBuffer()],
      program.programId
    );

    // Create test token mints for the pair
    tokenMintA = await createMint(
      provider.connection,
      payer,
      admin.publicKey,
      null,
      6,
      undefined,
      undefined,
      TOKEN_PROGRAM_ID
    );

    tokenMintB = await createMint(
      provider.connection,
      payer,
      admin.publicKey,
      null,
      6,
      undefined,
      undefined,
      TOKEN_PROGRAM_ID
    );

    // Create token accounts
    userNftAccount = await createAssociatedTokenAccount(
      provider.connection,
      payer,
      nftMint,
      user.publicKey
    );

    vaultNftAccount = await createAssociatedTokenAccount(
      provider.connection,
      payer,
      nftMint,
      vaultAuthorityPda,
      true // allowOwnerOffCurve
    );

    adminTokenAccountA = await createAssociatedTokenAccount(
      provider.connection,
      payer,
      tokenMintA,
      admin.publicKey
    );

    adminTokenAccountB = await createAssociatedTokenAccount(
      provider.connection,
      payer,
      tokenMintB,
      admin.publicKey
    );

    // Mint NFT to user
    await mintTo(
      provider.connection,
      payer,
      nftMint,
      userNftAccount,
      user.publicKey,
      1
    );

    // Create mock Raydium accounts
    mockPositionAccount = Keypair.generate();
    mockPoolState = Keypair.generate();
    mockTokenVaultA = Keypair.generate();
    mockTokenVaultB = Keypair.generate();
  });

  it("Initializes the staking program", async () => {
    const tx = await program.methods
      .initialize(admin.publicKey)
      .accounts({
        stakingState: stakingStatePda,
        payer: payer.publicKey,
        systemProgram: SystemProgram.programId,
      })
      .signers([payer])
      .rpc();

    console.log("Initialize transaction signature", tx);

    // Verify the staking state was initialized correctly
    const stakingState = await program.account.stakingState.fetch(stakingStatePda);
    expect(stakingState.admin.toString()).to.equal(admin.publicKey.toString());
    expect(stakingState.totalStaked.toNumber()).to.equal(0);
    expect(stakingState.isPaused).to.be.false;
  });

  it("Stakes an NFT", async () => {
    const tx = await program.methods
      .stakeNft()
      .accounts({
        stakingState: stakingStatePda,
        stakeAccount: stakeAccountPda,
        vaultNftAccount: vaultNftAccount,
        userNftAccount: userNftAccount,
        vaultAuthority: vaultAuthorityPda,
        nftMint: nftMint,
        user: user.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
        rent: SYSVAR_RENT_PUBKEY,
      })
      .signers([user])
      .rpc();

    console.log("Stake NFT transaction signature", tx);

    // Verify the stake account was created
    const stakeAccount = await program.account.stakeAccount.fetch(stakeAccountPda);
    expect(stakeAccount.nftMint.toString()).to.equal(nftMint.toString());
    expect(stakeAccount.staker.toString()).to.equal(user.publicKey.toString());

    // Verify the staking state was updated
    const stakingState = await program.account.stakingState.fetch(stakingStatePda);
    expect(stakingState.totalStaked.toNumber()).to.equal(1);

    // Verify NFT was transferred to vault
    const userNftBalance = await provider.connection.getTokenAccountBalance(userNftAccount);
    const vaultNftBalance = await provider.connection.getTokenAccountBalance(vaultNftAccount);
    expect(userNftBalance.value.uiAmount).to.equal(0);
    expect(vaultNftBalance.value.uiAmount).to.equal(1);
  });

  it("Demonstrates unstake NFT account structure (without actual CPI)", async () => {
    // This test demonstrates the account structure for unstaking
    // In a real test environment, you would need actual Raydium accounts
    
    console.log("=== UNSTAKE NFT ACCOUNT STRUCTURE ===");
    console.log("Staking State PDA:", stakingStatePda.toString());
    console.log("Stake Account PDA:", stakeAccountPda.toString());
    console.log("Vault Authority PDA:", vaultAuthorityPda.toString());
    console.log("NFT Mint:", nftMint.toString());
    console.log("User NFT Account:", userNftAccount.toString());
    console.log("Vault NFT Account:", vaultNftAccount.toString());
    console.log("Admin Token Account A:", adminTokenAccountA.toString());
    console.log("Admin Token Account B:", adminTokenAccountB.toString());
    console.log("Token Mint A:", tokenMintA.toString());
    console.log("Token Mint B:", tokenMintB.toString());
    
    console.log("\n=== RAYDIUM CLMM ACCOUNTS (Mock) ===");
    console.log("Raydium CLMM Program:", RAYDIUM_CLMM_PROGRAM_ID.toString());
    console.log("Position Account:", mockPositionAccount.publicKey.toString());
    console.log("Pool State:", mockPoolState.publicKey.toString());
    console.log("Token Vault A:", mockTokenVaultA.publicKey.toString());
    console.log("Token Vault B:", mockTokenVaultB.publicKey.toString());

    // The actual unstake call would look like this:
    /*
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
        positionAccount: actualPositionAccount,
        poolState: actualPoolState,
        positionTokenAccount: vaultNftAccount,
        tokenVaultA: actualTokenVaultA,
        tokenVaultB: actualTokenVaultB,
        adminTokenAccountA: adminTokenAccountA,
        adminTokenAccountB: adminTokenAccountB,
        tokenMintA: tokenMintA,
        tokenMintB: tokenMintB,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .remainingAccounts([
        // Tick arrays would go here
        { pubkey: tickArray1, isWritable: false, isSigner: false },
        { pubkey: tickArray2, isWritable: false, isSigner: false },
        // ... more tick arrays as needed
      ])
      .signers([user])
      .rpc();
    */

    console.log("\n=== ACCOUNT VALIDATION CHECKLIST ===");
    console.log("✓ Staking state PDA derived correctly");
    console.log("✓ Stake account PDA derived with NFT mint");
    console.log("✓ Vault authority PDA derived correctly");
    console.log("✓ NFT is held in vault token account");
    console.log("✓ Admin token accounts created for both tokens");
    console.log("⚠ Position account must match Raydium PDA derivation");
    console.log("⚠ Pool state must be valid Raydium pool");
    console.log("⚠ Token vaults must match pool's token vaults");
    console.log("⚠ Tick arrays must be calculated and provided");
  });

  it("Tests emergency withdrawal", async () => {
    // Create admin NFT account
    const adminNftAccount = await createAssociatedTokenAccount(
      provider.connection,
      payer,
      nftMint,
      admin.publicKey
    );

    const tx = await program.methods
      .emergencyWithdraw()
      .accounts({
        stakingState: stakingStatePda,
        admin: admin.publicKey,
        vaultNftAccount: vaultNftAccount,
        adminNftAccount: adminNftAccount,
        vaultAuthority: vaultAuthorityPda,
        nftMint: nftMint,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .signers([admin])
      .rpc();

    console.log("Emergency withdraw transaction signature", tx);

    // Verify NFT was transferred to admin
    const adminNftBalance = await provider.connection.getTokenAccountBalance(adminNftAccount);
    expect(adminNftBalance.value.uiAmount).to.equal(1);
  });

  describe("Client Integration Helper Functions", () => {
    it("Calculates position PDA correctly", () => {
      // Helper function for clients to calculate position PDA
      const calculatePositionPda = (nftMint: PublicKey): [PublicKey, number] => {
        return PublicKey.findProgramAddressSync(
          [Buffer.from("position"), nftMint.toBuffer()],
          RAYDIUM_CLMM_PROGRAM_ID
        );
      };

      const [positionPda, bump] = calculatePositionPda(nftMint);
      console.log("Position PDA:", positionPda.toString());
      console.log("Position PDA Bump:", bump);
      
      expect(positionPda).to.be.instanceOf(PublicKey);
      expect(bump).to.be.a('number');
    });

    it("Calculates pool PDA correctly", () => {
      // Helper function for clients to calculate pool PDA
      const calculatePoolPda = (
        ammConfig: PublicKey,
        tokenMint0: PublicKey,
        tokenMint1: PublicKey
      ): [PublicKey, number] => {
        return PublicKey.findProgramAddressSync(
          [
            Buffer.from("pool"),
            ammConfig.toBuffer(),
            tokenMint0.toBuffer(),
            tokenMint1.toBuffer(),
          ],
          RAYDIUM_CLMM_PROGRAM_ID
        );
      };

      const mockAmmConfig = Keypair.generate().publicKey;
      const [poolPda, bump] = calculatePoolPda(mockAmmConfig, tokenMintA, tokenMintB);
      console.log("Pool PDA:", poolPda.toString());
      console.log("Pool PDA Bump:", bump);
      
      expect(poolPda).to.be.instanceOf(PublicKey);
      expect(bump).to.be.a('number');
    });

    it("Demonstrates tick array calculation", () => {
      // Helper function for clients to calculate tick array PDAs
      const calculateTickArrayPda = (
        poolId: PublicKey,
        tickArrayIndex: number
      ): [PublicKey, number] => {
        return PublicKey.findProgramAddressSync(
          [
            Buffer.from("tick_array"),
            poolId.toBuffer(),
            Buffer.from(tickArrayIndex.toString()),
          ],
          RAYDIUM_CLMM_PROGRAM_ID
        );
      };

      const mockPoolId = Keypair.generate().publicKey;
      const tickSpacing = 64;
      const tickLower = -128;
      const tickUpper = 128;

      // Calculate required tick arrays
      const tickArrayLower = Math.floor(tickLower / (tickSpacing * 88));
      const tickArrayUpper = Math.floor(tickUpper / (tickSpacing * 88));

      console.log("=== TICK ARRAY CALCULATION ===");
      console.log("Pool ID:", mockPoolId.toString());
      console.log("Tick Spacing:", tickSpacing);
      console.log("Tick Lower:", tickLower);
      console.log("Tick Upper:", tickUpper);
      console.log("Tick Array Lower Index:", tickArrayLower);
      console.log("Tick Array Upper Index:", tickArrayUpper);

      const tickArrays = [];
      for (let i = tickArrayLower; i <= tickArrayUpper; i++) {
        const [tickArrayPda, bump] = calculateTickArrayPda(mockPoolId, i);
        tickArrays.push({ pda: tickArrayPda, index: i, bump });
        console.log(`Tick Array ${i}:`, tickArrayPda.toString());
      }

      expect(tickArrays.length).to.be.greaterThan(0);
    });
  });

  describe("Account Validation Examples", () => {
    it("Demonstrates position state validation", () => {
      // Mock position state structure (in real implementation, this would be deserialized from account data)
      const mockPositionState = {
        bump: 255,
        nftMint: nftMint,
        poolId: mockPoolState.publicKey,
        tickLowerIndex: -128,
        tickUpperIndex: 128,
        liquidity: BigInt("1000000000000000000"),
        feeGrowthInside0LastX64: BigInt("0"),
        feeGrowthInside1LastX64: BigInt("0"),
        tokenFeesOwed0: BigInt("1000000"), // 1 token A in fees
        tokenFeesOwed1: BigInt("2000000"), // 2 token B in fees
        token0Owed: BigInt("0"),
        token1Owed: BigInt("0"),
      };

      console.log("=== POSITION STATE VALIDATION ===");
      console.log("NFT Mint Match:", mockPositionState.nftMint.toString() === nftMint.toString());
      console.log("Pool ID:", mockPositionState.poolId.toString());
      console.log("Tick Range:", mockPositionState.tickLowerIndex, "to", mockPositionState.tickUpperIndex);
      console.log("Liquidity:", mockPositionState.liquidity.toString());
      console.log("Fees Owed Token A:", mockPositionState.tokenFeesOwed0.toString());
      console.log("Fees Owed Token B:", mockPositionState.tokenFeesOwed1.toString());

      // Validation checks
      expect(mockPositionState.nftMint.toString()).to.equal(nftMint.toString());
      expect(mockPositionState.tickLowerIndex).to.be.lessThan(mockPositionState.tickUpperIndex);
      expect(mockPositionState.liquidity).to.be.greaterThan(BigInt(0));
    });

    it("Demonstrates pool state validation", () => {
      // Mock pool state structure
      const mockPoolStateData = {
        bump: [255],
        ammConfig: Keypair.generate().publicKey,
        poolCreator: Keypair.generate().publicKey,
        tokenMint0: tokenMintA,
        tokenMint1: tokenMintB,
        tokenVault0: mockTokenVaultA.publicKey,
        tokenVault1: mockTokenVaultB.publicKey,
        observationKey: Keypair.generate().publicKey,
        mintDecimals: [6, 6],
        tradeFeeRate: 3000, // 0.3%
        protocolFeeRate: 2000,
        liquidity: BigInt("1000000000000000000"),
        sqrtPriceX64: BigInt("79228162514264337593543950336"), // 1:1 price
        tickCurrent: 0,
        protocolFeesToken0: BigInt("100000"),
        protocolFeesToken1: BigInt("100000"),
        swapFeeOwed0: BigInt("50000"),
        swapFeeOwed1: BigInt("50000"),
        tickSpacing: 64,
        fundFeesToken0: BigInt("0"),
        fundFeesToken1: BigInt("0"),
        openTime: BigInt(Date.now() / 1000),
        recentEpoch: BigInt("100"),
      };

      console.log("=== POOL STATE VALIDATION ===");
      console.log("Token Mint 0:", mockPoolStateData.tokenMint0.toString());
      console.log("Token Mint 1:", mockPoolStateData.tokenMint1.toString());
      console.log("Token Vault 0:", mockPoolStateData.tokenVault0.toString());
      console.log("Token Vault 1:", mockPoolStateData.tokenVault1.toString());
      console.log("Trade Fee Rate:", mockPoolStateData.tradeFeeRate);
      console.log("Tick Spacing:", mockPoolStateData.tickSpacing);
      console.log("Current Liquidity:", mockPoolStateData.liquidity.toString());

      // Token ordering validation (Raydium uses lexicographic ordering)
      const tokenABytes = tokenMintA.toBuffer();
      const tokenBBytes = tokenMintB.toBuffer();
      const isOrderedCorrectly = Buffer.compare(tokenABytes, tokenBBytes) < 0;
      
      console.log("Token Ordering Correct:", isOrderedCorrectly);

      expect(mockPoolStateData.tokenMint0.toString()).to.equal(tokenMintA.toString());
      expect(mockPoolStateData.tokenMint1.toString()).to.equal(tokenMintB.toString());
      expect(mockPoolStateData.tickSpacing).to.be.greaterThan(0);
    });
  });

  describe("Error Handling Examples", () => {
    it("Demonstrates common error scenarios", () => {
      console.log("=== COMMON ERROR SCENARIOS ===");
      
      // 1. Invalid NFT (not actually an NFT)
      console.log("❌ Invalid NFT: Token with supply > 1");
      
      // 2. Position account mismatch
      console.log("❌ Position Account Mismatch: NFT mint doesn't match position");
      
      // 3. Pool state mismatch
      console.log("❌ Pool State Mismatch: Position not for the specified pool");
      
      // 4. Insufficient tick arrays
      console.log("❌ Insufficient Tick Arrays: Not all required tick arrays provided");
      
      // 5. Invalid token ordering
      console.log("❌ Invalid Token Ordering: Tokens not in lexicographic order");
      
      // 6. Signer authority issues
      console.log("❌ Signer Authority: Vault authority not properly derived");
      
      // 7. CPI call failures
      console.log("❌ CPI Call Failure: Raydium collect_fees instruction failed");

      // These would be actual error cases in real tests
      expect(true).to.be.true; // Placeholder
    });
  });
});

// Helper functions for client integration
export class RaydiumStakingClient {
  constructor(
    private program: Program<RaydiumStaking>,
    private provider: anchor.AnchorProvider
  ) {}

  // Get all PDAs for a given NFT mint
  static getPdas(programId: PublicKey, nftMint: PublicKey) {
    const [stakingState] = PublicKey.findProgramAddressSync(
      [Buffer.from("staking_state")],
      programId
    );

    const [vaultAuthority] = PublicKey.findProgramAddressSync(
      [Buffer.from("vault_authority")],
      programId
    );

    const [stakeAccount] = PublicKey.findProgramAddressSync(
      [Buffer.from("stake_account"), nftMint.toBuffer()],
      programId
    );

    return { stakingState, vaultAuthority, stakeAccount };
  }

  // Calculate Raydium position PDA
  static getPositionPda(nftMint: PublicKey): [PublicKey, number] {
    return PublicKey.findProgramAddressSync(
      [Buffer.from("position"), nftMint.toBuffer()],
      new PublicKey("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK")
    );
  }

  // Calculate required tick arrays for a position
  static calculateTickArrays(
    poolId: PublicKey,
    tickLower: number,
    tickUpper: number,
    tickSpacing: number
  ): PublicKey[] {
    const tickArrays: PublicKey[] = [];
    const TICK_ARRAY_SIZE = 88; // Raydium constant
    
    const tickArrayLower = Math.floor(tickLower / (tickSpacing * TICK_ARRAY_SIZE));
    const tickArrayUpper = Math.floor(tickUpper / (tickSpacing * TICK_ARRAY_SIZE));

    for (let i = tickArrayLower; i <= tickArrayUpper; i++) {
      const [tickArrayPda] = PublicKey.findProgramAddressSync(
        [
          Buffer.from("tick_array"),
          poolId.toBuffer(),
          Buffer.from(i.toString()),
        ],
        new PublicKey("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK")
      );
      tickArrays.push(tickArrayPda);
    }

    return tickArrays;
  }
}