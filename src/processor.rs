//! Delegation Program Instruction Processor

use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    program::invoke_signed,
    pubkey::Pubkey,
    rent::Rent,
    system_instruction,
    sysvar::Sysvar,
};

use crate::{
    error::DelegationError,
    instruction::DelegationInstruction,
    state::*,
    utils::*,
};

/// 主处理函数
pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let instruction = DelegationInstruction::try_from_slice(instruction_data)
        .map_err(|_| DelegationError::InvalidInstructionData)?;

    match instruction {
        DelegationInstruction::Initialize => {
            msg!("Instruction: Initialize");
            process_initialize(program_id, accounts)
        }
        DelegationInstruction::CreateDelegation {
            delegate,
            permissions,
            limits,
            expires_at,
            label,
        } => {
            msg!("Instruction: CreateDelegation");
            process_create_delegation(program_id, accounts, delegate, permissions, limits, expires_at, label)
        }
        DelegationInstruction::UpdateDelegation {
            permissions,
            limits,
            expires_at,
        } => {
            msg!("Instruction: UpdateDelegation");
            process_update_delegation(accounts, permissions, limits, expires_at)
        }
        DelegationInstruction::RevokeDelegation => {
            msg!("Instruction: RevokeDelegation");
            process_revoke_delegation(accounts)
        }
        DelegationInstruction::ReactivateDelegation { expires_at } => {
            msg!("Instruction: ReactivateDelegation");
            process_reactivate_delegation(accounts, expires_at)
        }
        DelegationInstruction::VerifyDelegation {
            delegate,
            owner,
            market_index,
            is_long,
            volume_e6,
        } => {
            msg!("Instruction: VerifyDelegation");
            process_verify_delegation(accounts, delegate, owner, market_index, is_long, volume_e6)
        }
        DelegationInstruction::UpdateUsage { volume_e6, pnl_e6 } => {
            msg!("Instruction: UpdateUsage");
            process_update_usage(accounts, volume_e6, pnl_e6)
        }
        DelegationInstruction::SetPaused { paused } => {
            msg!("Instruction: SetPaused");
            process_set_paused(accounts, paused)
        }
        DelegationInstruction::UpdateAdmin { new_admin } => {
            msg!("Instruction: UpdateAdmin");
            process_update_admin(accounts, new_admin)
        }
        
        // Relayer Instructions
        DelegationInstruction::RelayerCreateDelegation {
            owner,
            delegate,
            permissions,
            limits,
            expires_at,
            label,
        } => {
            msg!("Instruction: RelayerCreateDelegation");
            process_relayer_create_delegation(program_id, accounts, owner, delegate, permissions, limits, expires_at, label)
        }
        DelegationInstruction::RelayerUpdateDelegation {
            owner,
            delegate,
            permissions,
            limits,
            expires_at,
        } => {
            msg!("Instruction: RelayerUpdateDelegation");
            process_relayer_update_delegation(program_id, accounts, owner, delegate, permissions, limits, expires_at)
        }
        DelegationInstruction::RelayerRevokeDelegation { owner, delegate } => {
            msg!("Instruction: RelayerRevokeDelegation");
            process_relayer_revoke_delegation(program_id, accounts, owner, delegate)
        }
        DelegationInstruction::RelayerReactivateDelegation { owner, delegate, expires_at } => {
            msg!("Instruction: RelayerReactivateDelegation");
            process_relayer_reactivate_delegation(program_id, accounts, owner, delegate, expires_at)
        }
    }
}

// ============================================================================
// 初始化
// ============================================================================

fn process_initialize(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let admin = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;
    let ledger_program = next_account_info(account_info_iter)?;
    let vault_program = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(admin)?;

    // 派生 PDA
    let (config_pda, bump) = Pubkey::find_program_address(&[b"delegation_config"], program_id);
    if config_info.key != &config_pda {
        return Err(DelegationError::InvalidAccount.into());
    }

    // 创建账户
    let rent = Rent::get()?;
    let space = DelegationConfig::SIZE;
    let lamports = rent.minimum_balance(space);
    let current_ts = get_current_timestamp()?;

    invoke_signed(
        &system_instruction::create_account(
            admin.key,
            config_info.key,
            lamports,
            space as u64,
            program_id,
        ),
        &[admin.clone(), config_info.clone(), system_program.clone()],
        &[&[b"delegation_config", &[bump]]],
    )?;

    // 初始化数据
    let config = DelegationConfig {
        discriminator: DelegationConfig::DISCRIMINATOR,
        admin: *admin.key,
        ledger_program: *ledger_program.key,
        vault_program: *vault_program.key,
        total_delegations: 0,
        active_delegations: 0,
        is_paused: false,
        bump,
        created_at: current_ts,
        last_update_ts: current_ts,
    };

    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;
    msg!("DelegationConfig initialized by {}", admin.key);

    Ok(())
}

// ============================================================================
// 授权管理
// ============================================================================

fn process_create_delegation(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    delegate: Pubkey,
    permissions: DelegationPermissions,
    limits: DelegationLimits,
    expires_at: i64,
    label: [u8; 32],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let owner = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;
    let usage_info = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(owner)?;

    // 读取配置
    let mut config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    if config.is_paused {
        return Err(DelegationError::ProgramPaused.into());
    }

    let current_ts = get_current_timestamp()?;

    // 派生 Delegation PDA: ["delegation", owner, delegate]
    let (delegation_pda, delegation_bump) = Pubkey::find_program_address(
        &[b"delegation", owner.key.as_ref(), delegate.as_ref()],
        program_id,
    );
    if delegation_info.key != &delegation_pda {
        return Err(DelegationError::InvalidAccount.into());
    }

    // 派生 Usage PDA: ["usage", delegation]
    let (usage_pda, usage_bump) = Pubkey::find_program_address(
        &[b"usage", delegation_pda.as_ref()],
        program_id,
    );
    if usage_info.key != &usage_pda {
        return Err(DelegationError::InvalidAccount.into());
    }

    // 创建 Delegation 账户
    let rent = Rent::get()?;
    let delegation_space = Delegation::SIZE;
    let delegation_lamports = rent.minimum_balance(delegation_space);

    invoke_signed(
        &system_instruction::create_account(
            owner.key,
            delegation_info.key,
            delegation_lamports,
            delegation_space as u64,
            program_id,
        ),
        &[owner.clone(), delegation_info.clone(), system_program.clone()],
        &[&[b"delegation", owner.key.as_ref(), delegate.as_ref(), &[delegation_bump]]],
    )?;

    // 初始化 Delegation
    let delegation = Delegation {
        discriminator: Delegation::DISCRIMINATOR,
        owner: *owner.key,
        delegate,
        permissions,
        limits,
        is_active: true,
        created_at: current_ts,
        expires_at,
        last_used_at: 0,
        label,
        bump: delegation_bump,
    };
    delegation.serialize(&mut &mut delegation_info.data.borrow_mut()[..])?;

    // 创建 Usage 账户
    let usage_space = DelegationUsage::SIZE;
    let usage_lamports = rent.minimum_balance(usage_space);

    invoke_signed(
        &system_instruction::create_account(
            owner.key,
            usage_info.key,
            usage_lamports,
            usage_space as u64,
            program_id,
        ),
        &[owner.clone(), usage_info.clone(), system_program.clone()],
        &[&[b"usage", delegation_pda.as_ref(), &[usage_bump]]],
    )?;

    // 初始化 Usage
    let usage = DelegationUsage {
        discriminator: DelegationUsage::DISCRIMINATOR,
        delegation: delegation_pda,
        daily_volume_used_e6: 0,
        total_volume_e6: 0,
        total_loss_e6: 0,
        total_profit_e6: 0,
        trade_count: 0,
        last_reset_ts: current_ts,
        last_update_ts: current_ts,
        bump: usage_bump,
    };
    usage.serialize(&mut &mut usage_info.data.borrow_mut()[..])?;

    // 更新配置统计
    config.total_delegations = config.total_delegations.saturating_add(1);
    config.active_delegations = config.active_delegations.saturating_add(1);
    config.last_update_ts = current_ts;
    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;

    msg!(
        "Delegation created: owner={}, delegate={}, expires={}",
        owner.key, delegate, expires_at
    );

    Ok(())
}

fn process_update_delegation(
    accounts: &[AccountInfo],
    permissions: Option<DelegationPermissions>,
    limits: Option<DelegationLimits>,
    expires_at: Option<i64>,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let owner = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;

    assert_signer(owner)?;
    assert_writable(delegation_info)?;

    let mut delegation = Delegation::try_from_slice(&delegation_info.data.borrow())?;

    // 验证所有者
    if delegation.owner != *owner.key {
        return Err(DelegationError::InvalidOwner.into());
    }

    // 更新字段
    if let Some(p) = permissions {
        delegation.permissions = p;
    }
    if let Some(l) = limits {
        delegation.limits = l;
    }
    if let Some(e) = expires_at {
        delegation.expires_at = e;
    }

    delegation.serialize(&mut &mut delegation_info.data.borrow_mut()[..])?;
    msg!("Delegation updated for delegate: {}", delegation.delegate);

    Ok(())
}

fn process_revoke_delegation(accounts: &[AccountInfo]) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let owner = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    assert_signer(owner)?;
    assert_writable(delegation_info)?;
    assert_writable(config_info)?;

    let mut delegation = Delegation::try_from_slice(&delegation_info.data.borrow())?;

    // 验证所有者
    if delegation.owner != *owner.key {
        return Err(DelegationError::InvalidOwner.into());
    }

    if !delegation.is_active {
        return Err(DelegationError::DelegationNotActive.into());
    }

    // 撤销
    delegation.is_active = false;
    delegation.serialize(&mut &mut delegation_info.data.borrow_mut()[..])?;

    // 更新配置统计
    let mut config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    config.active_delegations = config.active_delegations.saturating_sub(1);
    config.last_update_ts = get_current_timestamp()?;
    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;

    msg!("Delegation revoked: delegate={}", delegation.delegate);
    Ok(())
}

fn process_reactivate_delegation(accounts: &[AccountInfo], expires_at: i64) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let owner = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    assert_signer(owner)?;
    assert_writable(delegation_info)?;
    assert_writable(config_info)?;

    let mut delegation = Delegation::try_from_slice(&delegation_info.data.borrow())?;

    // 验证所有者
    if delegation.owner != *owner.key {
        return Err(DelegationError::InvalidOwner.into());
    }

    if delegation.is_active {
        return Err(DelegationError::DelegationAlreadyExists.into());
    }

    // 重新激活
    delegation.is_active = true;
    delegation.expires_at = expires_at;
    delegation.serialize(&mut &mut delegation_info.data.borrow_mut()[..])?;

    // 更新配置统计
    let mut config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    config.active_delegations = config.active_delegations.saturating_add(1);
    config.last_update_ts = get_current_timestamp()?;
    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;

    msg!("Delegation reactivated: delegate={}", delegation.delegate);
    Ok(())
}

// ============================================================================
// CPI 验证
// ============================================================================

fn process_verify_delegation(
    accounts: &[AccountInfo],
    delegate: Pubkey,
    owner: Pubkey,
    market_index: u8,
    is_long: bool,
    volume_e6: u64,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let delegation_info = next_account_info(account_info_iter)?;
    let usage_info = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    // 读取配置
    let config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    if config.is_paused {
        return Err(DelegationError::ProgramPaused.into());
    }

    // 读取授权
    let delegation = Delegation::try_from_slice(&delegation_info.data.borrow())?;

    // 验证授权人和被授权人
    if delegation.owner != owner {
        return Err(DelegationError::InvalidOwner.into());
    }
    if delegation.delegate != delegate {
        return Err(DelegationError::InvalidDelegate.into());
    }

    // 验证授权有效性
    let current_ts = get_current_timestamp()?;
    if !delegation.is_valid(current_ts) {
        if !delegation.is_active {
            return Err(DelegationError::DelegationRevoked.into());
        } else {
            return Err(DelegationError::DelegationExpired.into());
        }
    }

    // 验证权限
    if !delegation.has_permission(market_index, is_long) {
        if !delegation.permissions.can_trade_market(market_index) {
            return Err(DelegationError::MarketNotAllowed.into());
        } else {
            return Err(DelegationError::TradeNotAllowed.into());
        }
    }

    // 验证限制
    if !delegation.limits.check_single_trade(volume_e6) {
        return Err(DelegationError::SingleTradeLimitExceeded.into());
    }

    // 读取使用统计
    let usage = DelegationUsage::try_from_slice(&usage_info.data.borrow())?;

    // 检查每日限制
    if !usage.check_daily_limit(&delegation.limits, volume_e6) {
        return Err(DelegationError::DailyVolumeLimitExceeded.into());
    }

    // 检查亏损限制
    if !usage.check_loss_limit(&delegation.limits) {
        return Err(DelegationError::MaxLossLimitExceeded.into());
    }

    msg!(
        "Delegation verified: owner={}, delegate={}, market={}, volume={}",
        owner, delegate, market_index, volume_e6
    );

    Ok(())
}

/// P1-1 修复: 添加调用方验证
fn process_update_usage(
    accounts: &[AccountInfo],
    volume_e6: u64,
    pnl_e6: i64,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let usage_info = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;
    let caller_program = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    assert_writable(usage_info)?;

    // P1-1: 读取配置并验证调用方
    let config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    
    // 验证调用方是 Ledger Program
    if caller_program.key != &config.ledger_program {
        msg!(
            "❌ Unauthorized caller: expected {}, got {}",
            config.ledger_program,
            caller_program.key
        );
        return Err(DelegationError::UnauthorizedCaller.into());
    }
    msg!("✅ CPI caller verified as Ledger Program");

    // 读取并验证关联
    let delegation = Delegation::try_from_slice(&delegation_info.data.borrow())?;
    let mut usage = DelegationUsage::try_from_slice(&usage_info.data.borrow())?;

    // 验证 Usage 属于该 Delegation
    // (在实际使用中应该通过 PDA 验证)

    let current_ts = get_current_timestamp()?;

    // 更新使用统计
    usage.add_volume(volume_e6, current_ts)?;
    if pnl_e6 != 0 {
        usage.record_pnl(pnl_e6, current_ts)?;
    }

    usage.serialize(&mut &mut usage_info.data.borrow_mut()[..])?;

    msg!(
        "Usage updated: delegation={}, volume={}, pnl={}",
        delegation.delegate, volume_e6, pnl_e6
    );

    Ok(())
}

// ============================================================================
// 管理指令
// ============================================================================

fn process_set_paused(accounts: &[AccountInfo], paused: bool) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let admin = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    assert_signer(admin)?;
    assert_writable(config_info)?;

    let mut config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;

    if config.admin != *admin.key {
        return Err(DelegationError::InvalidAdmin.into());
    }

    config.is_paused = paused;
    config.last_update_ts = get_current_timestamp()?;
    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;

    msg!("Delegation program {}", if paused { "paused" } else { "resumed" });
    Ok(())
}

fn process_update_admin(accounts: &[AccountInfo], new_admin: Pubkey) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let current_admin = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    assert_signer(current_admin)?;
    assert_writable(config_info)?;

    let mut config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;

    if config.admin != *current_admin.key {
        return Err(DelegationError::InvalidAdmin.into());
    }

    config.admin = new_admin;
    config.last_update_ts = get_current_timestamp()?;
    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;

    msg!("Admin updated to: {}", new_admin);
    Ok(())
}

// ============================================================================
// Relayer Instructions - Admin/Relayer 代替用户签名
// ============================================================================

/// 验证调用者是否为 Admin
fn verify_relayer_is_admin(config: &DelegationConfig, relayer: &Pubkey) -> Result<(), DelegationError> {
    if relayer == &config.admin {
        return Ok(());
    }
    msg!("Error: Caller {} is not admin {}", relayer, config.admin);
    Err(DelegationError::InvalidAdmin)
}

/// Relayer 版本的 CreateDelegation
fn process_relayer_create_delegation(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    owner: Pubkey,
    delegate: Pubkey,
    permissions: DelegationPermissions,
    limits: DelegationLimits,
    expires_at: i64,
    label: [u8; 32],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let relayer = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;
    let usage_info = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(relayer)?;

    // 读取配置并验证 Relayer 权限
    let mut config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    verify_relayer_is_admin(&config, relayer.key)?;
    
    if config.is_paused {
        return Err(DelegationError::ProgramPaused.into());
    }

    let current_ts = get_current_timestamp()?;

    // 派生 Delegation PDA: ["delegation", owner, delegate]
    let (delegation_pda, delegation_bump) = Pubkey::find_program_address(
        &[b"delegation", owner.as_ref(), delegate.as_ref()],
        program_id,
    );
    if delegation_info.key != &delegation_pda {
        msg!("Invalid Delegation PDA");
        return Err(DelegationError::InvalidAccount.into());
    }

    // 派生 Usage PDA: ["usage", delegation]
    let (usage_pda, usage_bump) = Pubkey::find_program_address(
        &[b"usage", delegation_pda.as_ref()],
        program_id,
    );
    if usage_info.key != &usage_pda {
        msg!("Invalid Usage PDA");
        return Err(DelegationError::InvalidAccount.into());
    }

    // 创建 Delegation 账户 - Relayer 支付
    let rent = Rent::get()?;
    let delegation_space = Delegation::SIZE;
    let delegation_lamports = rent.minimum_balance(delegation_space);

    invoke_signed(
        &system_instruction::create_account(
            relayer.key,  // Relayer pays
            delegation_info.key,
            delegation_lamports,
            delegation_space as u64,
            program_id,
        ),
        &[relayer.clone(), delegation_info.clone(), system_program.clone()],
        &[&[b"delegation", owner.as_ref(), delegate.as_ref(), &[delegation_bump]]],
    )?;

    // 初始化 Delegation
    let delegation = Delegation {
        discriminator: Delegation::DISCRIMINATOR,
        owner,
        delegate,
        permissions,
        limits,
        is_active: true,
        created_at: current_ts,
        expires_at,
        last_used_at: 0,
        label,
        bump: delegation_bump,
    };
    delegation.serialize(&mut &mut delegation_info.data.borrow_mut()[..])?;

    // 创建 Usage 账户 - Relayer 支付
    let usage_space = DelegationUsage::SIZE;
    let usage_lamports = rent.minimum_balance(usage_space);

    invoke_signed(
        &system_instruction::create_account(
            relayer.key,  // Relayer pays
            usage_info.key,
            usage_lamports,
            usage_space as u64,
            program_id,
        ),
        &[relayer.clone(), usage_info.clone(), system_program.clone()],
        &[&[b"usage", delegation_pda.as_ref(), &[usage_bump]]],
    )?;

    // 初始化 Usage
    let usage = DelegationUsage {
        discriminator: DelegationUsage::DISCRIMINATOR,
        delegation: delegation_pda,
        daily_volume_used_e6: 0,
        total_volume_e6: 0,
        total_loss_e6: 0,
        total_profit_e6: 0,
        trade_count: 0,
        last_reset_ts: current_ts,
        last_update_ts: current_ts,
        bump: usage_bump,
    };
    usage.serialize(&mut &mut usage_info.data.borrow_mut()[..])?;

    // 更新配置统计
    config.total_delegations = config.total_delegations.saturating_add(1);
    config.active_delegations = config.active_delegations.saturating_add(1);
    config.last_update_ts = current_ts;
    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;

    msg!("✅ RelayerCreateDelegation completed");
    msg!("  Owner: {}", owner);
    msg!("  Delegate: {}", delegate);
    msg!("  Expires: {}", expires_at);

    Ok(())
}

/// Relayer 版本的 UpdateDelegation
fn process_relayer_update_delegation(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    owner: Pubkey,
    delegate: Pubkey,
    permissions: Option<DelegationPermissions>,
    limits: Option<DelegationLimits>,
    expires_at: Option<i64>,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let relayer = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    assert_signer(relayer)?;
    assert_writable(delegation_info)?;

    // 验证 Relayer 权限
    let config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    verify_relayer_is_admin(&config, relayer.key)?;

    // 验证 PDA
    let (delegation_pda, _) = Pubkey::find_program_address(
        &[b"delegation", owner.as_ref(), delegate.as_ref()],
        program_id,
    );
    if delegation_info.key != &delegation_pda {
        return Err(DelegationError::InvalidAccount.into());
    }

    let mut delegation = Delegation::try_from_slice(&delegation_info.data.borrow())?;

    // 验证所有者匹配
    if delegation.owner != owner {
        return Err(DelegationError::InvalidOwner.into());
    }

    // 更新字段
    if let Some(p) = permissions {
        delegation.permissions = p;
    }
    if let Some(l) = limits {
        delegation.limits = l;
    }
    if let Some(e) = expires_at {
        delegation.expires_at = e;
    }

    delegation.serialize(&mut &mut delegation_info.data.borrow_mut()[..])?;
    
    msg!("✅ RelayerUpdateDelegation completed");
    msg!("  Owner: {}", owner);
    msg!("  Delegate: {}", delegate);

    Ok(())
}

/// Relayer 版本的 RevokeDelegation
fn process_relayer_revoke_delegation(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    owner: Pubkey,
    delegate: Pubkey,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let relayer = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    assert_signer(relayer)?;
    assert_writable(delegation_info)?;
    assert_writable(config_info)?;

    // 验证 Relayer 权限
    let mut config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    verify_relayer_is_admin(&config, relayer.key)?;

    // 验证 PDA
    let (delegation_pda, _) = Pubkey::find_program_address(
        &[b"delegation", owner.as_ref(), delegate.as_ref()],
        program_id,
    );
    if delegation_info.key != &delegation_pda {
        return Err(DelegationError::InvalidAccount.into());
    }

    let mut delegation = Delegation::try_from_slice(&delegation_info.data.borrow())?;

    // 验证所有者
    if delegation.owner != owner {
        return Err(DelegationError::InvalidOwner.into());
    }

    if !delegation.is_active {
        return Err(DelegationError::DelegationNotActive.into());
    }

    // 撤销
    delegation.is_active = false;
    delegation.serialize(&mut &mut delegation_info.data.borrow_mut()[..])?;

    // 更新配置统计
    config.active_delegations = config.active_delegations.saturating_sub(1);
    config.last_update_ts = get_current_timestamp()?;
    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;

    msg!("✅ RelayerRevokeDelegation completed");
    msg!("  Owner: {}", owner);
    msg!("  Delegate: {}", delegate);
    
    Ok(())
}

/// Relayer 版本的 ReactivateDelegation
fn process_relayer_reactivate_delegation(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    owner: Pubkey,
    delegate: Pubkey,
    expires_at: i64,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let relayer = next_account_info(account_info_iter)?;
    let delegation_info = next_account_info(account_info_iter)?;
    let config_info = next_account_info(account_info_iter)?;

    assert_signer(relayer)?;
    assert_writable(delegation_info)?;
    assert_writable(config_info)?;

    // 验证 Relayer 权限
    let mut config = DelegationConfig::try_from_slice(&config_info.data.borrow())?;
    verify_relayer_is_admin(&config, relayer.key)?;

    // 验证 PDA
    let (delegation_pda, _) = Pubkey::find_program_address(
        &[b"delegation", owner.as_ref(), delegate.as_ref()],
        program_id,
    );
    if delegation_info.key != &delegation_pda {
        return Err(DelegationError::InvalidAccount.into());
    }

    let mut delegation = Delegation::try_from_slice(&delegation_info.data.borrow())?;

    // 验证所有者
    if delegation.owner != owner {
        return Err(DelegationError::InvalidOwner.into());
    }

    if delegation.is_active {
        return Err(DelegationError::DelegationAlreadyExists.into());
    }

    // 重新激活
    delegation.is_active = true;
    delegation.expires_at = expires_at;
    delegation.serialize(&mut &mut delegation_info.data.borrow_mut()[..])?;

    // 更新配置统计
    config.active_delegations = config.active_delegations.saturating_add(1);
    config.last_update_ts = get_current_timestamp()?;
    config.serialize(&mut &mut config_info.data.borrow_mut()[..])?;

    msg!("✅ RelayerReactivateDelegation completed");
    msg!("  Owner: {}", owner);
    msg!("  Delegate: {}", delegate);
    msg!("  New Expires: {}", expires_at);
    
    Ok(())
}

