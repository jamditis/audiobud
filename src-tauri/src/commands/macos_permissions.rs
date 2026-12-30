use tauri::AppHandle;

#[cfg(target_os = "macos")]
fn open_privacy_pane(app: &AppHandle, pane: &str) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;

    app.opener()
        .open_url(
            format!("x-apple.systempreferences:com.apple.preference.security?{pane}"),
            None::<String>,
        )
        .map_err(|e| format!("Failed to open the {pane} settings: {e}"))
}

/// Ask macOS for permission to type into other apps, then open the settings
/// pane where the user gives it.
///
/// `AXIsProcessTrustedWithOptions` does nothing in a sandboxed app: no prompt,
/// and the app is not offered in System Settings. `CGRequestPostEventAccess`
/// works there and puts the app in the "Recently Requested" menu. macOS 27.3
/// shows no prompt for it, and older versions show one only once, so the pane
/// always opens.
#[specta::specta]
#[tauri::command]
pub async fn request_macos_accessibility(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGRequestPostEventAccess() -> bool;
        }

        // SAFETY: the function takes no arguments and has no preconditions.
        let granted = unsafe { CGRequestPostEventAccess() };
        log::info!("Requested macOS event access: granted={granted}");
        open_privacy_pane(&app, "Privacy_Accessibility")
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err("Requesting accessibility access is only supported on macOS".to_string())
    }
}

/// Ask macOS for the microphone. macOS asks the user only once, so after a
/// refusal this opens the settings pane instead.
#[specta::specta]
#[tauri::command]
pub async fn request_macos_microphone(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use objc2::{class, msg_send, runtime::AnyObject};

        #[link(name = "AVFoundation", kind = "framework")]
        extern "C" {
            static AVMediaTypeAudio: *const AnyObject;
        }
        const NOT_DETERMINED: isize = 0;

        // SAFETY: AVMediaTypeAudio is a constant NSString that lives as long as
        // the process, and the method returns an NSInteger enum.
        let status: isize = unsafe {
            msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: AVMediaTypeAudio]
        };
        if status == NOT_DETERMINED {
            tauri_plugin_macos_permissions::request_microphone_permission().await
        } else {
            open_privacy_pane(&app, "Privacy_Microphone")
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err("Requesting the macOS microphone is only supported on macOS".to_string())
    }
}
