//! 1024 DEX Delegation Program
//!
//! 授权管理程序，用于:
//! - AI/量化策略授权
//! - API Key 链上绑定
//! - 委托交易权限控制
//! - 交易限制和风控

use solana_program::{
    account_info::AccountInfo,
    entrypoint,
    entrypoint::ProgramResult,
    pubkey::Pubkey,
};

pub mod error;
pub mod instruction;
pub mod processor;
pub mod state;
pub mod utils;

#[cfg(not(feature = "no-entrypoint"))]
entrypoint!(process_instruction);

/// 程序入口点
pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    processor::process_instruction(program_id, accounts, instruction_data)
}

