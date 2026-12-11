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

    fn networks(&self, adapter: &GUID) -> Result<Vec<WLAN_AVAILABLE_NETWORK>, WifiError> {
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

/// The networks in reach. Also starts looking for new ones, which takes a
/// few seconds, so a later call may list more.
///
/// # Errors
///
/// Returns an error without Wi-Fi, or if Windows does not say.
pub fn networks() -> Result<Vec<WifiNetwork>, WifiError> {
    let client = Client::open()?;
    let mut found = Vec::new();
    for adapter in client.adapters()? {
        found.extend(client.networks(&adapter)?.iter().map(describe));
        // SAFETY: plain call; the adapter id outlives it. Failing to look
        // for new networks is fine.
        unsafe { WlanScan(client.0, &raw const adapter, None, None, None) };
    }
    Ok(network_list(found))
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
    for adapter in client.adapters()? {
        let mut networks = client.networks(&adapter)?;
        networks.retain(|network| ssid_name(&network.dot11Ssid) == name);
        // One entry of a known network has the profile.
        networks.sort_by_key(|network| !describe(network).saved);
        let Some(network) = networks.first_mut() else {
            continue;
        };
        let look = describe(network);
        let mut params = WLAN_CONNECTION_PARAMETERS {
            dot11BssType: network.dot11BssType,
            ..WLAN_CONNECTION_PARAMETERS::default()
        };
        if look.saved {
            params.wlanConnectionMode = wlan_connection_mode_profile;
            params.strProfile = PCWSTR(network.strProfileName.as_ptr());
        } else if look.secured {
            return Err(WifiError::Password);
        } else {
            params.wlanConnectionMode = wlan_connection_mode_discovery_unsecure;
            params.pDot11Ssid = &raw mut network.dot11Ssid;
        }
        // SAFETY: what `params` points to outlives the call.
        return check(unsafe {
            WlanConnect(client.0, &raw const adapter, &raw const params, None)
        });
    }
    Err(WifiError::Missing)
}
