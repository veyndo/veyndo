//! One page of a shop's records: the filters every record list understands, its cursor and the exact number of matches.
use serde::Serialize;

/// The name of the model of a record whose order follows none.
pub const NO_MODEL: &str = "";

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
    /// Only records whose agreed end lies before this moment, in seconds since 1970.
    pub ends_before: Option<i64>,
    /// The cursor of the last record of the page before.
    pub after: Option<String>,
    pub limit: i64,
}

impl RecordFilter {
    /// One row more than a page, so the list knows whether another page follows.
    pub fn fetch(&self) -> i64 {
        self.limit.saturating_add(1)
    }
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
    use super::{RecordFilter, RecordPage};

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
}
