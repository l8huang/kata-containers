// Copyright (c) 2024 NVIDIA Corporation
//
// SPDX-License-Identifier: Apache-2.0
//

use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use hypervisor::device::device_manager::{do_handle_device, DeviceManager};
use hypervisor::device::DeviceConfig;
use hypervisor::{get_vfio_device, Hypervisor, VfioConfig};
use tokio::sync::RwLock;

use super::endpoint_persist::{EndpointState, VfioEndpointState};
use super::Endpoint;

/// VfioEndpoint represents a VFIO device (e.g. SR-IOV VF) that is passed through
/// to the guest and used as a network interface. The device is already bound to
/// vfio-pci on the host; this endpoint only hotplugs it into the VM.
#[derive(Debug)]
pub struct VfioEndpoint {
    name: String,
    guest_mac: String,
    /// Host PCI BDF (e.g. "0000:01:00.0")
    bdf: String,
    dev_mgr: Arc<RwLock<DeviceManager>>,
}

impl VfioEndpoint {
    pub async fn new(
        dev_mgr: &Arc<RwLock<DeviceManager>>,
        name: &str,
        guest_mac: &str,
        pci_device_id: &str,
    ) -> Result<Self> {
        if pci_device_id.is_empty() {
            return Err(anyhow!("VFIO endpoint requires non-empty pci_device_id (BDF)"));
        }
        Ok(Self {
            name: name.to_string(),
            guest_mac: guest_mac.to_string(),
            bdf: pci_device_id.to_string(),
            dev_mgr: dev_mgr.clone(),
        })
    }
}

#[async_trait]
impl Endpoint for VfioEndpoint {
    async fn name(&self) -> String {
        self.name.clone()
    }

    async fn hardware_addr(&self) -> String {
        self.guest_mac.clone()
    }

    async fn attach(&self) -> Result<()> {
        let vfio_device = get_vfio_device(self.bdf.clone()).context("get vfio device")?;
        let vfio_dev_config = VfioConfig {
            host_path: vfio_device,
            dev_type: "pci".to_string(),
            bus_type: "pci".to_string(),
            hostdev_prefix: "dan_vfio_".to_string(),
            ..Default::default()
        };

        do_handle_device(&self.dev_mgr, &DeviceConfig::VfioCfg(vfio_dev_config))
            .await
            .context("hotplug VFIO device for DAN")?;

        Ok(())
    }

    async fn detach(&self, _hypervisor: &dyn Hypervisor) -> Result<()> {
        Err(anyhow!("detach is unsupported for VFIO DAN endpoint"))
    }

    async fn save(&self) -> Option<EndpointState> {
        Some(EndpointState {
            vfio_endpoint: Some(VfioEndpointState {
                bdf: self.bdf.clone(),
                guest_mac: self.guest_mac.clone(),
            }),
            ..Default::default()
        })
    }
}
