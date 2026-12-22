//! The actions that leave the launcher.
use crate::apps::App;
use std::cell::OnceCell;
use tizenforge_app::AppControl;
use tizenforge_packages::{AppState, ApplicationManager, ApplicationRunningContext};
use tizenforge_system::{Input, InputSource, Inputs, UiSound, UiSounds, Vconf};

/// Plays a navigation sound of the TV. The TV plays none when the user switched off its sound feedback.
pub fn play(sound: UiSound) {
    thread_local! { static SOUNDS: OnceCell<Option<UiSounds>> = const { OnceCell::new() }; }
    SOUNDS.with(|sounds| {
        let sounds = sounds.get_or_init(|| UiSounds::new().map_err(|e| log::warn!("launcher: navigation sounds: {e}")).ok());
        if let Some(sounds) = sounds {
            sounds.play(sound);
        }
    });
}

pub fn inputs() -> Option<Vec<Input>> {
    Inputs::list().map_err(|e| log::warn!("launcher: list inputs: {e}")).ok()
}

pub fn switch_to(source: InputSource) -> bool {
    Inputs::select(source).map_err(|e| log::error!("launcher: switch input: {e}")).is_ok()
}

/// The connection for the status icon: 0 none, 1 WiFi, 2 Ethernet, 3 WiFi that connects, and the WiFi strength 0 to 4.
pub fn network() -> (i32, i32) {
    let wifi = wifi_link();
    // memory/dnet/status is 2 for WiFi and 3 for Ethernet, as VCONFKEY_NETWORK_STATUS.
    let kind = match Vconf::get::<i32>("memory/dnet/status") {
        Ok(Some(2)) => 1,
        Ok(Some(3)) => 2,
        // memory/dnet/wifi stays 1 while the WiFi is on without a network, so only a link that is up shows a connect.
        Ok(_) if Vconf::get::<i32>("memory/dnet/wifi").ok().flatten() == Some(1) && wifi.is_some_and(|l| l.up) => 3,
        Ok(_) => 0,
        Err(e) => {
            log::debug!("launcher: network status: {e}");
            0
        }
    };
    let bars = if kind == 1 { wifi.and_then(|l| l.dbm).map_or(0, bars) } else { 0 };
    (kind, bars)
}

#[derive(Clone, Copy)]
struct WifiLink {
    up: bool,
    dbm: Option<i32>,
}

/// The first wireless interface of /proc/net/wireless. Its operstate is "dormant" during the WPA handshake.
fn wifi_link() -> Option<WifiLink> {
    let table = std::fs::read_to_string("/proc/net/wireless").ok()?;
    let (name, dbm) = parse_wireless(&table)?;
    let state = std::fs::read_to_string(format!("/sys/class/net/{name}/operstate")).unwrap_or_default();
    Some(WifiLink { up: matches!(state.trim(), "up" | "dormant"), dbm })
}

/// The interface name and the signal level in dBm of the first row.
fn parse_wireless(table: &str) -> Option<(String, Option<i32>)> {
    let row = table.lines().nth(2)?;
    let (name, values) = row.split_once(':')?;
    let level = values.split_whitespace().nth(2).and_then(|v| v.trim_end_matches('.').parse::<i32>().ok());
    // The kernel prints the signed dBm value as an unsigned byte, and 0 means no value.
    let dbm = level.filter(|&l| l != 0).map(|l| if l > 0 { l - 256 } else { l });
    Some((name.trim().to_string(), dbm))
}

// net-config of the TV sets memory/wifi/strength to 0 a short time after a connect, so the launcher uses the kernel level.
fn bars(dbm: i32) -> i32 {
    match dbm {
        d if d >= -63 => 4,
        d if d >= -74 => 3,
        d if d >= -82 => 2,
        d if d >= -94 => 1,
        _ => 0,
    }
}

/// Samsung's network setup, which starts with the choice of WiFi or cable.
pub fn open_network_settings() {
    open("org.tizen.NetworkSetting-Tizen");
}

/// The apps that run in the foreground or in the background and that the user can see in the library.
pub fn running(apps: &[App]) -> Vec<(usize, ApplicationRunningContext)> {
    let contexts = ApplicationManager::running_applications().unwrap_or_else(|e| {
        log::warn!("launcher: running apps: {e}");
        Vec::new()
    });
    contexts
        .into_iter()
        .filter(|c| matches!(c.state, AppState::Foreground | AppState::Background))
        .filter_map(|c| apps.iter().position(|a| a.id == c.application_id).map(|i| (i, c)))
        .collect()
}

/// Asks an app to end. The app can need some time, and it can ignore the request.
pub fn close(context: &ApplicationRunningContext) {
    log::info!("launcher: close {} as {}", context.application_id, context.process_id);
    if let Err(e) = ApplicationManager::terminate_background_application(context) {
        log::warn!("launcher: close {}: {e}", context.application_id);
    }
}

/// Brings a running app to the front, or starts it.
pub fn open(id: &str) -> bool {
    AppControl::new(id).send_launch_request().map_err(|e| log::error!("launcher: start {id}: {e}")).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE
 face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22
 wlan0: 0000   16.  189.  166.       0      0      0      0      0        0
";

    #[test]
    fn the_level_byte_reads_as_negative_dbm() {
        assert_eq!(parse_wireless(TABLE), Some(("wlan0".into(), Some(-67))));
        assert_eq!(bars(-67), 3);
    }

    #[test]
    fn a_link_without_a_level_has_no_dbm() {
        let table = TABLE.replace("189.", "0.");
        assert_eq!(parse_wireless(&table), Some(("wlan0".into(), None)));
        assert_eq!(parse_wireless(&TABLE.replace("189.", "-50.")), Some(("wlan0".into(), Some(-50))));
    }

    #[test]
    fn no_wireless_interface_gives_nothing() {
        assert_eq!(parse_wireless(&TABLE.lines().take(2).collect::<Vec<_>>().join("\n")), None);
    }
}
