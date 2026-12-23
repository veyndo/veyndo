//! The server's own SQL: shop provisioning across components, the operator control plane, the shops that move, the migration runner, release grants, process-level checks and the statement statistics view. Components keep theirs in their own store modules.
pub(crate) mod kernel_events;
pub(crate) mod migrations;
pub(crate) mod move_rows;
pub(crate) mod platform;
pub(crate) mod process;
pub(crate) mod provision;
pub(crate) mod shops;
pub(crate) mod statements;
