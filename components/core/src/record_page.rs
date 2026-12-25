//! One page of a shop's records: the filters every record list understands, its order, its cursor and the exact number of matches.
use crate::{Result, bad};
use serde::Serialize;

/// The name of the model of a record whose order follows none.
pub const NO_MODEL: &str = "";

/// What a list is ordered by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecordSort {
    /// When the record was written.
    #[default]
    Created,
    /// The agreed start.
    Start,
    /// The agreed end.
    End,
}

impl RecordSort {
    pub fn name(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Start => "start",
            Self::End => "end",
        }
    }
}

/// The order of a list. A record without the value it is ordered by comes last in either direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordOrder {
    pub by: RecordSort,
    pub ascending: bool,
}

impl RecordOrder {
    /// The factor that turns the ordered value into a place counted upwards.
    pub fn sign(self) -> i64 {
        if self.ascending { 1 } else { -1 }
    }

    /// The first part of a cursor, in letters a query string carries as they are.
    fn name(self) -> String {
        let direction = if self.ascending { "asc" } else { "desc" };
        format!("{}.{direction}", self.by.name())
    }
}

/// Where a page starts: right after the record with this place and id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordPlace {
    pub place: i64,
    pub id: String,
}

/// What a list is narrowed to. An empty filter lists every record of the shop.
#[derive(Clone, Debug, Default)]
pub struct RecordFilter {
    /// Model ids the agreement of the record's order may name; [`NO_MODEL`] stands for an order without an agreement.
    pub models: Option<Vec<String>>,
    pub states: Option<Vec<String>>,
    /// The orders, or for metered usage the subscriptions, the records belong to.
    pub orders: Option<Vec<String>>,
    /// Only splits with a share of this party.
    pub party: Option<String>,
    /// Text the names of a record contain, in any letter case.
    pub text: Option<String>,
    /// The orders the text finds by their number or buyer; a record of one of them matches as well.
    pub found: Vec<String>,
    /// Only records whose agreed end lies at this moment or later, in seconds since 1970.
    pub ends_from: Option<i64>,
    /// Only records whose agreed end lies before this moment, in seconds since 1970.
    pub ends_before: Option<i64>,
    /// Only records that need attention for one of these reasons.
    pub risks: Option<Vec<String>>,
    pub sorted: RecordOrder,
    /// The cursor of the last record of the page before.
    pub after: Option<String>,
    pub limit: i64,
}

impl RecordFilter {
    /// One row more than a page, so the list knows whether another page follows.
    pub fn fetch(&self) -> i64 {
        self.limit.saturating_add(1)
    }

    /// The cursor of a record: the order it was listed in, its place there and its id.
    pub fn cursor(&self, place: i64, id: &str) -> String {
        format!("{}:{place}:{id}", self.sorted.name())
    }

    /// Where the page starts; a text no page of this order ended with is refused.
    pub fn start(&self) -> Result<Option<RecordPlace>> {
        let Some(after) = self.after.as_deref() else {
            return Ok(None);
        };
        let mut parts = after.splitn(3, ':');
        let place = match (parts.next(), parts.next(), parts.next()) {
            (Some(order), Some(place), Some(id))
                if order == self.sorted.name() && !id.is_empty() =>
            {
                place.parse().ok().map(|place| RecordPlace {
                    place,
                    id: id.into(),
                })
            }
            _ => None,
        };
        place.map(Some).ok_or_else(unknown_page)
    }

    /// Whether the newest records of the shop, at most narrowed by state, answer the list. Then it reads them in their
    /// order and stops at the end of the page instead of ordering every match.
    pub fn is_newest_first(&self) -> bool {
        self.sorted == RecordOrder::default()
            && self.models.is_none()
            && self.orders.is_none()
            && self.party.is_none()
            && self.text.is_none()
            && self.ends_from.is_none()
            && self.ends_before.is_none()
            && self.risks.is_none()
    }
}

/// What a list answers to a cursor it did not give out for this order.
pub fn unknown_page() -> crate::Error {
    bad("Unknown page: `after` is the nextCursor of a page of the same list and order")
}

/// A page with the number of all records the filter matches, not only the ones on the page.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordPage<T> {
    pub elements: Vec<T>,
    pub total: i64,
    pub next_cursor: Option<String>,
}

impl<T> RecordPage<T> {
    /// Cuts the extra row [`RecordFilter::fetch`] asked for; `cursor` names a row for the next page.
    pub fn new(
        mut rows: Vec<T>,
        total: i64,
        filter: &RecordFilter,
        cursor: impl Fn(&T) -> String,
    ) -> Self {
        let size = usize::try_from(filter.limit).unwrap_or(0);
        let more = rows.len() > size;
        rows.truncate(size);
        let next_cursor = rows.last().filter(|_| more).map(cursor);
        Self {
            elements: rows,
            total,
            next_cursor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RecordFilter, RecordOrder, RecordPage, RecordPlace, RecordSort};

    #[test]
    fn a_page_names_the_next_one_only_when_there_is_one() {
        let filter = RecordFilter {
            limit: 2,
            ..RecordFilter::default()
        };
        assert_eq!(filter.fetch(), 3);
        let full = RecordPage::new(vec![1, 2, 3], 33, &filter, ToString::to_string);
        assert_eq!((full.elements, full.total), (vec![1, 2], 33));
        assert_eq!(full.next_cursor.as_deref(), Some("2"));
        let last = RecordPage::new(vec![1, 2], 33, &filter, ToString::to_string);
        assert_eq!(last.next_cursor, None);
        let empty = RecordPage::<i64>::new(vec![], 0, &filter, ToString::to_string);
        assert_eq!((empty.elements.len(), empty.next_cursor), (0, None));
    }

    #[test]
    fn a_cursor_belongs_to_the_order_it_was_given_out_for() {
        let by_end = RecordFilter {
            sorted: RecordOrder {
                by: RecordSort::End,
                ascending: true,
            },
            ..RecordFilter::default()
        };
        let cursor = by_end.cursor(-7, "ord:1:rental");
        let after = |filter: &RecordFilter, cursor: &str| {
            RecordFilter {
                after: Some(cursor.into()),
                ..filter.clone()
            }
            .start()
        };
        assert_eq!(
            after(&by_end, &cursor).unwrap(),
            Some(RecordPlace {
                place: -7,
                id: "ord:1:rental".into()
            })
        );
        for unknown in [
            "",
            "rent-1",
            "created.desc",
            "created.desc:x:rent-1",
            "created.desc:1:",
            &cursor,
        ] {
            let refused = after(&RecordFilter::default(), unknown).unwrap_err();
            assert!(refused.1.starts_with("Unknown page"), "{unknown}");
        }
        assert_eq!(by_end.start().unwrap(), None);
    }

    #[test]
    fn only_a_plain_list_is_read_newest_first() {
        let plain = RecordFilter {
            states: Some(vec!["open".into()]),
            ..RecordFilter::default()
        };
        assert!(plain.is_newest_first());
        let narrowed = RecordFilter {
            models: Some(vec!["tool-rental".into()]),
            ..plain.clone()
        };
        let reordered = RecordFilter {
            sorted: RecordOrder {
                by: RecordSort::Created,
                ascending: true,
            },
            ..plain
        };
        assert!(!narrowed.is_newest_first() && !reordered.is_newest_first());
    }
}
