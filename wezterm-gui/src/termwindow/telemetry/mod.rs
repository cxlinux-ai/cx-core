// CX Terminal: Telemetry Dashboard
// Shows system stats, Git status, and AI suggestions

pub mod data;
pub mod panel;

pub use data::TelemetryData;
pub use panel::TelemetryPanel;

/// The folder a pane reports, when it is on this machine. Shell integration reports
/// `file://<this host>/path`, which `Url::to_file_path` rejects for any host but localhost.
pub fn local_path(url: &url::Url) -> Option<std::path::PathBuf> {
    let mut url = url.clone();
    let this_host = gethostname::gethostname();
    if let Some(host) = url.host_str() {
        if this_host.to_string_lossy().eq_ignore_ascii_case(host) {
            url.set_host(Some("localhost")).ok()?;
        } else if !host.eq_ignore_ascii_case("localhost") {
            // On Windows `to_file_path` would turn another host into a network path.
            return None;
        }
    }
    url.to_file_path().ok()
}

#[cfg(all(test, unix))]
mod tests {
    use super::local_path;

    #[test]
    fn only_folders_on_this_machine_are_local() {
        let host = gethostname::gethostname();
        let path = |url: &str| local_path(&url::Url::parse(url).unwrap());
        let expected = Some(std::path::PathBuf::from("/tmp/my project"));
        assert_eq!(
            path(&format!(
                "file://{}/tmp/my%20project",
                host.to_string_lossy()
            )),
            expected
        );
        assert_eq!(path("file:///tmp/my%20project"), expected);
        assert_eq!(path("file://elsewhere.example/tmp/my%20project"), None);
    }
}
