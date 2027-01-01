use crate::state::ServerState;
use axum::{
  extract::{Query, State},
  response::{
    Sse,
    sse::{Event, KeepAlive},
  },
};
use serde::Deserialize;
use std::{sync::Arc, time::Duration};
use tokio_stream::{Stream, StreamExt, wrappers::BroadcastStream};

#[derive(Deserialize, Debug)]
pub struct EventQuery {
  namespace: Option<Box<str>>,
}

pub async fn handler(
  Query(query): Query<EventQuery>,
  State(state): State<Arc<ServerState>>,
) -> Sse<impl Stream<Item = Result<Event, !>>> {
  let namespace = query.namespace;
  let rx = state.event_channel.subscribe();

  let stream = BroadcastStream::new(rx)
    .map_while(|msg| match msg {
      Ok(event) => Some(event),
      Err(_) => None,
    })
    .filter_map(move |event| {
      if let Some(target) = namespace.as_ref()
        && !target.is_empty()
        && target.as_ref() != event.namespace.as_ref()
      {
        None
      } else {
        Some(Ok(Event::default().event("device_update").data("")))
      }
    });

  Sse::new(stream).keep_alive(
    KeepAlive::new()
      .interval(Duration::from_secs(10))
      .text("SYN"),
  )
}
