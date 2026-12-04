use std::net::IpAddr;

use local_share_core::error::ShareError;
use local_share_core::ports::NetworkInfoPort;

/// Finds the device local IP with `local-ip-address`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemNetworkInfo;

impl NetworkInfoPort for SystemNetworkInfo {
    fn local_ip(&self) -> Result<IpAddr, ShareError> {
        local_ip_address::local_ip().map_err(|error| {
            tracing::warn!(error = %error, "no local network address found");
            ShareError::NoNetwork
        })
    }
}
