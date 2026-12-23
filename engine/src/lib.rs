//! Hopwise network simulation engine.
//!
//! The engine has no clock of its own. The caller moves time forward with
//! [`Network::advance`], and everything that happens in between comes back in
//! the returned [`event::Update`].

pub mod addr;
pub mod api;
pub mod cli;
pub mod cloud;
pub mod device;
pub mod dhcp;
pub mod event;
pub mod frame;
pub mod hub;
pub mod network;
pub mod pc;
pub mod router;
pub mod services;
pub mod switch;
pub mod wifi;
pub mod wireless_router;

pub use api::Command;
pub use network::Network;
