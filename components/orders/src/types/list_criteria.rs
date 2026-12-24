//! Bounded order and customer list filters and sorts, reused by HTTP, MCP and reviewed grid plans; the app host admits the app filter.
use serde::Deserialize;
use veyndo_core::{Result, bad};
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Criteria {
    #[serde(default)]
    pub app_filter: String,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub after: String,
    pub limit: Option<i64>,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub direction: String,
    #[serde(default)]
    pub customer: String,
    #[serde(default)]
    pub payment_state: String,
    #[serde(default)]
    pub delivery_state: String,
    #[serde(default)]
    pub channel_id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    /// The IANA time zone whose days `from` and `to` are; UTC without one.
    #[serde(default)]
    pub zone: String,
    pub guest: Option<bool>,
    pub active: Option<bool>,
    #[serde(default)]
    pub group: String,
    /// The custom type of an exact custom-field filter (`customFilter`).
    #[serde(default)]
    pub custom_type: String,
    /// `[{"field","value"}]` on indexed fields of `customType`, admitted by the core type registry.
    #[serde(default)]
    pub custom_filter: String,
}
use veyndo_core::sort_direction as direction;
impl Criteria {
    pub fn validate(&self) -> Result<i64> {
        if [
            (&self.query, 200),
            (&self.after, 254),
            (&self.state, 40),
            (&self.customer, 200),
            (&self.payment_state, 40),
            (&self.delivery_state, 40),
            (&self.channel_id, 100),
            (&self.group, 100),
            (&self.custom_type, 63),
            (&self.custom_filter, 4000),
        ]
        .iter()
        .any(|(v, max)| v.len() > *max || v.chars().any(char::is_control))
        {
            return Err(bad("Invalid search criteria"));
        }
        if !self.zone.is_empty() && self.zone.parse::<chrono_tz::Tz>().is_err() {
            return Err(bad("Unknown time zone"));
        }
        for date in [&self.from, &self.to].into_iter().flatten() {
            let parsed = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
                .map_err(|_| bad("Invalid filter date"))?;
            if parsed.format("%Y-%m-%d").to_string() != *date {
                return Err(bad("Invalid filter date"));
            }
        }
        if self
            .from
            .as_ref()
            .zip(self.to.as_ref())
            .is_some_and(|(from, to)| from > to)
        {
            return Err(bad("Invalid date range"));
        }
        let n = self.limit.unwrap_or(30);
        if !(1..=100).contains(&n) {
            return Err(bad("limit must be 1..100"));
        }
        Ok(n)
    }
    pub fn sort_for(&self, entity: &str) -> Result<(&'static str, &'static str)> {
        if (entity == "orders"
            && (self.guest.is_some() || self.active.is_some() || !self.group.is_empty()))
            || (entity == "customers"
                && (!self.state.is_empty()
                    || !self.customer.is_empty()
                    || !self.payment_state.is_empty()
                    || !self.delivery_state.is_empty()
                    || !self.channel_id.is_empty()
                    || self.from.is_some()
                    || self.to.is_some()
                    || !self.zone.is_empty()))
        {
            return Err(bad("Unsupported domain filter"));
        }
        let field = match (entity, self.sort.as_str()) {
            ("orders", "" | "created") => "o.created_at",
            ("orders", "number") => "coalesce(o.data->>'orderNumber','')",
            ("orders", "customer") => {
                "lower(coalesce(o.data->'orderCustomer'->>'name',o.data->'orderCustomer'->>'email',''))"
            }
            ("orders", "total") => "(o.data->'cart'->'price'->>'totalPrice')::numeric",
            ("orders", "state") => "coalesce(o.data->>'state','')",
            ("customers", "" | "email") => "email",
            ("customers", "name") => "lower(coalesce(contact->'profile'->>'name',email))",
            ("customers", "created") => "coalesce(contact->>'createdAt','')",
            ("customers", "number") => "coalesce(contact->>'customerNumber','')",
            _ => return Err(bad("Unsupported list sort")),
        };
        Ok((
            field,
            direction(
                &self.direction,
                if entity == "orders" { "DESC" } else { "ASC" },
            )?,
        ))
    }
}
