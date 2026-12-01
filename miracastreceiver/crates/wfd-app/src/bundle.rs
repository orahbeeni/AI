//! Inside `Miracast Receiver.app` GStreamer and its plugins travel with the
//! binary (see `scripts/build-macos.sh`), so nothing else has to be installed.

/// Points GStreamer at the bundle's plugins and away from any copy installed on
/// this Mac. Does nothing when not running from such a bundle.
///
/// Must be called before any other thread exists, because it sets environment
/// variables.
pub fn use_bundled_gstreamer() {
    let Ok(exe) = std::env::current_exe().and_then(|p| p.canonicalize()) else { return };
    let Some(contents) = exe.parent().and_then(|p| p.parent()) else { return };
    let plugins = contents.join("PlugIns/gstreamer");
    if !plugins.is_dir() {
        return;
    }
    let mut vars = vec![
        ("GST_PLUGIN_SYSTEM_PATH_1_0", plugins.clone()),
        ("GST_PLUGIN_PATH_1_0", plugins),
        ("GST_PLUGIN_SCANNER_1_0", contents.join("Helpers/gst-plugin-scanner")),
        // GLib would otherwise load modules built against an installed copy of itself.
        ("GIO_MODULE_DIR", contents.join("PlugIns/gio-modules")),
    ];
    // Keep the plugin cache apart from the one an installed GStreamer writes.
    if let Some(home) = std::env::var_os("HOME") {
        let cache = std::path::PathBuf::from(home).join("Library/Caches/miracast-receiver");
        vars.push(("GST_REGISTRY_1_0", cache.join("gstreamer-registry.bin")));
    }
    for (name, value) in vars {
        // SAFETY: no other thread is running yet (see above).
        unsafe { std::env::set_var(name, value) };
    }
}
