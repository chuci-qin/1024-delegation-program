//! Delegation Program Error Types

use solana_program::program_error::ProgramError;
use thiserror::Error;

#[derive(Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelegationError {
    // === 通用错误 ===
    #[error("Invalid instruction data")]
    InvalidInstructionData,

    #[error("Invalid account")]
    InvalidAccount,

    #[error("Account not writable")]
    AccountNotWritable,

    #[error("Missing required signature")]
    MissingRequiredSignature,

    #[error("Arithmetic overflow")]
    Overflow,

    // === 授权相关 ===
    #[error("Delegation not found")]
    DelegationNotFound,

    #[error("Delegation already exists")]
    DelegationAlreadyExists,

    #[error("Delegation expired")]
    DelegationExpired,

    #[error("Delegation revoked")]
    DelegationRevoked,

    #[error("Delegation not active")]
    DelegationNotActive,

    #[error("Invalid delegate")]
    InvalidDelegate,

    #[error("Invalid owner")]
    InvalidOwner,

    // === 权限相关 ===
    #[error("Permission denied")]
    PermissionDenied,

    #[error("Trade not allowed")]
    TradeNotAllowed,

    #[error("Market not allowed")]
    MarketNotAllowed,

    #[error("Withdraw not allowed")]
    WithdrawNotAllowed,

    // === 限制相关 ===
    #[error("Daily volume limit exceeded")]
    DailyVolumeLimitExceeded,

    #[error("Max loss limit exceeded")]
    MaxLossLimitExceeded,

    #[error("Single trade limit exceeded")]
    SingleTradeLimitExceeded,

    #[error("Max position limit exceeded")]
    MaxPositionLimitExceeded,

    // === 管理相关 ===
    #[error("Invalid admin")]
    InvalidAdmin,

    #[error("Program paused")]
    ProgramPaused,

    #[error("Already initialized")]
    AlreadyInitialized,

    /// P1-1: CPI 调用方未授权
    #[error("Unauthorized caller - must be called from Ledger Program")]
    UnauthorizedCaller,
}

impl From<DelegationError> for ProgramError {
    fn from(e: DelegationError) -> Self {
        ProgramError::Custom(e as u32)
    }
}

