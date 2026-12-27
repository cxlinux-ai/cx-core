//! License enforcement at startup
//!
//! The free Core tier needs no license. A license that is present must be valid.

use super::{get_subscription_manager, License, LicenseError, LicenseValidator, SubscriptionTier};
use anyhow::{anyhow, Result};

/// Result of license check
#[derive(Debug)]
pub enum LicenseCheckResult {
    /// License is valid
    Valid(License),
    /// No license found: the free Core tier applies
    Unlicensed,
    /// License expired
    Expired,
    /// License invalid (hardware mismatch, revoked, etc.)
    Invalid(String),
    /// Need to validate online (grace period expired)
    NeedsOnlineValidation,
}

/// Check license status at startup
pub fn check_license_on_startup() -> LicenseCheckResult {
    let manager = get_subscription_manager();
    let manager = manager.read();

    match manager.license() {
        Some(license) => {
            // Check if license is valid
            if license.is_expired() {
                return LicenseCheckResult::Expired;
            }

            // Check hardware fingerprint
            let validator = LicenseValidator::new();
            if !license.is_valid_for_hardware(validator.hardware_fingerprint()) {
                return LicenseCheckResult::Invalid("License bound to different hardware".into());
            }

            // Check grace period
            if let Some(last_validated) = license.last_validated {
                let days_since = (chrono::Utc::now() - last_validated).num_days();
                if days_since > 7 {
                    return LicenseCheckResult::NeedsOnlineValidation;
                }
            }

            LicenseCheckResult::Valid(license.clone())
        }
        None => LicenseCheckResult::Unlicensed,
    }
}

/// Apply the license found at startup. Never blocks: the terminal itself is free.
///
/// CX Terminal: a license that is missing, expired, invalid or cannot be validated
/// leaves the terminal on the free Core tier, with paid features locked, and says why.
pub fn enforce_license() -> Result<()> {
    let problem = match check_license_on_startup() {
        LicenseCheckResult::Valid(_license) => {
            log::info!("License valid, proceeding with startup");
            return Ok(());
        }
        LicenseCheckResult::Unlicensed => {
            log::info!("No license found, starting on the free Core tier");
            return Ok(());
        }
        // The stored date is from activation or the last check, so a renewed
        // subscription looks expired until the server is asked.
        LicenseCheckResult::Expired => match try_online_validation() {
            Ok(()) => {
                log::info!("License renewed, proceeding with startup");
                return Ok(());
            }
            Err(e) => {
                log::warn!("License expired: {}", e);
                "Your license has expired. Renew at https://cxlinux.com/pricing".to_string()
            }
        },
        LicenseCheckResult::Invalid(reason) => {
            log::error!("License invalid: {}", reason);
            format!(
                "Your license is not valid ({}). Run `cx activate <your-license-key>` or \
                 contact support@cxlinux.com",
                reason
            )
        }
        LicenseCheckResult::NeedsOnlineValidation => match try_online_validation() {
            Ok(()) => {
                log::info!("Online validation successful");
                return Ok(());
            }
            Err(e) => {
                log::error!("Online validation failed: {}", e);
                "Your license could not be validated. Check your internet connection, or run \
                 `cx activate <your-license-key>` again"
                    .to_string()
            }
        },
    };

    get_subscription_manager().write().use_free_tier();
    let notice = free_tier_notice(&problem);
    wezterm_toast_notification::persistent_toast_notification("CX Terminal", &notice);
    eprintln!("CX Terminal: {}", notice);
    Ok(())
}

fn free_tier_notice(problem: &str) -> String {
    format!(
        "{}. Until then CX Terminal runs on the free Core tier and paid features are off.",
        problem.trim_end_matches('.')
    )
}

/// Try to validate license online
fn try_online_validation() -> Result<()> {
    let manager = get_subscription_manager();
    let mut manager = manager.write();

    // Get mutable license
    if let Some(license) = manager.license().cloned() {
        let validator = LicenseValidator::new();
        let mut license = license;

        // Use tokio runtime for async validation
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async { validator.validate_online(&mut license).await })
            .map_err(|e| anyhow!("Online validation failed: {}", e))?;

        // Update the license in manager
        manager.update_license(license)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_says_what_still_works() {
        let notice = free_tier_notice("Your license has expired.");
        assert!(notice.starts_with("Your license has expired. Until then"));
        assert!(notice.contains("free Core tier"));
    }

    #[test]
    fn test_license_check_no_license() {
        // Without a license file, should return Unlicensed
        // This test relies on no license being present
        let result = check_license_on_startup();
        assert!(matches!(
            result,
            LicenseCheckResult::Unlicensed | LicenseCheckResult::Valid(_)
        ));
    }
}
