#!/bin/bash

set -e

echo "🚀 Building Raydium CLMM Staking Program..."

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

echo -e "${YELLOW}📦 Installing dependencies...${NC}"
npm install

echo -e "${YELLOW}🔨 Building Anchor program...${NC}"
anchor build

echo -e "${YELLOW}🧪 Running type checks...${NC}"
npx tsc --noEmit

echo -e "${YELLOW}📋 Running linter...${NC}"
npm run lint

echo -e "${GREEN}✅ Build completed successfully!${NC}"
echo ""
echo "📝 Next steps:"
echo "  1. Update the program ID in lib.rs declare_id!()"
echo "  2. Set the correct admin public key"
echo "  3. Test on devnet: anchor deploy --provider.cluster devnet"
echo "  4. Run integration tests with mainnet fork"
echo ""
echo "📚 Documentation:"
echo "  - README.md: Complete program overview"
echo "  - INTEGRATION_GUIDE.md: Step-by-step integration guide"
echo "  - tests/: Comprehensive test examples"