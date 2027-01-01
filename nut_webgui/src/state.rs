use crate::{
  auth::user_store::UserStore,
  config::{ServerConfig, UpsdConfig},
  event::channel::EventChannel,
  http::event_api::message_broadcast::MessageBroadcast,
};
use chrono::{DateTime, Utc};
use core::net::IpAddr;
use serde::{Serialize, ser::SerializeStruct};
use std::{
  borrow::Borrow,
  collections::{BTreeMap, HashMap},
  sync::Arc,
};
use tokio::sync::RwLock;
use upsmc::{
  CmdName, UpsName, Value, VarName, client::NutPoolClient, ups_status::UpsStatus,
  ups_variables::UpsVariables,
};

pub type UpsdNamespace = Arc<str>;

/// Server internal state.
pub struct ServerState {
  /// Connected UPSD servers.
  pub upsd_servers: BTreeMap<UpsdNamespace, Arc<UpsdState>>,

  /// Shared description table for UPS variables and commands.
  pub shared_desc: RwLock<HashMap<DescriptionKey, Box<str>>>,

  /// Server configurations.
  pub config: Arc<ServerConfig>,

  /// Optional user store for authentication.
  pub auth_user_store: Option<Arc<UserStore>>,

  /// Shared serialized message broadcast for WebSocket connections.
  pub message_broadcast: MessageBroadcast,

  /// Non-serialized event channel
  pub event_channel: EventChannel,

  /// OpenMetric registry for exporters.
  pub openmetrics: prometheus_client::registry::Registry,
}

/// Individial UPSD connection state.
pub struct UpsdState {
  /// Daemon state
  pub daemon_state: RwLock<DaemonState>,

  /// Daemon connection pool
  pub connection_pool: NutPoolClient,

  /// Daemon config
  pub config: UpsdConfig,

  /// Upsd namespace
  pub namespace: UpsdNamespace,
}

pub struct DaemonState {
  /// Ups devices
  pub devices: BTreeMap<UpsName, DeviceEntry>,

  /// Last device sync timestamp
  pub last_device_sync: Option<DateTime<Utc>>,

  /// Daemon connection status
  pub status: ConnectionStatus,

  /// Daemon protocol version
  pub prot_ver: Option<Box<str>>,

  /// Daemon server version
  pub ver: Option<Box<str>>,
}

#[derive(Debug, Serialize)]
pub struct DeviceEntry {
  /// List of clients `attached` to the device.
  pub attached: Vec<ClientInfo>,

  /// Supported INSTCMD commands by the device.
  pub commands: Vec<CmdName>,

  /// Device description.
  pub desc: Box<str>,

  /// Last modification time of the device.
  pub last_modified: DateTime<Utc>,

  /// Device name.
  pub name: UpsName,

  /// Information about writeable variables supported by the device.
  pub rw_variables: HashMap<VarName, VarDetail>,

  /// Device status.
  ///
  /// ## Remark
  /// This field only contains well-known UPS statuses from RFC-9271. Some UPS drivers may have
  /// additional status names. For those status names, check the `ups.status` in the variable map.
  pub status: UpsStatus,

  /// Device variables.
  pub variables: UpsVariables,
}

#[derive(Debug, Serialize)]
pub struct ClientInfo {
  pub addr: IpAddr,
  pub name: Option<Box<str>>,
}

#[derive(Debug, Clone)]
pub enum VarDetail {
  String { max_len: usize },
  Number,
  Enum { options: Vec<Value> },
  Range { min: Value, max: Value },
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize)]
pub enum ConnectionStatus {
  Dead,
  Online,
  NotReady,
}

#[derive(Debug, Hash, PartialEq, Eq)]
pub struct DescriptionKey {
  inner: Box<str>,
}

impl Serialize for VarDetail {
  fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
  where
    S: serde::Serializer,
  {
    match self {
      VarDetail::String { max_len } => {
        let mut ser = serializer.serialize_struct("VarDetail", 2)?;
        ser.serialize_field("type", "string")?;
        ser.serialize_field("max_len", max_len)?;
        ser.end()
      }
      VarDetail::Number => {
        let mut ser = serializer.serialize_struct("VarDetail", 1)?;
        ser.serialize_field("type", "number")?;
        ser.end()
      }
      VarDetail::Enum { options } => {
        let mut ser = serializer.serialize_struct("VarDetail", 2)?;
        ser.serialize_field("type", "enum")?;
        ser.serialize_field("options", options)?;
        ser.end()
      }
      VarDetail::Range { min, max } => {
        let mut ser = serializer.serialize_struct("VarDetail", 3)?;
        ser.serialize_field("type", "range")?;
        ser.serialize_field("min", min)?;
        ser.serialize_field("max", max)?;
        ser.end()
      }
    }
  }
}

impl std::fmt::Display for ConnectionStatus {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      ConnectionStatus::Dead => f.write_str("Dead"),
      ConnectionStatus::Online => f.write_str("Online"),
      ConnectionStatus::NotReady => f.write_str("Not Ready"),
    }
  }
}

impl DeviceEntry {
  pub fn mark_as_dead_with(&mut self, status: UpsStatus) {
    self.status = status;
    self.commands.clear();
    self.rw_variables.clear();
    self.variables.clear();
    self.last_modified = Utc::now();
  }
}

impl DaemonState {
  #[inline]
  pub fn new() -> DaemonState {
    DaemonState {
      devices: BTreeMap::new(),
      last_device_sync: None,
      prot_ver: None,
      status: ConnectionStatus::NotReady,
      ver: None,
    }
  }
}

impl From<CmdName> for DescriptionKey {
  #[inline]
  fn from(value: CmdName) -> Self {
    Self {
      inner: value.into_boxed_str(),
    }
  }
}

impl From<Box<str>> for DescriptionKey {
  #[inline]
  fn from(value: Box<str>) -> Self {
    Self { inner: value }
  }
}

impl From<VarName> for DescriptionKey {
  #[inline]
  fn from(value: VarName) -> Self {
    Self {
      inner: value.into_box_str(),
    }
  }
}
impl Borrow<str> for DescriptionKey {
  #[inline]
  fn borrow(&self) -> &str {
    &self.inner
  }
}
