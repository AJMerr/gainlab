//! The rest timer's notification. The countdown itself is drawn by the UI; this side makes
//! sure a notification still arrives when the screen is off or the app is in the background.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_notification::{NotificationExt, PermissionState};

use crate::AppState;

#[derive(Default)]
pub struct RestTimer {
    /// Bumped on every start or cancel; a sleeping timer only fires if it's still current.
    generation: AtomicU64,
}

impl RestTimer {
    pub fn start<R: Runtime>(&self, app: &AppHandle<R>, seconds: u64, next: String) {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let notifications = app.notification();
        if notifications.permission_state().ok() != Some(PermissionState::Granted) {
            let _ = notifications.request_permission();
        }
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            let current = app
                .state::<AppState>()
                .rest
                .generation
                .load(Ordering::SeqCst);
            if current == generation {
                let _ = app
                    .notification()
                    .builder()
                    .title("Rest's up")
                    .body(next)
                    .show();
            }
        });
    }

    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }
}
