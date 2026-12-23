//! Launch at login. Works only when running from a signed `.app` bundle.

use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::language::Text;

pub fn is_enabled() -> bool {
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

/// Returns a message to show the user if the operation fails.
pub fn set_enabled(enabled: bool, text: &Text) -> Result<(), String> {
    let service = unsafe { SMAppService::mainAppService() };
    let result = unsafe {
        if enabled {
            service.registerAndReturnError()
        } else {
            service.unregisterAndReturnError()
        }
    };
    result.map_err(|error| error.localizedDescription().to_string())?;

    if enabled && unsafe { service.status() } == SMAppServiceStatus::RequiresApproval {
        return Err(text.login_needs_approval.to_owned());
    }
    Ok(())
}
