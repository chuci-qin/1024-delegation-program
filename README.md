# 1024 Delegation Program

> 委托授权程序 - AI/量化/API 权限管理

## 概述

1024 Delegation Program 是 1024 DEX 的授权管理程序，用于：

- ✅ AI/量化策略授权
- ✅ API Key 链上绑定
- ✅ 委托交易权限控制
- ✅ 交易限制和风控
- ✅ 使用统计追踪

## 核心功能

### 授权模型

```
┌─────────────────────────────────────────────────────┐
│                 Delegation Model                     │
├─────────────────────────────────────────────────────┤
│                                                      │
│   Owner (用户钱包)                                   │
│      │                                              │
│      │ CreateDelegation                             │
│      ▼                                              │
│   Delegation PDA ─────────────► Delegate (API Key) │
│      │                                              │
│      │ 包含:                                        │
│      │ - permissions (权限)                         │
│      │ - limits (限制)                              │
│      │ - expires_at (过期时间)                      │
│      │                                              │
│      ▼                                              │
│   Usage PDA (使用统计)                              │
│      - daily_volume_used                            │
│      - total_loss                                   │
│      - trade_count                                  │
│                                                      │
└─────────────────────────────────────────────────────┘
```

### 指令列表

| 类型 | 指令 | 功能 |
|------|------|------|
| **初始化** | `Initialize` | 初始化 DelegationConfig |
| **用户操作** | `CreateDelegation` | 创建授权 |
| | `UpdateDelegation` | 更新权限/限制 |
| | `RevokeDelegation` | 撤销授权 |
| | `ReactivateDelegation` | 重新激活 |
| **CPI** | `VerifyDelegation` | 验证授权 (Ledger调用) |
| | `UpdateUsage` | 更新统计 (Ledger调用) |
| **管理** | `SetPaused` | 暂停/恢复 |
| | `UpdateAdmin` | 更新管理员 |

## 账户结构

### DelegationConfig (全局配置)

```rust
pub struct DelegationConfig {
    pub admin: Pubkey,
    pub ledger_program: Pubkey,
    pub vault_program: Pubkey,
    pub total_delegations: u64,
    pub active_delegations: u64,
    pub is_paused: bool,
    // ...
}
```

### Delegation (授权记录)

Seeds: `["delegation", owner, delegate]`

```rust
pub struct Delegation {
    pub owner: Pubkey,           // 资金所有者
    pub delegate: Pubkey,        // 被授权人 (API Key)
    pub permissions: DelegationPermissions,
    pub limits: DelegationLimits,
    pub is_active: bool,
    pub created_at: i64,
    pub expires_at: i64,         // 0=永不过期
    pub label: [u8; 32],         // 标签，如 "Trading Bot #1"
    // ...
}
```

### DelegationPermissions (权限)

```rust
pub struct DelegationPermissions {
    pub can_trade: bool,
    pub can_withdraw: bool,      // 通常为 false
    pub allowed_markets: u32,    // 位图: bit 0 = market 0
    pub allowed_sides: u8,       // 0=Both, 1=Long, 2=Short
}
```

### DelegationLimits (限制)

```rust
pub struct DelegationLimits {
    pub daily_volume_limit_e6: u64,   // 每日交易量限制
    pub single_trade_limit_e6: u64,   // 单笔交易限制
    pub max_position_value_e6: u64,   // 最大持仓限制
    pub max_loss_limit_e6: u64,       // 最大亏损限制
}
```

### DelegationUsage (使用统计)

Seeds: `["usage", delegation]`

```rust
pub struct DelegationUsage {
    pub delegation: Pubkey,
    pub daily_volume_used_e6: u64,
    pub total_volume_e6: u64,
    pub total_loss_e6: i64,
    pub total_profit_e6: i64,
    pub trade_count: u64,
    pub last_reset_ts: i64,      // 每日重置
}
```

## 使用场景

### 1. 用户创建 API Key 授权

```rust
// 允许交易 BTC 和 ETH，每日限额 10,000 USDC
CreateDelegation {
    delegate: api_key_pubkey,
    permissions: DelegationPermissions {
        can_trade: true,
        can_withdraw: false,
        allowed_markets: 0b11,   // BTC=0, ETH=1
        allowed_sides: 0,        // Both
    },
    limits: DelegationLimits {
        daily_volume_limit_e6: 10_000_000_000,  // 10,000 USDC
        single_trade_limit_e6: 1_000_000_000,   // 1,000 USDC
        max_loss_limit_e6: 500_000_000,         // 500 USDC
        ..Default::default()
    },
    expires_at: 1735689600,     // 2025-01-01
    label: "My Trading Bot",
}
```

### 2. Ledger 验证授权

```rust
// Ledger Program 在执行交易前调用
VerifyDelegation {
    delegate: api_key_pubkey,
    owner: user_wallet,
    market_index: 0,           // BTC
    is_long: true,
    volume_e6: 500_000_000,    // 500 USDC
}
// 如果验证失败，返回错误
```

### 3. 风控触发

- 每日交易量超限 → `DailyVolumeLimitExceeded`
- 单笔交易超限 → `SingleTradeLimitExceeded`
- 累计亏损超限 → `MaxLossLimitExceeded`
- 授权过期 → `DelegationExpired`
- 授权撤销 → `DelegationRevoked`

## 构建

```bash
# 编译检查
cargo check

# 运行测试
cargo test --lib

# 构建 BPF 程序
cargo build-sbf
```

## 测试

当前测试覆盖：
- ✅ DelegationPermissions 权限检查
- ✅ Delegation 有效性验证
- ✅ Delegation 标签设置
- ✅ DelegationUsage 统计更新
- ✅ 每日重置逻辑

```bash
cargo test --lib
# 5 tests passed
```

## 安全特性

### 权限隔离

- 授权只允许交易，不允许提款
- 可限制特定市场和方向
- 实时风控检查

### 限制机制

- 每日交易量上限
- 单笔交易上限
- 累计亏损上限
- 到期自动失效

### CPI 验证

```rust
// Ledger Program 必须通过 CPI 调用验证
if !delegation.is_valid(current_ts) {
    return Err(DelegationError::DelegationExpired);
}
if !delegation.has_permission(market_index, is_long) {
    return Err(DelegationError::PermissionDenied);
}
if !usage.check_daily_limit(&limits, volume_e6) {
    return Err(DelegationError::DailyVolumeLimitExceeded);
}
```

## License

MIT

