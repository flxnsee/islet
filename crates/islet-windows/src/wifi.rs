//! The Wi-Fi networks in reach, through the native Wi-Fi API.
//!
//! Connecting works for networks Windows knows and for open ones. A new
//! network with a password is left to Windows' own settings, so Islet
//! never handles one.

use islet_core::quick::{WifiNetwork, bars, network_list};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SUCCESS, HANDLE, WIN32_ERROR};
use windows::Win32::NetworkManagement::WiFi::{
    DOT11_SSID, WLAN_API_VERSION_2_0, WLAN_AVAILABLE_NETWORK, WLAN_AVAILABLE_NETWORK_CONNECTED,
    WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_PARAMETERS,
    WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanConnect,
    WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle, WlanScan,
    wlan_connection_mode_discovery_unsecure, wlan_connection_mode_profile,
};
use windows::core::{GUID, PCWSTR};

/// What an adapter says about the networks in reach.
type Listed = Result<Vec<WLAN_AVAILABLE_NETWORK>, WifiError>;

/// Errors from listing networks or connecting to one.
#[derive(Debug, thiserror::Error)]
pub enum WifiError {
    /// Since Windows 11 24H2, listing networks takes the location
    /// permission, since they tell where the PC is.
    #[error("windows only lists networks when apps may know the location")]
    Location,
    #[error("the network needs a password")]
    Password,
    #[error("the network is out of reach")]
    Missing,
    #[error("wi-fi is unavailable")]
    Unavailable(#[source] windows::core::Error),
}

fn check(code: u32) -> Result<(), WifiError> {
    match WIN32_ERROR(code) {
        ERROR_SUCCESS => Ok(()),
        ERROR_ACCESS_DENIED => Err(WifiError::Location),
        code => Err(WifiError::Unavailable(code.into())),
    }
}

/// A connection to the Wi-Fi service, closed when dropped.
struct Client(HANDLE);

impl Client {
    fn open() -> Result<Self, WifiError> {
        let mut version = 0;
        let mut handle = HANDLE::default();
        // SAFETY: both outlive the call.
        check(unsafe {
            WlanOpenHandle(
                WLAN_API_VERSION_2_0,
                None,
                &raw mut version,
                &raw mut handle,
            )
        })?;
        Ok(Self(handle))
    }

    /// The Wi-Fi adapters.
    fn adapters(&self) -> Result<Vec<GUID>, WifiError> {
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        // SAFETY: on success the list holds as many entries as it says,
        // right after one another, until it is freed here.
        unsafe {
            check(WlanEnumInterfaces(self.0, None, &raw mut list))?;
            let count = (*list).dwNumberOfItems as usize;
            let first = (&raw const (*list).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
            let adapters = (0..count).map(|i| (*first.add(i)).InterfaceGuid).collect();
            WlanFreeMemory(list.cast());
            Ok(adapters)
        }
    }

    fn networks(&self, adapter: &GUID) -> Listed {
        let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        // SAFETY: as in `adapters`.
        unsafe {
            check(WlanGetAvailableNetworkList(
                self.0,
                adapter,
                0,
                None,
                &raw mut list,
            ))?;
            let count = (*list).dwNumberOfItems as usize;
            let first = (&raw const (*list).Network).cast::<WLAN_AVAILABLE_NETWORK>();
            let networks = (0..count).map(|i| *first.add(i)).collect();
            WlanFreeMemory(list.cast());
            Ok(networks)
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // SAFETY: the handle came from `WlanOpenHandle` and is closed once.
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

fn ssid_name(ssid: &DOT11_SSID) -> String {
    let len = (ssid.uSSIDLength as usize).min(ssid.ucSSID.len());
    String::from_utf8_lossy(&ssid.ucSSID[..len]).into_owned()
}

fn describe(network: &WLAN_AVAILABLE_NETWORK) -> WifiNetwork {
    WifiNetwork {
        name: ssid_name(&network.dot11Ssid),
        bars: bars(network.wlanSignalQuality),
        secured: network.bSecurityEnabled.as_bool(),
        saved: network.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0,
        connected: network.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
    }
}

/// The networks of every adapter together. One that cannot tell, such as
/// an adapter that is turned off, does not hide those of the others.
fn gather(lists: impl IntoIterator<Item = Listed>) -> Result<Vec<WifiNetwork>, WifiError> {
    let mut found = Vec::new();
    let mut listed = false;
    let mut problem = None;
    for list in lists {
        match list {
            Ok(networks) => {
                listed = true;
                found.extend(networks.iter().map(describe));
            }
            Err(err) => {
                tracing::debug!(error = %err, "an adapter did not list its networks");
                problem.get_or_insert(err);
            }
        }
    }
    match problem {
        Some(err) if !listed => Err(err),
        _ => Ok(network_list(found)),
    }
}

/// The first adapter that can connect to the network called `name`, with
/// its entry for the network. Each adapter has its own known networks, so
/// one may need a password that another already has.
fn pick<A>(
    adapters: impl IntoIterator<Item = (A, Listed)>,
    name: &str,
) -> Result<(A, WLAN_AVAILABLE_NETWORK), WifiError> {
    let mut problem = None;
    for (adapter, list) in adapters {
        let mut networks = match list {
            Ok(networks) => networks,
            Err(err) => {
                problem.get_or_insert(err);
                continue;
            }
        };
        networks.retain(|network| ssid_name(&network.dot11Ssid) == name);
        // One entry of a known network has the profile.
        networks.sort_by_key(|network| !describe(network).saved);
        let Some(network) = networks.first() else {
            continue;
        };
        let look = describe(network);
        if look.saved || !look.secured {
            return Ok((adapter, *network));
        }
        // Worth more to the user than why another adapter did not answer.
        problem = Some(WifiError::Password);
    }
    Err(problem.unwrap_or(WifiError::Missing))
}

/// The networks in reach. Also starts looking for new ones, which takes a
/// few seconds, so a later call may list more.
///
/// # Errors
///
/// Returns an error without Wi-Fi, or if Windows does not say.
pub fn networks() -> Result<Vec<WifiNetwork>, WifiError> {
    let client = Client::open()?;
    let adapters = client.adapters()?;
    let networks = gather(adapters.iter().map(|adapter| client.networks(adapter)));
    for adapter in &adapters {
        // SAFETY: plain call; the adapter id outlives it. Failing to look
        // for new networks is fine.
        unsafe { WlanScan(client.0, adapter, None, None, None) };
    }
    networks
}

/// Connects to the network called `name`. Returns once Windows starts
/// connecting.
///
/// # Errors
///
/// Returns an error if the network is out of reach, needs a password
/// Windows does not have, or cannot be connected to.
pub fn connect(name: &str) -> Result<(), WifiError> {
    let client = Client::open()?;
    let lists = client.adapters()?.into_iter().map(|adapter| {
        let networks = client.networks(&adapter);
        (adapter, networks)
    });
    let (adapter, mut network) = pick(lists, name)?;
    let mut params = WLAN_CONNECTION_PARAMETERS {
        dot11BssType: network.dot11BssType,
        ..WLAN_CONNECTION_PARAMETERS::default()
    };
    if describe(&network).saved {
        params.wlanConnectionMode = wlan_connection_mode_profile;
        params.strProfile = PCWSTR(network.strProfileName.as_ptr());
    } else {
        params.wlanConnectionMode = wlan_connection_mode_discovery_unsecure;
        params.pDot11Ssid = &raw mut network.dot11Ssid;
    }
    // SAFETY: what `params` points to outlives the call.
    check(unsafe { WlanConnect(client.0, &raw const adapter, &raw const params, None) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVED: u32 = WLAN_AVAILABLE_NETWORK_HAS_PROFILE;

    fn network(name: &str, secured: bool, flags: u32) -> WLAN_AVAILABLE_NETWORK {
        let mut network = WLAN_AVAILABLE_NETWORK {
            wlanSignalQuality: 80,
            bSecurityEnabled: secured.into(),
            dwFlags: flags,
            ..WLAN_AVAILABLE_NETWORK::default()
        };
        network.dot11Ssid.uSSIDLength = u32::try_from(name.len()).expect("length");
        network.dot11Ssid.ucSSID[..name.len()].copy_from_slice(name.as_bytes());
        network
    }

    fn names(networks: &[WifiNetwork]) -> Vec<&str> {
        networks.iter().map(|n| n.name.as_str()).collect()
    }

    #[test]
    fn lists_networks_when_one_adapter_cannot() {
        let home = || Ok(vec![network("Home", true, SAVED)]);
        for lists in [
            [home(), Err(WifiError::Missing)],
            [Err(WifiError::Missing), home()],
        ] {
            assert_eq!(names(&gather(lists).expect("networks")), ["Home"]);
        }
        // An adapter that finds nothing has still answered.
        let lists = [Err(WifiError::Missing), Ok(Vec::new())];
        assert!(gather(lists).expect("none in reach").is_empty());
    }

    #[test]
    fn tells_why_when_no_adapter_lists_networks() {
        let lists = [Err(WifiError::Location), Err(WifiError::Missing)];
        assert!(matches!(gather(lists), Err(WifiError::Location)));
        assert!(gather([]).expect("no adapters").is_empty());
    }

    #[test]
    fn connects_with_the_adapter_that_can() {
        let known = || Ok(vec![network("Home", true, 0), network("Home", true, SAVED)]);
        let unknown = || Ok(vec![network("Home", true, 0)]);
        let adapter = |lists: [Listed; 2]| {
            pick(["first", "second"].into_iter().zip(lists), "Home").map(|(adapter, network)| {
                assert!(describe(&network).saved);
                adapter
            })
        };
        assert_eq!(adapter([known(), unknown()]).expect("known"), "first");
        assert_eq!(adapter([unknown(), known()]).expect("known"), "second");
        let failed = || Err(WifiError::Missing);
        assert_eq!(adapter([failed(), known()]).expect("known"), "second");
    }

    #[test]
    fn tells_why_no_adapter_can_connect() {
        let pick = |lists: [Listed; 2], name| {
            let picked = pick(["first", "second"].into_iter().zip(lists), name);
            picked.map(|(adapter, _)| adapter)
        };
        let locked = || Ok(vec![network("Home", true, 0)]);
        assert!(matches!(
            pick([Err(WifiError::Location), locked()], "Home"),
            Err(WifiError::Password)
        ));
        assert!(matches!(
            pick([locked(), Err(WifiError::Location)], "Cafe"),
            Err(WifiError::Location)
        ));
        assert!(matches!(
            pick([locked(), locked()], "Cafe"),
            Err(WifiError::Missing)
        ));
        let open = Ok(vec![network("Cafe", false, 0)]);
        assert_eq!(pick([locked(), open], "Cafe").expect("open"), "second");
    }
}
