use crate::state::{ConnectionStatus, UpsdNamespace};
use std::{net::IpAddr, sync::Arc};
use upsmc::{UpsName, ups_status::UpsStatus};

pub mod batch;
pub mod channel;

#[derive(Debug, Clone)]
pub struct DeviceStatusChange {
  pub name: UpsName,
  pub old: UpsStatus,
  pub new: UpsStatus,
}

#[derive(Debug, Clone)]
pub struct DeviceClientInfo {
  pub name: UpsName,
  pub clients: Vec<IpAddr>,
}

#[derive(Debug, Clone)]
pub struct SystemEvent {
  pub namespace: UpsdNamespace,
  pub detail: Arc<EventDetail>,
}

#[derive(Debug, Clone)]
pub enum EventDetail {
  DeviceAddition { devices: Vec<UpsName> },
  DeviceRemoval { devices: Vec<UpsName> },
  DeviceUpdate { devices: Vec<UpsName> },
  DeviceStatusChange { changes: Vec<DeviceStatusChange> },
  DaemonStatusUpdate { status: ConnectionStatus },
  ClientConnection { devices: Vec<DeviceClientInfo> },
  ClientDisconnection { devices: Vec<DeviceClientInfo> },
}
