//! Delegation Program Utility Functions

use crate::error::DelegationError;
use solana_program::{
    account_info::AccountInfo,
    entrypoint::ProgramResult,
    program_error::ProgramError,
    pubkey::Pubkey,
    sysvar::Sysvar,
};

/// 验证账户是签名者
pub fn assert_signer(account: &AccountInfo) -> ProgramResult {
    if !account.is_signer {
        return Err(DelegationError::MissingRequiredSignature.into());
    }
    Ok(())
}

/// 验证账户可写
pub fn assert_writable(account: &AccountInfo) -> ProgramResult {
    if !account.is_writable {
        return Err(DelegationError::AccountNotWritable.into());
    }
    Ok(())
}

/// 验证账户所有者
pub fn assert_owned_by(account: &AccountInfo, owner: &Pubkey) -> ProgramResult {
    if account.owner != owner {
        return Err(DelegationError::InvalidAccount.into());
    }
    Ok(())
}

/// 安全加法 (u64)
pub fn checked_add_u64(a: u64, b: u64) -> Result<u64, ProgramError> {
    a.checked_add(b).ok_or(DelegationError::Overflow.into())
}

/// 安全减法 (u64)
pub fn checked_sub_u64(a: u64, b: u64) -> Result<u64, ProgramError> {
    a.checked_sub(b).ok_or(DelegationError::Overflow.into())
}

/// 安全加法 (i64)
pub fn checked_add(a: i64, b: i64) -> Result<i64, ProgramError> {
    a.checked_add(b).ok_or(DelegationError::Overflow.into())
}

/// 获取当前时间戳
pub fn get_current_timestamp() -> Result<i64, ProgramError> {
    Ok(solana_program::clock::Clock::get()?.unix_timestamp)
}

/// 检查是否是新的一天 (UTC)
pub fn is_new_day(last_reset_ts: i64, current_ts: i64) -> bool {
    // 86400 秒 = 1 天
    let last_day = last_reset_ts / 86400;
    let current_day = current_ts / 86400;
    current_day > last_day
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_new_day() {
        // 同一天
        assert!(!is_new_day(1000000, 1000100));
        
        // 不同天
        assert!(is_new_day(1000000, 1000000 + 86400 + 1));
        
        // 刚好跨天
        let day1_end = 86400 - 1;
        let day2_start = 86400;
        assert!(is_new_day(day1_end, day2_start));
    }
}

