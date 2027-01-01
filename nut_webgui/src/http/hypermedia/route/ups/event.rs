use crate::{event::EventDetail, state::ServerState};
use axum::{
  extract::{Path, State},
  response::{
    Sse,
    sse::{Event, KeepAlive},
  },
};
use std::{sync::Arc, time::Duration};
use tokio_stream::{Stream, StreamExt, wrappers::BroadcastStream};
use upsmc::UpsName;

#[derive(Clone, Copy)]
enum DeviceEventType {
  Data,
  Client,
  Status,
}

impl DeviceEventType {
  const fn as_str(&self) -> &'static str {
    match self {
      DeviceEventType::Data => "data_update",
      DeviceEventType::Client => "client_update",
      DeviceEventType::Status => "status_update",
    }
  }
}

pub async fn handler(
  Path((namespace, ups_name)): Path<(Box<str>, UpsName)>,
  State(state): State<Arc<ServerState>>,
) -> Sse<impl Stream<Item = Result<Event, !>>> {
  let rx = state.event_channel.subscribe();
  let stream = BroadcastStream::new(rx)
    .map_while(|msg| match msg {
      Ok(event) => Some(event),
      Err(_) => None,
    })
    .filter_map(move |event| {
      if namespace.as_ref() == event.namespace.as_ref() {
        // NOTE: To future self; device removal and daemon change is added to
        // detect if device is still valid. Partial update will redirect user to
        // not-found page.
        let event_type = match event.detail.as_ref() {
          EventDetail::DeviceRemoval { devices } | EventDetail::DeviceUpdate { devices } => {
            if devices.contains(&ups_name) {
              Some(DeviceEventType::Data)
            } else {
              None
            }
          }
          EventDetail::DaemonStatusUpdate { .. } => Some(DeviceEventType::Data),
          EventDetail::DeviceStatusChange { changes } => {
            if changes.iter().find(|e| e.name == ups_name).is_some() {
              Some(DeviceEventType::Status)
            } else {
              None
            }
          }
          EventDetail::ClientDisconnection { devices }
          | EventDetail::ClientConnection { devices } => {
            if devices.iter().find(|e| e.name == ups_name).is_some() {
              Some(DeviceEventType::Client)
            } else {
              None
            }
          }
          _ => None,
        };

        let event_name = event_type?.as_str();
        Some(Ok(Event::default().event(event_name).data("")))
      } else {
        None
      }
    });

  Sse::new(stream).keep_alive(
    KeepAlive::new()
      .interval(Duration::from_secs(10))
      .text("SYN"),
  )
}
