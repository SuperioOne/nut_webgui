use crate::{
  auth::user_session::UserSession,
  config::UpsdConfig,
  http::hypermedia::{
    error::ErrorPage,
    util::{named_enum::create_named_enum, render_extra::RenderWithConfig},
  },
  state::{DaemonState, ServerState},
};
use askama::Template;
use axum::{
  Extension,
  extract::{Query, State},
  response::{Html, IntoResponse, Response},
};
use serde::Deserialize;
use std::sync::Arc;

pub mod event;

create_named_enum!(
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    named_enum ConnectionPageSection {
        InfoCards = "info_cards"
    }
);

#[derive(Deserialize, Clone, Copy)]
pub struct ConnectionFragmentQuery {
  section: Option<ConnectionPageSection>,
}

struct RenderedUpsdInfo<'a> {
  html: String,
  name: &'a str,
}

#[derive(Template)]
#[template(path = "connection/+page.html", blocks = ["info_cards"])]
struct ConnectionPageTemplate<'a> {
  upsd_html: Vec<RenderedUpsdInfo<'a>>,
}

#[derive(Template)]
#[template(path = "connection/upsd_info.html")]
struct UpsdInfoTemplate<'a> {
  config: &'a UpsdConfig,
  state: &'a DaemonState,
  name: &'a str,
}

pub async fn get(
  query: Query<ConnectionFragmentQuery>,
  State(state): State<Arc<ServerState>>,
  session: Option<Extension<UserSession>>,
) -> Result<Response, ErrorPage> {
  let mut upsd_html = Vec::with_capacity(state.upsd_servers.len());
  let session = session.map(|v| v.0);

  for upsd in state.upsd_servers.values() {
    let daemon_state = upsd.daemon_state.read().await;
    let html = UpsdInfoTemplate {
      state: &daemon_state,
      config: &upsd.config,
      name: &upsd.namespace,
    }
    .render_with_config(&state.config, session.as_ref())?;

    upsd_html.push(RenderedUpsdInfo {
      html,
      name: &upsd.namespace,
    });
  }
  upsd_html.sort_unstable_by_key(|v| v.name);

  let template = ConnectionPageTemplate { upsd_html };
  let body = match query.section {
    Some(ConnectionPageSection::InfoCards) => template
      .as_info_cards()
      .render_with_config(&state.config, session.as_ref()),
    _ => template.render_with_config(&state.config, session.as_ref()),
  }?;

  Ok(Html(body).into_response())
}
