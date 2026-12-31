#![cfg(target_os = "android")]

use slint::android::AndroidApp;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    if slint::android::init(app).is_ok() {
        let _ = rustyfy::run();
    }
}
