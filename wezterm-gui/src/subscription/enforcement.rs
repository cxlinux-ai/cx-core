//! License enforcement at startup
//!
//! The free Core tier needs no license. A license that is present must be valid.

use super::{get_subscription_manager, License, LicenseError, LicenseValidator, SubscriptionTier};
use anyhow::Result;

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

/// Apply the license found at startup. Never blocks or waits: the terminal itself is free.
///
/// CX Terminal: a license that is missing, expired, invalid or cannot be validated
/// leaves the terminal on the free Core tier, with paid features locked, and says why.
pub fn enforce_license() -> Result<()> {
    // CX Terminal: a license file that cannot be read is not the same as no license.
    if let Err(err) = LicenseValidator::new().load_license() {
        if !matches!(err, LicenseError::NotFound) {
            log::error!("License file unreadable: {}", err);
            report_free_tier(
                "Your license file could not be read. Run `cx activate <your-license-key>` \
                 again, or contact support@cxlinux.com",
            );
            return Ok(());
        }
    }

    match check_license_on_startup() {
        LicenseCheckResult::Valid(_license) => {
            log::info!("License valid, proceeding with startup");
        }
        LicenseCheckResult::Unlicensed => {
            log::info!("No license found, starting on the free Core tier");
        }
        LicenseCheckResult::Invalid(reason) => {
            log::error!("License invalid: {}", reason);
            report_free_tier(&format!(
                "Your license is not valid ({}). Run `cx activate <your-license-key>` or \
                 contact support@cxlinux.com",
                reason
            ));
        }
        // The stored date is from activation or the last check, so a renewed
        // subscription looks expired until the server is asked. The server is asked
        // from another thread: a slow or silent server must not delay the window.
        LicenseCheckResult::Expired => validate_in_background(true),
        LicenseCheckResult::NeedsOnlineValidation => validate_in_background(false),
    }
    Ok(())
}

/// Lock paid features and tell the user why, on stderr and as a notification.
fn report_free_tier(problem: &str) {
    get_subscription_manager().write().use_free_tier();
    let notice = free_tier_notice(problem);
    wezterm_toast_notification::persistent_toast_notification("CX Terminal", &notice);
    eprintln!("CX Terminal: {}", notice);
}

fn free_tier_notice(problem: &str) -> String {
    format!(
        "{}. Until then CX Terminal runs on the free Core tier and paid features are off.",
        problem.trim_end_matches('.')
    )
}

/// What to tell the user when the license server did not confirm the license.
fn validation_problem(err: &LicenseError, was_expired: bool) -> String {
    match err {
        LicenseError::Revoked => {
            "Your license has been revoked. Contact support@cxlinux.com".to_string()
        }
        LicenseError::InvalidKey(reason) => format!(
            "The license server did not accept your license ({}). Run \
             `cx activate <your-license-key>` again, or contact support@cxlinux.com",
            reason
        ),
        LicenseError::Expired => {
            "Your license has expired. Renew at https://cxlinux.com/pricing".to_string()
        }
        _ if was_expired => "Your license has expired and the license server could not be \
                             reached to check for a renewal. Renew at https://cxlinux.com/pricing"
            .to_string(),
        _ => "Your license could not be validated because the license server could not be \
              reached. Check your internet connection"
            .to_string(),
    }
}

/// Ask the license server about the stored license without holding up startup.
fn validate_in_background(was_expired: bool) {
    let spawned = std::thread::Builder::new()
        .name("cx-license-check".into())
        .spawn(move || match try_online_validation() {
            Ok(()) => log::info!("License validated online"),
            Err(err) => {
                log::warn!("Online license validation failed: {}", err);
                report_free_tier(&validation_problem(&err, was_expired));
            }
        });
    if let Err(err) = spawned {
        log::error!("Could not start the license check: {}", err);
        report_free_tier(&validation_problem(
            &LicenseError::ServerUnreachable,
            was_expired,
        ));
    }
}

/// Validate the stored license online and apply the result.
///
/// The manager is locked only to read the license and to store the answer, never
/// while waiting for the server.
fn try_online_validation() -> Result<(), LicenseError> {
    let Some(mut license) = get_subscription_manager().read().license().cloned() else {
        return Ok(());
    };

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| LicenseError::NetworkError(e.to_string()))?;
    let validator = LicenseValidator::new();
    let result = rt.block_on(validator.validate_online(&mut license));

    let stored = validator.load_license().ok();
    let current = license_to_apply(license, result, stored)?;
    get_subscription_manager().write().update_license(current)
}

/// A license activated while the request was in flight replaces the one that
/// was checked, whether that check passed or failed.
fn license_to_apply(
    checked: License,
    result: Result<(), LicenseError>,
    stored: Option<License>,
) -> Result<License, LicenseError> {
    match stored {
        Some(stored) if stored.key != checked.key => Ok(stored),
        _ => result.map(|()| checked),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_license_activated_during_the_check_replaces_the_checked_one() {
        let license = |key: &str| License {
            id: key.into(),
            email: String::new(),
            name: None,
            tier: SubscriptionTier::Pro,
            key: key.into(),
            issued_at: chrono::Utc::now(),
            expires_at: chrono::Utc::now() + chrono::Duration::days(30),
            hardware_fingerprint: None,
            last_validated: None,
            stripe_customer_id: None,
            stripe_subscription_id: None,
            organization_id: None,
            organization_name: None,
            metadata: Default::default(),
        };
        let applied = |result, stored: Option<&str>| {
            license_to_apply(license("old"), result, stored.map(license)).map(|l| l.key)
        };
        // The old key was rejected, but a new one was activated meanwhile.
        assert_eq!(
            applied(Err(LicenseError::Revoked), Some("new")).unwrap(),
            "new"
        );
        assert_eq!(applied(Ok(()), Some("new")).unwrap(), "new");
        assert_eq!(applied(Ok(()), Some("old")).unwrap(), "old");
        assert_eq!(applied(Ok(()), None).unwrap(), "old");
        // Nothing replaced it: the failure stands.
        assert!(matches!(
            applied(Err(LicenseError::Revoked), Some("old")),
            Err(LicenseError::Revoked)
        ));
        assert!(applied(Err(LicenseError::Revoked), None).is_err());
    }

    #[test]
    fn a_rejected_license_is_not_blamed_on_the_network() {
        let revoked = validation_problem(&LicenseError::Revoked, false);
        assert!(revoked.contains("revoked") && !revoked.contains("internet"));
        let rejected = validation_problem(
            &LicenseError::InvalidKey("not activated on this device".into()),
            false,
        );
        assert!(rejected.contains("not activated on this device"));
        assert!(rejected.contains("cx activate") && !rejected.contains("internet"));
        let offline = validation_problem(&LicenseError::NetworkError("timed out".into()), false);
        assert!(offline.contains("internet"));
        let expired = validation_problem(&LicenseError::NetworkError("timed out".into()), true);
        assert!(expired.contains("expired") && expired.contains("pricing"));
    }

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
