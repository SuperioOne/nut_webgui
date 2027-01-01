use crate::http::hypermedia::util::normalize_id;
use std::borrow::Cow;

#[askama::filter_fn]
pub fn id_filter<'a>(value: &'a str, _: &dyn askama::Values) -> askama::Result<Cow<'a, str>> {
  Ok(normalize_id(value))
}
