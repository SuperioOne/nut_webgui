use super::{EventDetail, SystemEvent, batch::EventBatch};
use crate::state::UpsdNamespace;
use std::sync::Arc;
use tokio::sync::broadcast::{Receiver, Sender, channel};

#[derive(Clone)]
pub struct EventChannel {
  sender: Sender<SystemEvent>,
}

impl EventChannel {
  pub fn new(capacity: usize) -> Self {
    let (sender, _) = channel(capacity);
    Self { sender }
  }

  #[inline]
  pub fn subscribe(&self) -> Receiver<SystemEvent> {
    self.sender.subscribe()
  }

  pub fn send(
    &self,
    namespace: UpsdNamespace,
    detail: EventDetail,
  ) -> Result<(), ChannelSendError> {
    let event = SystemEvent {
      namespace,
      detail: Arc::new(detail),
    };
    match self.sender.send(event) {
      Ok(_) => Ok(()),
      Err(_) => Err(ChannelSendError),
    }
  }

  #[inline]
  pub fn send_batch(&self, event: EventBatch) -> Result<(), ChannelSendError> {
    event.send(&self)
  }
}

impl std::fmt::Display for ChannelSendError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str("channel send event is failed")
  }
}

#[derive(Debug, Copy, Clone)]
pub struct ChannelSendError;

impl std::error::Error for ChannelSendError {}
