//! Delegation Program State Definitions
//!
//! 核心账户结构:
//! - DelegationConfig: 全局配置
//! - Delegation: 授权记录 (owner -> delegate)
//! - DelegationUsage: 使用统计

use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::pubkey::Pubkey;
use crate::utils::{checked_add_u64, checked_add, is_new_day};
use solana_program::program_error::ProgramError;

// ============================================================================
// Constants
// ============================================================================

/// 最大允许的市场数量 (用于位图)
pub const MAX_MARKETS: usize = 32;

/// 默认过期时间 (365 天)
pub const DEFAULT_EXPIRY_SECONDS: i64 = 365 * 24 * 60 * 60;

// ============================================================================
// DelegationConfig (全局配置)
// ============================================================================

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, PartialEq)]
pub struct DelegationConfig {
    /// 账户鉴别器
    pub discriminator: [u8; 8],
    /// 管理员
    pub admin: Pubkey,
    /// Ledger Program ID (用于 CPI 验证)
    pub ledger_program: Pubkey,
    /// Vault Program ID
    pub vault_program: Pubkey,
    /// 总授权数
    pub total_delegations: u64,
    /// 活跃授权数
    pub active_delegations: u64,
    /// 是否暂停
    pub is_paused: bool,
    /// Bump
    pub bump: u8,
    /// 创建时间
    pub created_at: i64,
    /// 最后更新时间
    pub last_update_ts: i64,
}

impl DelegationConfig {
    pub const DISCRIMINATOR: [u8; 8] = *b"delgcfg_";
    pub const SIZE: usize = 8 + // discriminator
        32 + // admin
        32 + // ledger_program
        32 + // vault_program
        8 + // total_delegations
        8 + // active_delegations
        1 + // is_paused
        1 + // bump
        8 + // created_at
        8 + // last_update_ts
        32; // reserved
}

// ============================================================================
// DelegationPermissions (权限位图)
// ============================================================================

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, PartialEq, Default)]
pub struct DelegationPermissions {
    /// 允许交易
    pub can_trade: bool,
    /// 允许提款 (通常为 false)
    pub can_withdraw: bool,
    /// 允许的市场 (位图: bit 0 = market 0, etc.)
    pub allowed_markets: u32,
    /// 允许的方向 (0=Both, 1=Long only, 2=Short only)
    pub allowed_sides: u8,
    /// 预留
    pub reserved: [u8; 8],
}

impl DelegationPermissions {
    /// 检查是否允许交易指定市场
    pub fn can_trade_market(&self, market_index: u8) -> bool {
        if !self.can_trade {
            return false;
        }
        if market_index >= MAX_MARKETS as u8 {
            return false;
        }
        (self.allowed_markets & (1 << market_index)) != 0
    }

    /// 检查是否允许指定方向
    pub fn can_trade_side(&self, is_long: bool) -> bool {
        match self.allowed_sides {
            0 => true,          // Both
            1 => is_long,       // Long only
            2 => !is_long,      // Short only
            _ => false,
        }
    }

    /// 创建完全权限 (所有市场，所有方向)
    pub fn full_trade_permissions() -> Self {
        Self {
            can_trade: true,
            can_withdraw: false,
            allowed_markets: 0xFFFFFFFF, // 所有 32 个市场
            allowed_sides: 0, // Both
            reserved: [0; 8],
        }
    }
}

// ============================================================================
// DelegationLimits (限制)
// ============================================================================

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, PartialEq, Default)]
pub struct DelegationLimits {
    /// 每日交易量限制 (e6, 0=无限制)
    pub daily_volume_limit_e6: u64,
    /// 最大单笔交易量 (e6, 0=无限制)
    pub single_trade_limit_e6: u64,
    /// 最大持仓价值 (e6, 0=无限制)
    pub max_position_value_e6: u64,
    /// 最大亏损限制 (e6, 0=无限制)
    pub max_loss_limit_e6: u64,
    /// 预留
    pub reserved: [u8; 16],
}

impl DelegationLimits {
    /// 创建无限制
    pub fn unlimited() -> Self {
        Self::default()
    }

    /// 检查单笔交易是否在限制内
    pub fn check_single_trade(&self, volume_e6: u64) -> bool {
        if self.single_trade_limit_e6 == 0 {
            return true;
        }
        volume_e6 <= self.single_trade_limit_e6
    }

    /// 检查持仓是否在限制内
    pub fn check_position(&self, position_value_e6: u64) -> bool {
        if self.max_position_value_e6 == 0 {
            return true;
        }
        position_value_e6 <= self.max_position_value_e6
    }
}

// ============================================================================
// Delegation (授权记录)
// ============================================================================

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, PartialEq)]
pub struct Delegation {
    /// 账户鉴别器
    pub discriminator: [u8; 8],
    /// 授权人 (资金所有者)
    pub owner: Pubkey,
    /// 被授权人 (API Key / AI / 量化策略)
    pub delegate: Pubkey,
    /// 权限
    pub permissions: DelegationPermissions,
    /// 限制
    pub limits: DelegationLimits,
    /// 是否激活
    pub is_active: bool,
    /// 创建时间
    pub created_at: i64,
    /// 过期时间 (0=永不过期)
    pub expires_at: i64,
    /// 最后使用时间
    pub last_used_at: i64,
    /// 标签/备注 (用于识别，如 "Trading Bot #1")
    pub label: [u8; 32],
    /// Bump
    pub bump: u8,
}

impl Delegation {
    pub const DISCRIMINATOR: [u8; 8] = *b"delegat_";
    pub const SIZE: usize = 8 + // discriminator
        32 + // owner
        32 + // delegate
        (1 + 1 + 4 + 1 + 8) + // permissions
        (8 + 8 + 8 + 8 + 16) + // limits
        1 + // is_active
        8 + // created_at
        8 + // expires_at
        8 + // last_used_at
        32 + // label
        1 + // bump
        32; // reserved

    /// PDA Seeds prefix
    pub const SEED_PREFIX: &'static [u8] = b"delegation";

    /// 检查授权是否有效
    pub fn is_valid(&self, current_ts: i64) -> bool {
        if !self.is_active {
            return false;
        }
        if self.expires_at != 0 && current_ts > self.expires_at {
            return false;
        }
        true
    }

    /// 检查是否有指定权限
    pub fn has_permission(&self, market_index: u8, is_long: bool) -> bool {
        self.permissions.can_trade_market(market_index) && 
        self.permissions.can_trade_side(is_long)
    }

    /// 设置标签
    pub fn set_label(&mut self, label: &str) {
        let bytes = label.as_bytes();
        let len = bytes.len().min(32);
        self.label[..len].copy_from_slice(&bytes[..len]);
        if len < 32 {
            self.label[len..].fill(0);
        }
    }

    /// 获取标签
    pub fn get_label(&self) -> String {
        let end = self.label.iter().position(|&c| c == 0).unwrap_or(32);
        String::from_utf8_lossy(&self.label[..end]).to_string()
    }
}

// ============================================================================
// DelegationUsage (使用统计)
// ============================================================================

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, PartialEq)]
pub struct DelegationUsage {
    /// 账户鉴别器
    pub discriminator: [u8; 8],
    /// 关联的 Delegation
    pub delegation: Pubkey,
    /// 今日已用交易量 (e6)
    pub daily_volume_used_e6: u64,
    /// 累计交易量 (e6)
    pub total_volume_e6: u64,
    /// 累计亏损 (e6, 正数表示亏损)
    pub total_loss_e6: i64,
    /// 累计盈利 (e6)
    pub total_profit_e6: i64,
    /// 交易次数
    pub trade_count: u64,
    /// 上次重置时间 (用于每日限制)
    pub last_reset_ts: i64,
    /// 最后更新时间
    pub last_update_ts: i64,
    /// Bump
    pub bump: u8,
}

impl DelegationUsage {
    pub const DISCRIMINATOR: [u8; 8] = *b"delusage";
    pub const SIZE: usize = 8 + // discriminator
        32 + // delegation
        8 + // daily_volume_used_e6
        8 + // total_volume_e6
        8 + // total_loss_e6
        8 + // total_profit_e6
        8 + // trade_count
        8 + // last_reset_ts
        8 + // last_update_ts
        1 + // bump
        32; // reserved

    /// PDA Seeds prefix
    pub const SEED_PREFIX: &'static [u8] = b"usage";

    /// 检查并重置每日限制 (如果是新的一天)
    pub fn check_and_reset_daily(&mut self, current_ts: i64) {
        if is_new_day(self.last_reset_ts, current_ts) {
            self.daily_volume_used_e6 = 0;
            self.last_reset_ts = current_ts;
        }
    }

    /// 添加交易量
    pub fn add_volume(&mut self, volume_e6: u64, current_ts: i64) -> Result<(), ProgramError> {
        self.check_and_reset_daily(current_ts);
        self.daily_volume_used_e6 = checked_add_u64(self.daily_volume_used_e6, volume_e6)?;
        self.total_volume_e6 = checked_add_u64(self.total_volume_e6, volume_e6)?;
        self.trade_count = self.trade_count.saturating_add(1);
        self.last_update_ts = current_ts;
        Ok(())
    }

    /// 记录盈亏
    pub fn record_pnl(&mut self, pnl_e6: i64, current_ts: i64) -> Result<(), ProgramError> {
        if pnl_e6 < 0 {
            self.total_loss_e6 = checked_add(self.total_loss_e6, -pnl_e6)?;
        } else {
            self.total_profit_e6 = checked_add(self.total_profit_e6, pnl_e6)?;
        }
        self.last_update_ts = current_ts;
        Ok(())
    }

    /// 检查是否超过每日限制
    pub fn check_daily_limit(&self, limits: &DelegationLimits, add_volume_e6: u64) -> bool {
        if limits.daily_volume_limit_e6 == 0 {
            return true;
        }
        self.daily_volume_used_e6.saturating_add(add_volume_e6) <= limits.daily_volume_limit_e6
    }

    /// 检查是否超过亏损限制
    pub fn check_loss_limit(&self, limits: &DelegationLimits) -> bool {
        if limits.max_loss_limit_e6 == 0 {
            return true;
        }
        self.total_loss_e6 <= limits.max_loss_limit_e6 as i64
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_delegation_permissions() {
        let perms = DelegationPermissions {
            can_trade: true,
            can_withdraw: false,
            allowed_markets: 0b111, // 市场 0, 1, 2
            allowed_sides: 0, // Both
            reserved: [0; 8],
        };

        assert!(perms.can_trade_market(0));
        assert!(perms.can_trade_market(1));
        assert!(perms.can_trade_market(2));
        assert!(!perms.can_trade_market(3));
        assert!(!perms.can_trade_market(32)); // 超出范围

        assert!(perms.can_trade_side(true));
        assert!(perms.can_trade_side(false));

        // Long only
        let long_only = DelegationPermissions {
            can_trade: true,
            can_withdraw: false,
            allowed_markets: 0xFFFFFFFF,
            allowed_sides: 1,
            reserved: [0; 8],
        };
        assert!(long_only.can_trade_side(true));
        assert!(!long_only.can_trade_side(false));
    }

    #[test]
    fn test_delegation_is_valid() {
        let mut delegation = Delegation {
            discriminator: Delegation::DISCRIMINATOR,
            owner: Pubkey::new_unique(),
            delegate: Pubkey::new_unique(),
            permissions: DelegationPermissions::default(),
            limits: DelegationLimits::default(),
            is_active: true,
            created_at: 1000,
            expires_at: 2000,
            last_used_at: 1000,
            label: [0; 32],
            bump: 255,
        };

        // 有效时间内
        assert!(delegation.is_valid(1500));
        
        // 过期
        assert!(!delegation.is_valid(2500));

        // 已撤销
        delegation.is_active = false;
        assert!(!delegation.is_valid(1500));

        // 永不过期
        delegation.is_active = true;
        delegation.expires_at = 0;
        assert!(delegation.is_valid(999999999));
    }

    #[test]
    fn test_delegation_label() {
        let mut delegation = Delegation {
            discriminator: Delegation::DISCRIMINATOR,
            owner: Pubkey::new_unique(),
            delegate: Pubkey::new_unique(),
            permissions: DelegationPermissions::default(),
            limits: DelegationLimits::default(),
            is_active: true,
            created_at: 0,
            expires_at: 0,
            last_used_at: 0,
            label: [0; 32],
            bump: 255,
        };

        delegation.set_label("Trading Bot #1");
        assert_eq!(delegation.get_label(), "Trading Bot #1");

        // 超长标签会被截断
        delegation.set_label("This is a very long label that exceeds 32 bytes");
        assert_eq!(delegation.get_label().len(), 32);
    }

    #[test]
    fn test_delegation_usage() {
        let mut usage = DelegationUsage {
            discriminator: DelegationUsage::DISCRIMINATOR,
            delegation: Pubkey::new_unique(),
            daily_volume_used_e6: 0,
            total_volume_e6: 0,
            total_loss_e6: 0,
            total_profit_e6: 0,
            trade_count: 0,
            last_reset_ts: 0,
            last_update_ts: 0,
            bump: 255,
        };

        let limits = DelegationLimits {
            daily_volume_limit_e6: 1000_000_000, // 1000 USDC
            single_trade_limit_e6: 100_000_000,  // 100 USDC
            max_position_value_e6: 0,
            max_loss_limit_e6: 500_000_000, // 500 USDC
            reserved: [0; 16],
        };

        // 添加交易量
        usage.add_volume(100_000_000, 1000).unwrap();
        assert_eq!(usage.daily_volume_used_e6, 100_000_000);
        assert_eq!(usage.trade_count, 1);

        // 检查限制
        assert!(usage.check_daily_limit(&limits, 800_000_000)); // 还可以加 800
        assert!(!usage.check_daily_limit(&limits, 1000_000_000)); // 超限

        // 记录亏损
        usage.record_pnl(-200_000_000, 1000).unwrap();
        assert_eq!(usage.total_loss_e6, 200_000_000);
        assert!(usage.check_loss_limit(&limits)); // 还没超

        // 更多亏损
        usage.record_pnl(-400_000_000, 1000).unwrap();
        assert_eq!(usage.total_loss_e6, 600_000_000);
        assert!(!usage.check_loss_limit(&limits)); // 超过 500 限制
    }
}

