//! Native lifecycles live in the apps component; this module keeps the short path for orders, quotes and settings.
pub(crate) use veyndo_app_platform::store::native_lifecycle::{bind_order, validate_active_locale};

#[cfg(feature = "b2b")]
pub(crate) use veyndo_app_platform::store::native_lifecycle::capture;
