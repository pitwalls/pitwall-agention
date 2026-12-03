//! A private, pinned Node runtime. No global installation or npm command.
use super::*;
use pitwall_extension::programs;
const BASE: &str = "https://github.com/pitwalls/pitwall-agention/releases/download/node-runtime-v24.23.0/";
pub struct Asset { pub target: &'static str, pub file: &'static str, pub sha256: &'static str, pub unpacked_sha256: &'static str }
include!("runtime_assets.rs");
#[derive(Default)]
pub(super) struct Runtime { pub task: Option<u32>, pub target: Option<String>, pub tailscale: Option<u32> }
fn asset(target: &str) -> Option<&'static Asset> { ASSETS.iter().find(|a| a.target == target) }
fn destination(target: &str) -> &'static str {
    if target.starts_with("windows-") { "bin/node-v24.23.0.exe" } else { "bin/node-v24.23.0" }
}
pub(super) fn command() -> programs::Command {
    let target = programs::platform().unwrap_or_default();
    programs::Command::new(format!("{{data}}/{}", destination(&target)))
}
impl Inbox {
    pub(super) fn prepare_runtime(&mut self, cx: &mut Cx<Self>) {
        if self.runtime.task.is_some() { return; }
        let target = match programs::platform() {
            Ok(t) => t,
            Err(_) => { self.local_runtime_failed("Allow Programs to prepare the included server runtime.", cx); return; }
        };
        let Some(runtime) = asset(&target) else {
            self.local_runtime_failed("The included server runtime is not available for this computer. Connect to an existing server instead.", cx); return;
        };
        self.runtime.target = Some(target.clone());
        match programs::ensure_download(&format!("{BASE}{}", runtime.file), runtime.sha256, runtime.unpacked_sha256, destination(&target)) {
            Ok(task) => { self.runtime.task = Some(task); self.feedback("Preparing the private server runtime. No separate Node.js installation is needed.", Tone::Info); }
            Err(_) => self.local_runtime_failed("Could not prepare the private runtime. Check Programs access and retry.", cx),
        }
        cx.notify();
    }
    pub(super) fn runtime_event(&mut self, event: &Event, cx: &mut Cx<Self>) -> bool {
        if let Event::ProgramFinished(done) = event {
            if self.runtime.tailscale == Some(done.task) {
                self.runtime.tailscale = None;
                self.feedback(if done.exit == Some(0) { "Tailscale opened. Connect it to the same tailnet as your server, then return here." } else { "Could not open Tailscale. Open the installed app from Applications and connect, then return here." }, if done.exit == Some(0) { Tone::Info } else { Tone::Warn });
                cx.notify(); return true;
            }
        }
        let Event::DownloadFinished(done) = event else { return false };
        if self.runtime.task != Some(done.task) { return false; }
        self.runtime.task = None;
        match &done.outcome {
            Ok(path) => {
                let Some(runtime) = self.runtime.target.as_deref().and_then(asset) else { return true; };
                if path != destination(runtime.target) {
                    self.local_runtime_failed("The runtime was prepared at an unexpected location. Nothing was started.", cx);
                } else { self.runtime_prepared(cx); }
            }
            Err(reason) => self.local_runtime_failed(&format!("Could not download or verify the private server runtime. {}", reason.chars().take(240).collect::<String>()), cx),
        }
        cx.notify(); true
    }
    pub(super) fn open_tailscale(&mut self, cx: &mut Cx<Self>) {
        match programs::platform() {
            Ok(target) if target.starts_with("macos-") => {
                match programs::run(&programs::Command::new("open").args(["-a", "Tailscale"]), Duration::from_secs(15)) {
                    Ok(task) => { self.runtime.tailscale = Some(task); self.feedback("Opening Tailscale. Review the command approval in Pitwall.", Tone::Info); }
                    Err(_) => self.feedback("Could not open Tailscale. Allow Programs or open it from Applications.", Tone::Warn),
                }
            }
            Ok(_) => self.feedback("Open Tailscale from your computer's apps or system tray, connect to your tailnet, then return here.", Tone::Info),
            Err(_) => { let _ = settings::open_permission("programs"); self.feedback("Allow Programs to open Tailscale, or open the app yourself and return here.", Tone::Warn); }
        }
        cx.notify();
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn every_supported_target_has_a_fixed_runtime_and_path() {
        for target in ["macos-aarch64", "macos-x86_64", "linux-aarch64", "linux-x86_64", "windows-aarch64", "windows-x86_64"] {
            let a = asset(target).unwrap(); assert_eq!(a.sha256.len(), 64); assert!(a.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert_eq!(destination(target).ends_with(".exe"), target.starts_with("windows-"));
        }
        assert!(asset("unknown-target").is_none()); assert_eq!(ASSETS.len(), 6);
    }
}
