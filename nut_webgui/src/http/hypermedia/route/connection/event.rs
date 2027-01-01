use crate::{event::EventDetail, state::ServerState};
use axum::{
  extract::State,
  response::{
    Sse,
    sse::{Event, KeepAlive},
  },
};
use std::{sync::Arc, time::Duration};
use tokio_stream::{Stream, StreamExt, wrappers::BroadcastStream};

pub async fn handler(
  State(state): State<Arc<ServerState>>,
) -> Sse<impl Stream<Item = Result<Event, !>>> {
  let rx = state.event_channel.subscribe();
  let stream = BroadcastStream::new(rx)
    .map_while(|msg| match msg {
      Ok(event) => Some(event),
      Err(_) => None,
    })
    .filter_map(move |event| match event.detail.as_ref() {
      EventDetail::DaemonStatusUpdate { .. } => {
        Some(Ok(Event::default().event("daemon_update").data("")))
      }
      _ => None,
    });

  Sse::new(stream).keep_alive(
    KeepAlive::new()
      .interval(Duration::from_secs(10))
      .text("SYN"),
  )
}
