//! Delegation Program Instructions

use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::pubkey::Pubkey;
use crate::state::{DelegationPermissions, DelegationLimits};

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, PartialEq)]
pub enum DelegationInstruction {
    // ========================================================================
    // 初始化指令
    // ========================================================================

    /// 初始化 Delegation Program
    ///
    /// Accounts:
    /// 0. `[signer]` Admin
    /// 1. `[writable]` DelegationConfig PDA
    /// 2. `[]` Ledger Program
    /// 3. `[]` Vault Program
    /// 4. `[]` System Program
    Initialize,

    // ========================================================================
    // 授权管理指令 (用户操作)
    // ========================================================================

    /// 创建新的授权
    ///
    /// Accounts:
    /// 0. `[signer]` Owner (授权人)
    /// 1. `[writable]` Delegation PDA
    /// 2. `[writable]` DelegationUsage PDA
    /// 3. `[]` DelegationConfig
    /// 4. `[]` System Program
    CreateDelegation {
        /// 被授权人公钥
        delegate: Pubkey,
        /// 权限设置
        permissions: DelegationPermissions,
        /// 限制设置
        limits: DelegationLimits,
        /// 过期时间 (Unix timestamp, 0=永不过期)
        expires_at: i64,
        /// 标签 (最多 32 字节)
        label: [u8; 32],
    },

    /// 更新授权设置
    ///
    /// Accounts:
    /// 0. `[signer]` Owner
    /// 1. `[writable]` Delegation PDA
    UpdateDelegation {
        /// 新的权限 (None=不变)
        permissions: Option<DelegationPermissions>,
        /// 新的限制 (None=不变)
        limits: Option<DelegationLimits>,
        /// 新的过期时间 (None=不变)
        expires_at: Option<i64>,
    },

    /// 撤销授权
    ///
    /// Accounts:
    /// 0. `[signer]` Owner
    /// 1. `[writable]` Delegation PDA
    /// 2. `[writable]` DelegationConfig
    RevokeDelegation,

    /// 重新激活已撤销的授权
    ///
    /// Accounts:
    /// 0. `[signer]` Owner
    /// 1. `[writable]` Delegation PDA
    /// 2. `[writable]` DelegationConfig
    ReactivateDelegation {
        /// 新的过期时间
        expires_at: i64,
    },

    // ========================================================================
    // CPI 指令 (由 Ledger Program 调用)
    // ========================================================================

    /// 验证授权 (CPI)
    /// 由 Ledger Program 在执行交易前调用
    ///
    /// Accounts:
    /// 0. `[]` Delegation PDA
    /// 1. `[]` DelegationUsage PDA
    /// 2. `[]` DelegationConfig
    VerifyDelegation {
        /// 被授权人 (必须是交易签名者)
        delegate: Pubkey,
        /// 资金所有者
        owner: Pubkey,
        /// 市场索引
        market_index: u8,
        /// 是否做多
        is_long: bool,
        /// 交易量 (e6)
        volume_e6: u64,
    },

    /// 更新使用统计 (CPI)
    /// 由 Ledger Program 在交易完成后调用
    ///
    /// Accounts:
    /// 0. `[writable]` DelegationUsage PDA
    /// 1. `[]` Delegation PDA
    /// 2. `[]` Caller Program (验证是 Ledger)
    UpdateUsage {
        /// 交易量 (e6)
        volume_e6: u64,
        /// 盈亏 (e6)
        pnl_e6: i64,
    },

    // ========================================================================
    // 管理指令
    // ========================================================================

    /// 暂停/恢复
    ///
    /// Accounts:
    /// 0. `[signer]` Admin
    /// 1. `[writable]` DelegationConfig
    SetPaused {
        paused: bool,
    },

    /// 更新管理员
    ///
    /// Accounts:
    /// 0. `[signer]` Current Admin
    /// 1. `[writable]` DelegationConfig
    UpdateAdmin {
        new_admin: Pubkey,
    },
}

