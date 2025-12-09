# 1024 Delegation Program

> 委托授权程序 - AI / 量化 / API 权限管理

---

## 📋 目录

- [概述](#概述)
- [架构设计](#架构设计)
- [账户结构](#账户结构)
- [指令详解](#指令详解)
- [权限与限制](#权限与限制)
- [使用场景](#使用场景)
- [PDA 地址推导](#pda-地址推导)
- [CPI 集成指南](#cpi-集成指南)
- [构建与部署](#构建与部署)
- [测试](#测试)
- [错误代码](#错误代码)

---

## 概述

### 程序职责

1024 Delegation Program 是 1024 DEX 的授权管理核心，用于：

| 职责 | 说明 |
|------|------|
| **API Key 授权** | 用户为 API Key 创建链上委托 |
| **AI/量化策略** | 授权交易机器人访问账户 |
| **权限控制** | 细粒度的市场/方向权限 |
| **交易限制** | 每日限额、单笔限额、亏损限额 |
| **使用统计** | 实时追踪授权使用情况 |
| **风控自动化** | 超限自动拒绝交易 |

### 部署信息

| 网络 | Program ID |
|------|-----------|
| 1024Chain Testnet | `DeLGPMaFfYBn5z8Dxv95qKmS1rB6HQXC2rvyQ8F4kUL` |
| 1024Chain Mainnet | TBD |

### 授权模型

```
┌─────────────────────────────────────────────────────────────────┐
│                    1024 Delegation Model                         │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   ┌─────────────────┐                                           │
│   │  Owner (用户)    │                                           │
│   │  0x1234...5678   │                                           │
│   └────────┬────────┘                                           │
│            │                                                    │
│            │ CreateDelegation                                   │
│            ▼                                                    │
│   ┌─────────────────────────────────────────────────────────┐  │
│   │                    Delegation PDA                        │  │
│   │  ┌─────────────────────────────────────────────────┐    │  │
│   │  │  Permissions:                                    │    │  │
│   │  │    - can_trade: true                            │    │  │
│   │  │    - can_withdraw: false                        │    │  │
│   │  │    - allowed_markets: 0b00000111 (BTC,ETH,SOL)  │    │  │
│   │  │    - allowed_sides: 0 (Both)                    │    │  │
│   │  └─────────────────────────────────────────────────┘    │  │
│   │  ┌─────────────────────────────────────────────────┐    │  │
│   │  │  Limits:                                         │    │  │
│   │  │    - daily_volume_limit: $50,000                │    │  │
│   │  │    - single_trade_limit: $5,000                 │    │  │
│   │  │    - max_loss_limit: $2,500                     │    │  │
│   │  └─────────────────────────────────────────────────┘    │  │
│   │  expires_at: 2025-12-31                                 │  │
│   │  label: "My Trading Bot #1"                             │  │
│   └────────────────────────────────┬────────────────────────┘  │
│                                    │                            │
│                                    ▼                            │
│                          ┌─────────────────┐                    │
│                          │  Delegate       │                    │
│                          │  (API Key)      │                    │
│                          │  0xABCD...EF12  │                    │
│                          └─────────────────┘                    │
│                                    │                            │
│                                    ▼                            │
│                          ┌─────────────────┐                    │
│                          │ DelegationUsage │                    │
│                          │ PDA             │                    │
│                          │                 │                    │
│                          │ daily_used: $12K│                    │
│                          │ total_loss: $800│                    │
│                          │ trade_count: 47 │                    │
│                          └─────────────────┘                    │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

---

## 架构设计

### 与 Ledger 的交互

```
┌─────────────────────────────────────────────────────────────────┐
│                       交易授权验证流程                            │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   1. API Key 发起交易请求                                        │
│                                                                 │
│   2. Ledger Program 执行交易前:                                  │
│      ┌───────────────────────────────────────────────────────┐ │
│      │  CPI: Delegation.VerifyDelegation                     │ │
│      │  ├─ delegate = API Key 地址                           │ │
│      │  ├─ owner = 用户钱包地址                               │ │
│      │  ├─ market_index = 0 (BTC)                            │ │
│      │  ├─ is_long = true                                    │ │
│      │  └─ volume_e6 = 1000_000_000 ($1000)                  │ │
│      └───────────────────────────────────────────────────────┘ │
│                                                                 │
│   3. Delegation Program 验证:                                   │
│      □ 授权是否存在?                                             │
│      □ 授权是否激活?                                             │
│      □ 授权是否过期?                                             │
│      □ 是否有该市场权限?                                         │
│      □ 是否有该方向权限?                                         │
│      □ 单笔交易是否超限?                                         │
│      □ 每日交易量是否超限?                                       │
│      □ 累计亏损是否超限?                                         │
│                                                                 │
│   4. 验证通过 → 返回 Ok                                          │
│      验证失败 → 返回对应错误                                      │
│                                                                 │
│   5. 交易完成后:                                                 │
│      ┌───────────────────────────────────────────────────────┐ │
│      │  CPI: Delegation.UpdateUsage                          │ │
│      │  ├─ volume_e6 = 1000_000_000                          │ │
│      │  └─ pnl_e6 = 50_000_000 (+$50 盈利)                   │ │
│      └───────────────────────────────────────────────────────┘ │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

---

## 账户结构

### 1. DelegationConfig (全局配置)

**PDA Seeds:** `["delg_config"]`

**大小:** 170 bytes

```rust
pub struct DelegationConfig {
    pub discriminator: [u8; 8],     // "delgcfg_"
    pub admin: Pubkey,              // 管理员
    pub ledger_program: Pubkey,     // Ledger Program ID (CPI 验证)
    pub vault_program: Pubkey,      // Vault Program ID
    pub total_delegations: u64,     // 总授权数
    pub active_delegations: u64,    // 活跃授权数
    pub is_paused: bool,            // 暂停状态
    pub bump: u8,                   // PDA bump
    pub created_at: i64,            // 创建时间
    pub last_update_ts: i64,        // 最后更新时间
}
```

### 2. Delegation (授权记录)

**PDA Seeds:** `["delegation", owner_pubkey, delegate_pubkey]`

**大小:** ~220 bytes

```rust
pub struct Delegation {
    pub discriminator: [u8; 8],     // "delegat_"
    pub owner: Pubkey,              // 授权人 (资金所有者)
    pub delegate: Pubkey,           // 被授权人 (API Key / AI)
    pub permissions: DelegationPermissions,
    pub limits: DelegationLimits,
    pub is_active: bool,            // 是否激活
    pub created_at: i64,            // 创建时间
    pub expires_at: i64,            // 过期时间 (0=永不过期)
    pub last_used_at: i64,          // 最后使用时间
    pub label: [u8; 32],            // 标签 (如 "Trading Bot #1")
    pub bump: u8,                   // PDA bump
}
```

### 3. DelegationPermissions (权限)

```rust
#[derive(BorshSerialize, BorshDeserialize, Clone)]
pub struct DelegationPermissions {
    pub can_trade: bool,            // 允许交易
    pub can_withdraw: bool,         // 允许提款 (通常为 false)
    pub allowed_markets: u32,       // 位图: bit 0 = market 0, ...
    pub allowed_sides: u8,          // 0=Both, 1=Long, 2=Short
    pub reserved: [u8; 8],          // 预留
}
```

**市场权限位图示例:**

| 位 | 市场 | 值 |
|---|------|-----|
| 0 | BTC | 0b00000001 |
| 1 | ETH | 0b00000010 |
| 2 | SOL | 0b00000100 |
| 3 | ARB | 0b00001000 |
| ... | ... | ... |
| 31 | TBD | 0x80000000 |

```rust
// 允许 BTC + ETH + SOL
allowed_markets = 0b00000111; // = 7

// 检查是否允许交易 ETH (market_index = 1)
fn can_trade_market(&self, market_index: u8) -> bool {
    (self.allowed_markets & (1 << market_index)) != 0
}
```

### 4. DelegationLimits (限制)

```rust
#[derive(BorshSerialize, BorshDeserialize, Clone, Default)]
pub struct DelegationLimits {
    pub daily_volume_limit_e6: u64,   // 每日交易量限制 (0=无限制)
    pub single_trade_limit_e6: u64,   // 单笔交易限制 (0=无限制)
    pub max_position_value_e6: u64,   // 最大持仓价值 (0=无限制)
    pub max_loss_limit_e6: u64,       // 最大亏损限制 (0=无限制)
    pub reserved: [u8; 16],           // 预留
}
```

### 5. DelegationUsage (使用统计)

**PDA Seeds:** `["usage", delegation_pubkey]`

**大小:** ~130 bytes

```rust
pub struct DelegationUsage {
    pub discriminator: [u8; 8],     // "delusage"
    pub delegation: Pubkey,         // 关联的 Delegation
    pub daily_volume_used_e6: u64,  // 今日已用交易量
    pub total_volume_e6: u64,       // 累计交易量
    pub total_loss_e6: i64,         // 累计亏损 (正数表示亏损)
    pub total_profit_e6: i64,       // 累计盈利
    pub trade_count: u64,           // 交易次数
    pub last_reset_ts: i64,         // 上次重置时间 (每日)
    pub last_update_ts: i64,        // 最后更新时间
    pub bump: u8,                   // PDA bump
}
```

**每日重置逻辑:**

```rust
impl DelegationUsage {
    /// 检查并重置每日限制 (UTC 0点重置)
    pub fn check_and_reset_daily(&mut self, current_ts: i64) {
        if is_new_day(self.last_reset_ts, current_ts) {
            self.daily_volume_used_e6 = 0;
            self.last_reset_ts = current_ts;
        }
    }
}

/// 判断是否是新的一天 (UTC)
fn is_new_day(last_ts: i64, current_ts: i64) -> bool {
    let day_seconds = 86400;
    last_ts / day_seconds != current_ts / day_seconds
}
```

---

## 指令详解

### 用户操作指令

#### 1. CreateDelegation

创建新的授权。

```rust
CreateDelegation {
    delegate: Pubkey,
    permissions: DelegationPermissions,
    limits: DelegationLimits,
    expires_at: i64,      // 0=永不过期
    label: [u8; 32],      // 标签
}
```

| 账户 | 类型 | 说明 |
|------|------|------|
| 0 | `[signer]` | Owner (授权人) |
| 1 | `[writable]` | Delegation PDA |
| 2 | `[writable]` | DelegationUsage PDA |
| 3 | `[]` | DelegationConfig |
| 4 | `[]` | System Program |

**TypeScript 示例:**

```typescript
const permissions: DelegationPermissions = {
    can_trade: true,
    can_withdraw: false,
    allowed_markets: 0b00000111, // BTC, ETH, SOL
    allowed_sides: 0,            // Both
    reserved: new Uint8Array(8),
};

const limits: DelegationLimits = {
    daily_volume_limit_e6: 50_000_000_000n, // $50,000
    single_trade_limit_e6: 5_000_000_000n,  // $5,000
    max_position_value_e6: 0n,               // 无限制
    max_loss_limit_e6: 2_500_000_000n,       // $2,500
    reserved: new Uint8Array(16),
};

const label = new TextEncoder().encode("Trading Bot #1").slice(0, 32);
const labelPadded = new Uint8Array(32);
labelPadded.set(label);

const expiresAt = Math.floor(Date.now() / 1000) + 365 * 24 * 60 * 60; // 1年后

const ix = createDelegationInstruction({
    owner: wallet.publicKey,
    delegate: apiKeyPubkey,
    permissions,
    limits,
    expiresAt,
    label: labelPadded,
});
```

#### 2. UpdateDelegation

更新授权设置。

```rust
UpdateDelegation {
    permissions: Option<DelegationPermissions>,
    limits: Option<DelegationLimits>,
    expires_at: Option<i64>,
}
```

#### 3. RevokeDelegation

撤销授权。

```rust
RevokeDelegation
```

撤销后：
- `is_active = false`
- 授权立即失效
- 可通过 `ReactivateDelegation` 重新激活

#### 4. ReactivateDelegation

重新激活已撤销的授权。

```rust
ReactivateDelegation {
    expires_at: i64,  // 新的过期时间
}
```

### CPI 指令

> ⚠️ 这些指令由 Ledger Program 通过 CPI 调用

#### 5. VerifyDelegation

验证授权（交易前调用）。

```rust
VerifyDelegation {
    delegate: Pubkey,      // 被授权人
    owner: Pubkey,         // 资金所有者
    market_index: u8,      // 市场索引
    is_long: bool,         // 方向
    volume_e6: u64,        // 交易量
}
```

**返回:**
- `Ok(())` - 授权有效
- `Err(DelegationError::*)` - 各种错误

#### 6. UpdateUsage

更新使用统计（交易后调用）。

```rust
UpdateUsage {
    volume_e6: u64,        // 交易量
    pnl_e6: i64,           // 盈亏 (+/-)
}
```

### Relayer 指令

> 用于用户只在 Solana/EVM 钱包签名的场景

| 指令 | 说明 |
|------|------|
| `RelayerCreateDelegation` | Relayer 代替用户创建授权 |
| `RelayerUpdateDelegation` | Relayer 代替用户更新授权 |
| `RelayerRevokeDelegation` | Relayer 代替用户撤销授权 |
| `RelayerReactivateDelegation` | Relayer 代替用户重新激活 |

### 管理指令

| 指令 | 说明 |
|------|------|
| `Initialize` | 初始化 DelegationConfig |
| `SetPaused` | 暂停/恢复程序 |
| `UpdateAdmin` | 更新管理员 |

---

## 权限与限制

### 权限检查流程

```rust
impl Delegation {
    /// 检查授权是否有效
    pub fn is_valid(&self, current_ts: i64) -> bool {
        // 1. 必须激活
        if !self.is_active {
            return false;
        }
        // 2. 未过期 (expires_at=0 表示永不过期)
        if self.expires_at != 0 && current_ts > self.expires_at {
            return false;
        }
        true
    }

    /// 检查是否有特定权限
    pub fn has_permission(&self, market_index: u8, is_long: bool) -> bool {
        self.permissions.can_trade_market(market_index) && 
        self.permissions.can_trade_side(is_long)
    }
}
```

### 限制检查流程

```rust
impl DelegationLimits {
    /// 检查单笔交易
    pub fn check_single_trade(&self, volume_e6: u64) -> bool {
        self.single_trade_limit_e6 == 0 || volume_e6 <= self.single_trade_limit_e6
    }
    
    /// 检查持仓
    pub fn check_position(&self, position_value_e6: u64) -> bool {
        self.max_position_value_e6 == 0 || position_value_e6 <= self.max_position_value_e6
    }
}

impl DelegationUsage {
    /// 检查每日限制
    pub fn check_daily_limit(&self, limits: &DelegationLimits, add_volume_e6: u64) -> bool {
        limits.daily_volume_limit_e6 == 0 || 
        self.daily_volume_used_e6.saturating_add(add_volume_e6) <= limits.daily_volume_limit_e6
    }

    /// 检查亏损限制
    pub fn check_loss_limit(&self, limits: &DelegationLimits) -> bool {
        limits.max_loss_limit_e6 == 0 || 
        self.total_loss_e6 <= limits.max_loss_limit_e6 as i64
    }
}
```

---

## 使用场景

### 场景 1: 用户创建 API Key 授权

```typescript
// 用户在前端创建授权
const apiKeyPubkey = generateNewApiKey();

const delegation = await createDelegation({
    owner: wallet.publicKey,
    delegate: apiKeyPubkey,
    permissions: {
        can_trade: true,
        can_withdraw: false,
        allowed_markets: 0b111,  // BTC, ETH, SOL
        allowed_sides: 0,        // Both
    },
    limits: {
        daily_volume_limit_e6: 10_000_000_000, // $10,000
        single_trade_limit_e6: 1_000_000_000,  // $1,000
        max_loss_limit_e6: 500_000_000,        // $500
    },
    expires_at: Date.now() / 1000 + 365 * 24 * 60 * 60,
    label: "My Trading Bot",
});

console.log("Delegation created:", delegation.publicKey.toString());
```

### 场景 2: AI 策略授权

```typescript
// 授权 AI 策略只能做多 BTC
const aiDelegation = await createDelegation({
    owner: wallet.publicKey,
    delegate: aiStrategyPubkey,
    permissions: {
        can_trade: true,
        can_withdraw: false,
        allowed_markets: 0b001,  // 只有 BTC
        allowed_sides: 1,        // Long only
    },
    limits: {
        daily_volume_limit_e6: 100_000_000_000, // $100,000
        single_trade_limit_e6: 10_000_000_000,  // $10,000
        max_loss_limit_e6: 5_000_000_000,       // $5,000
    },
    expires_at: 0, // 永不过期
    label: "AI Long Strategy",
});
```

### 场景 3: 风控触发

当触发风控时，Ledger 返回相应错误：

| 触发条件 | 错误 |
|----------|------|
| 授权不存在 | `DelegationNotFound` |
| 授权已撤销 | `DelegationRevoked` |
| 授权已过期 | `DelegationExpired` |
| 无市场权限 | `PermissionDenied` |
| 无方向权限 | `PermissionDenied` |
| 单笔超限 | `SingleTradeLimitExceeded` |
| 每日超限 | `DailyVolumeLimitExceeded` |
| 亏损超限 | `MaxLossLimitExceeded` |

---

## PDA 地址推导

### TypeScript 示例

```typescript
const DELEGATION_PROGRAM_ID = new PublicKey('DeLGPMaFfYBn5z8Dxv95qKmS1rB6HQXC2rvyQ8F4kUL');

// DelegationConfig PDA
const [delegationConfigPDA] = await PublicKey.findProgramAddress(
    [Buffer.from("delg_config")],
    DELEGATION_PROGRAM_ID
);

// Delegation PDA
const [delegationPDA] = await PublicKey.findProgramAddress(
    [
        Buffer.from("delegation"),
        owner.toBuffer(),
        delegate.toBuffer(),
    ],
    DELEGATION_PROGRAM_ID
);

// DelegationUsage PDA
const [usagePDA] = await PublicKey.findProgramAddress(
    [Buffer.from("usage"), delegationPDA.toBuffer()],
    DELEGATION_PROGRAM_ID
);
```

### Rust 示例

```rust
let (delegation_pda, _bump) = Pubkey::find_program_address(
    &[
        Delegation::SEED_PREFIX,
        owner.as_ref(),
        delegate.as_ref(),
    ],
    &program_id,
);

let (usage_pda, _bump) = Pubkey::find_program_address(
    &[
        DelegationUsage::SEED_PREFIX,
        delegation_pda.as_ref(),
    ],
    &program_id,
);
```

---

## CPI 集成指南

### Ledger 调用 VerifyDelegation

```rust
use solana_program::program::invoke;

// 交易前验证授权
let verify_ix = DelegationInstruction::VerifyDelegation {
    delegate: api_key_pubkey,
    owner: user_wallet,
    market_index: 0,
    is_long: true,
    volume_e6: trade_volume,
};

invoke(
    &Instruction {
        program_id: delegation_program_id,
        accounts: vec![
            AccountMeta::new_readonly(delegation_pda, false),
            AccountMeta::new_readonly(delegation_usage_pda, false),
            AccountMeta::new_readonly(delegation_config, false),
        ],
        data: verify_ix.try_to_vec()?,
    },
    &[delegation_account, usage_account, config_account],
)?;

// 如果没有返回错误，授权有效
```

### Ledger 调用 UpdateUsage

```rust
// 交易完成后更新统计
let update_ix = DelegationInstruction::UpdateUsage {
    volume_e6: trade_volume,
    pnl_e6: realized_pnl,
};

invoke(
    &Instruction {
        program_id: delegation_program_id,
        accounts: vec![
            AccountMeta::new(delegation_usage_pda, false),
            AccountMeta::new_readonly(delegation_pda, false),
            AccountMeta::new_readonly(*ledger_program_id, false), // 验证调用方
        ],
        data: update_ix.try_to_vec()?,
    },
    &[usage_account, delegation_account],
)?;
```

---

## 构建与部署

### 构建

```bash
cd 1024-delegation-program

# 编译检查
cargo check

# 运行测试
cargo test --lib

# 构建 BPF 程序
cargo build-sbf
```

### 部署

```bash
# 部署到 1024Chain Testnet
solana program deploy target/deploy/delegation_program.so \
    --url https://testnet-rpc.1024chain.com/rpc/ \
    --program-id DeLGPMaFfYBn5z8Dxv95qKmS1rB6HQXC2rvyQ8F4kUL \
    --use-rpc
```

---

## 测试

### 单元测试覆盖

| 测试项 | 文件 | 状态 |
|--------|------|------|
| DelegationPermissions 权限检查 | `state.rs` | ✅ |
| Delegation 有效性验证 | `state.rs` | ✅ |
| Delegation 标签设置 | `state.rs` | ✅ |
| DelegationUsage 统计更新 | `state.rs` | ✅ |
| 每日重置逻辑 | `state.rs` | ✅ |
| 限制检查 | `state.rs` | ✅ |

### 运行测试

```bash
cargo test --lib
# 5 tests passed
```

---

## 错误代码

| 错误 | Code | 说明 |
|------|------|------|
| `DelegationNotFound` | 0 | 授权不存在 |
| `DelegationRevoked` | 1 | 授权已撤销 |
| `DelegationExpired` | 2 | 授权已过期 |
| `PermissionDenied` | 3 | 权限不足 |
| `DailyVolumeLimitExceeded` | 4 | 每日交易量超限 |
| `SingleTradeLimitExceeded` | 5 | 单笔交易超限 |
| `MaxLossLimitExceeded` | 6 | 累计亏损超限 |
| `MaxPositionLimitExceeded` | 7 | 持仓价值超限 |
| `InvalidOwner` | 8 | 无效的所有者 |
| `InvalidDelegate` | 9 | 无效的被授权人 |
| `AlreadyExists` | 10 | 授权已存在 |
| `DelegationPaused` | 11 | 程序已暂停 |
| `UnauthorizedCaller` | 12 | 未授权的 CPI 调用方 |

---

## 文件结构

```
1024-delegation-program/
├── Cargo.toml
├── README.md
├── rust-toolchain.toml
└── src/
    ├── lib.rs          # 程序入口点
    ├── state.rs        # 账户结构定义
    ├── instruction.rs  # 指令枚举定义
    ├── processor.rs    # 指令处理逻辑
    ├── error.rs        # 错误类型
    └── utils.rs        # 工具函数 (每日重置等)
```

---

## License

MIT

---

*Last Updated: 2025-12-09*
