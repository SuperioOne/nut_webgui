use super::message::NutEventMessage;
use crate::{
  background_service::BackgroundService,
  event::{DeviceClientInfo, DeviceStatusChange, EventDetail, SystemEvent, channel::EventChannel},
  state::ConnectionStatus,
};
use chrono::Utc;
use core::future::Future;
use std::{pin::Pin, sync::Arc};
use tokio::{
  select,
  sync::broadcast::{Sender, error::RecvError},
};
use tokio_util::sync::CancellationToken;
use tracing::{error, warn};
use upsmc::{UpsName, ups_event::UpsEvents};

pub type MessagePayload = Arc<[String]>;
pub type MessageBroadcast = Sender<MessagePayload>;

pub struct MessageBroadcastService {
  channel: EventChannel,
  broadcast: MessageBroadcast,
}

impl MessageBroadcastService {
  #[inline]
  pub const fn new(channel: EventChannel, broadcast: MessageBroadcast) -> Self {
    Self { channel, broadcast }
  }
}

struct SerializeTask {
  broadcast: MessageBroadcast,
}

impl BackgroundService for MessageBroadcastService {
  fn run(&self, token: CancellationToken) -> Pin<Box<dyn Future<Output = ()> + Send>> {
    let mut listener = self.channel.subscribe();
    let task = SerializeTask {
      broadcast: self.broadcast.clone(),
    };

    Box::pin(async move {
      'MAIN: loop {
        select! {
          event = listener.recv() => {
            match event {
              Ok(event) => {
                task.next(event).await;
              },
              Err(RecvError::Closed) => break 'MAIN,
              Err(RecvError::Lagged(lagged)) => {
                warn!(
                  message = "message serialization service can't keep up with system events",
                  lagged_event_count = lagged
                )
              }
            }
          }
          _ = token.cancelled() =>  {
              break 'MAIN;
          }
        }
      }
    })
  }
}

impl SerializeTask {
  async fn next(&self, event: SystemEvent) {
    if self.broadcast.receiver_count() < 1 {
      //skip whole serialization if there are no active receiver (wss socket in this case)
      return;
    }

    let timestamp = Utc::now().timestamp_millis();
    let payload = match event.detail.as_ref() {
      EventDetail::DeviceAddition { devices } => {
        Self::process_device_addition(devices, &event.namespace, timestamp)
      }
      EventDetail::DeviceRemoval { devices } => {
        Self::process_device_removal(devices, &event.namespace, timestamp)
      }
      EventDetail::DeviceUpdate { devices } => {
        Self::process_device_update(devices, &event.namespace, timestamp)
      }
      EventDetail::DeviceStatusChange { changes } => {
        Self::process_device_status_update(changes, &event.namespace, timestamp)
      }
      EventDetail::DaemonStatusUpdate { status } => {
        Self::process_daemon_state(*status, &event.namespace, timestamp)
      }
      EventDetail::ClientConnection { devices } => {
        Self::process_client_connect(devices, &event.namespace, timestamp)
      }
      EventDetail::ClientDisconnection { devices } => {
        Self::process_client_disconnect(devices, &event.namespace, timestamp)
      }
    };

    match payload {
      Ok(v) => {
        _ = self.broadcast.send(v).inspect_err(|err| {
          warn!(
          message = "sending serialized message data to broadcast channel failed",
          reason = %err)
        });
      }
      Err(err) => {
        error!(message = "unable to serialize event", reason = %err);
      }
    };
  }

  fn process_device_addition(
    devices: &[UpsName],
    namespace: &str,
    timestamp: i64,
  ) -> Result<MessagePayload, serde_json::error::Error> {
    let mut data = Vec::with_capacity(devices.len());

    for name in devices {
      let message = NutEventMessage::DeviceConnected {
        name,
        namespace,
        timestamp,
      };

      let value = serde_json::to_string(&message)?;
      data.push(value);
    }

    Ok(Arc::from(data))
  }

  fn process_device_removal(
    devices: &[UpsName],
    namespace: &str,
    timestamp: i64,
  ) -> Result<MessagePayload, serde_json::error::Error> {
    let mut data = Vec::with_capacity(devices.len());

    for name in devices {
      let message = NutEventMessage::DeviceRemoved {
        name,
        namespace,
        timestamp,
      };

      let value = serde_json::to_string(&message)?;
      data.push(value);
    }

    Ok(Arc::from(data))
  }

  fn process_device_update(
    devices: &[UpsName],
    namespace: &str,
    timestamp: i64,
  ) -> Result<MessagePayload, serde_json::error::Error> {
    let mut data = Vec::with_capacity(devices.len());

    for name in devices {
      let message = NutEventMessage::DeviceUpdate {
        name,
        namespace,
        timestamp,
      };

      let value = serde_json::to_string(&message)?;
      data.push(value);
    }

    Ok(Arc::from(data))
  }

  fn process_device_status_update(
    changes: &[DeviceStatusChange],
    namespace: &str,
    timestamp: i64,
  ) -> Result<MessagePayload, serde_json::error::Error> {
    let mut data = Vec::with_capacity(changes.len());

    for change in changes {
      let message = NutEventMessage::DeviceStatus {
        status_new: change.new,
        status_old: change.old,
        events: UpsEvents::new(change.old, change.new),
        name: &change.name,
        namespace,
        timestamp,
      };

      let value = serde_json::to_string(&message)?;
      data.push(value);
    }

    Ok(Arc::from(data))
  }

  fn process_daemon_state(
    status: ConnectionStatus,
    namespace: &str,
    timestamp: i64,
  ) -> Result<MessagePayload, serde_json::error::Error> {
    let message = NutEventMessage::DaemonStatus {
      status,
      namespace,
      timestamp,
    };

    let value = serde_json::to_string(&message)?;
    Ok(Arc::from([value]))
  }
  fn process_client_connect(
    devices: &[DeviceClientInfo],
    namespace: &str,
    timestamp: i64,
  ) -> Result<MessagePayload, serde_json::error::Error> {
    let mut data = Vec::new();

    for client_info in devices {
      for client_ip in client_info.clients.iter() {
        let message = NutEventMessage::ClientConnect {
          client_ip: *client_ip,
          name: &client_info.name,
          namespace,
          timestamp,
        };

        let value = serde_json::to_string(&message)?;
        data.push(value);
      }
    }

    Ok(Arc::from(data))
  }

  fn process_client_disconnect(
    devices: &[DeviceClientInfo],
    namespace: &str,
    timestamp: i64,
  ) -> Result<MessagePayload, serde_json::error::Error> {
    let mut data = Vec::new();

    for client_info in devices {
      for client_ip in client_info.clients.iter() {
        let message = NutEventMessage::ClientDisconnect {
          client_ip: *client_ip,
          name: &client_info.name,
          namespace,
          timestamp,
        };

        let value = serde_json::to_string(&message)?;
        data.push(value);
      }
    }

    Ok(Arc::from(data))
  }
}
