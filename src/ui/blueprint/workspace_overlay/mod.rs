//! Blueprint-backed workspace overlay widgets.
//!
//! This module collects the reusable cards used by the workspace execution
//! overlay so the running and failure states can be rendered from Blueprint
//! templates instead of imperative GTK layout code.

pub(crate) mod running_query_overlay_card;

pub(crate) use running_query_overlay_card::AkhRunningQueryOverlayCard;
