//! 로그인 시 자동 실행. 서명된 `.app`으로 실행할 때만 동작한다.

use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::language::Text;

pub fn is_enabled() -> bool {
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

/// 실패하면 사용자에게 보여줄 메시지를 돌려준다.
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
