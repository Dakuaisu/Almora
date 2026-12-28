//! The rows a device keeps between pulls, and the changes to them. A list is every array the
//! rows object holds; the authority names each row, and a device proves a changed list by the
//! number of its rows and a checksum of their names in order.
use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value};

use super::rows::decode_rows;
use super::{ProjectionSnapshot, book::BookFormatError};
use crate::Role;

/// Lists with the names of every row in order: the answers of an authority asked for no format.
pub const NAMED_LISTS: u64 = 1;
/// Lists with the rows that went and came only, and without those a device computes.
pub const LIST_EDITS: u64 = 2;

/// Changes the device cannot apply to what it holds: it asks for everything.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeltaMismatch;

/// The rows a device holds: the rows object without its lists, and each list's
/// `(name, row JSON)` in order by path (`customers`, `owner.book.sales`, ...).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StoredRows {
    /// The format they came in, which later changes must be in too; 0 for rows no authority
    /// named.
    pub format: u64,
    pub rest: String,
    pub lists: BTreeMap<String, Vec<(String, String)>>,
}

/// The checksum of a list: 64 bits of the SHA-256 of its rows' names in order.
pub fn list_sum<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let mut text = String::new();
    for name in names {
        if !text.is_empty() {
            text.push(',');
        }
        text.push_str(name);
    }
    let mut hex = crate::legacy::sha256_hex(text.as_bytes());
    hex.truncate(16);
    hex
}

/// Takes the lists `format` names out of `rows`: what is left, and each list by path.
pub fn take_lists(mut rows: Value, format: u64) -> (Value, BTreeMap<String, Vec<Value>>) {
    fn level(object: &mut Map<String, Value>, prefix: &str, every: bool, out: &mut Lists) {
        let keys: Vec<String> = object.keys().cloned().collect();
        for key in keys {
            let path = format!("{prefix}{key}");
            match object.get_mut(&key) {
                Some(Value::Array(_)) => {
                    if let Some(Value::Array(items)) = object.remove(&key) {
                        out.insert(path, items);
                    }
                }
                Some(Value::Object(inner))
                    if every
                        || matches!(
                            path.as_str(),
                            "owner" | "owner.book" | "manager" | "manager.book"
                        ) =>
                {
                    level(inner, &format!("{path}."), every, out);
                }
                _ => {}
            }
        }
    }
    type Lists = BTreeMap<String, Vec<Value>>;
    let mut lists = Lists::new();
    if let Value::Object(object) = &mut rows {
        level(object, "", format != NAMED_LISTS, &mut lists);
    }
    (rows, lists)
}

/// Puts `items` back where [`take_lists`] took them from.
///
/// # Errors
/// [`BookFormatError`] when `rows` has no such place.
pub fn put_list(rows: &mut Value, path: &str, items: Vec<Value>) -> Result<(), BookFormatError> {
    let (parents, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut node = rows;
    for part in parents.split('.').filter(|part| !part.is_empty()) {
        node = node.get_mut(part).ok_or(BookFormatError)?;
    }
    node.as_object_mut()
        .ok_or(BookFormatError)?
        .insert(last.to_owned(), Value::Array(items));
    Ok(())
}

impl StoredRows {
    /// Full rows as the authority named them (`names`: list path → names in order; an empty
    /// list may be absent).
    ///
    /// # Errors
    /// [`DeltaMismatch`] when the names do not match the rows.
    pub fn named(rows: Value, names: &Value, format: u64) -> Result<Self, DeltaMismatch> {
        let (rest, taken) = take_lists(rows, format);
        let mut lists = BTreeMap::new();
        for (path, items) in taken {
            let names = match names.get(&path) {
                Some(Value::Array(names)) => names.as_slice(),
                None if items.is_empty() => &[],
                _ => return Err(DeltaMismatch),
            };
            if names.len() != items.len() {
                return Err(DeltaMismatch);
            }
            let list = names
                .iter()
                .zip(items)
                .map(|(name, item)| {
                    let name = name.as_str().ok_or(DeltaMismatch)?;
                    Ok((name.to_owned(), item.to_string()))
                })
                .collect::<Result<Vec<_>, DeltaMismatch>>()?;
            lists.insert(path, list);
        }
        Ok(Self {
            format,
            rest: rest.to_string(),
            lists,
        })
    }

    /// The rows of a snapshot that came without them; no changes ever fit these.
    pub fn unnamed(snapshot: &ProjectionSnapshot) -> Self {
        let (rest, taken) = take_lists(super::rows::encode_rows(snapshot), LIST_EDITS);
        Self {
            format: 0,
            rest: rest.to_string(),
            lists: taken
                .into_iter()
                .map(|(path, items)| {
                    let named = |(at, item): (usize, Value)| (at.to_string(), item.to_string());
                    (path, items.into_iter().enumerate().map(named).collect())
                })
                .collect(),
        }
    }

    /// The rows object these were taken from.
    ///
    /// # Errors
    /// [`BookFormatError`] for text that is not the rows' JSON.
    pub fn rows(&self) -> Result<Value, BookFormatError> {
        let parse = |text: &str| serde_json::from_str(text).map_err(|_| BookFormatError);
        let mut rows = parse(&self.rest)?;
        for (path, list) in &self.lists {
            let items = list
                .iter()
                .map(|(_, body)| parse(body))
                .collect::<Result<_, _>>()?;
            put_list(&mut rows, path, items)?;
        }
        Ok(rows)
    }

    /// The snapshot these rows make for `role`.
    ///
    /// # Errors
    /// [`BookFormatError`] for rows no authority sends.
    pub fn snapshot(&self, role: Role) -> Result<ProjectionSnapshot, BookFormatError> {
        decode_rows(&self.rows()?, role)
    }
}

/// Where a row of a changed list comes from: its index in the held list, or in
/// [`ListEdit::put`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowSource {
    Held(usize),
    Put(usize),
}

/// What became of one list.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ListEdit {
    /// The number of its rows now, and their [`list_sum`].
    pub count: usize,
    pub sum: String,
    /// Names of rows that went. A row that also came back is in `put`, and one that came and
    /// went again was never held.
    pub gone: Vec<String>,
    /// `(index in the list now, name, row JSON)`, by index.
    pub put: Vec<(usize, String, String)>,
}

impl ListEdit {
    pub fn is_unchanged(&self) -> bool {
        self.gone.is_empty() && self.put.is_empty()
    }

    /// The list now, from the names of the rows held.
    ///
    /// # Errors
    /// [`DeltaMismatch`] when the result does not have this edit's count and checksum.
    pub fn fit(&self, held: &[&str]) -> Result<Vec<RowSource>, DeltaMismatch> {
        let replaced: HashSet<&str> = self
            .gone
            .iter()
            .chain(self.put.iter().map(|(_, name, _)| name))
            .map(String::as_str)
            .collect();
        let mut kept = (0..held.len()).filter(|at| !replaced.contains(held[*at]));
        let mut put = self.put.iter().enumerate().peekable();
        let mut list = Vec::with_capacity(held.len() + self.put.len());
        loop {
            if let Some((at, _)) = put.next_if(|(_, (index, _, _))| *index == list.len()) {
                list.push(RowSource::Put(at));
            } else if let Some(at) = kept.next() {
                list.push(RowSource::Held(at));
            } else {
                break;
            }
        }
        let names = list.iter().map(|source| match *source {
            RowSource::Held(at) => held[at],
            RowSource::Put(at) => self.put[at].1.as_str(),
        });
        if put.next().is_some() || list.len() != self.count || list_sum(names) != self.sum {
            return Err(DeltaMismatch);
        }
        Ok(list)
    }
}

/// The changes since a device's checkpoint, as an authority sends them in [`LIST_EDITS`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RowEdits {
    /// The checkpoint they start from.
    pub base: u64,
    /// The rows object now, without its lists.
    pub rest: String,
    /// Every list, changed or not.
    pub lists: BTreeMap<String, ListEdit>,
}

impl RowEdits {
    /// Reads a `delta`.
    ///
    /// # Errors
    /// [`DeltaMismatch`] for another format or a malformed one.
    pub fn read(delta: &Value) -> Result<Self, DeltaMismatch> {
        fn list(edit: &Value) -> Option<ListEdit> {
            let rows = |key: &str| match &edit[key] {
                Value::Null => Some(&[][..]),
                Value::Array(rows) => Some(rows.as_slice()),
                _ => None,
            };
            Some(ListEdit {
                count: usize::try_from(edit["n"].as_u64()?).ok()?,
                sum: edit["sum"].as_str()?.to_owned(),
                gone: rows("gone")?
                    .iter()
                    .map(|name| name.as_str().map(str::to_owned))
                    .collect::<Option<_>>()?,
                put: rows("put")?
                    .iter()
                    .map(|row| match row.as_array()?.as_slice() {
                        [at, name, body] => Some((
                            usize::try_from(at.as_u64()?).ok()?,
                            name.as_str()?.to_owned(),
                            body.to_string(),
                        )),
                        _ => None,
                    })
                    .collect::<Option<_>>()?,
            })
        }
        let read = || {
            if delta["format"].as_u64()? != LIST_EDITS || !delta["rest"].is_object() {
                return None;
            }
            Some(Self {
                base: delta["base"].as_u64()?,
                rest: delta["rest"].to_string(),
                lists: delta["lists"]
                    .as_object()?
                    .iter()
                    .map(|(path, edit)| Some((path.clone(), list(edit)?)))
                    .collect::<Option<_>>()?,
            })
        };
        read().ok_or(DeltaMismatch)
    }

    /// The rows now, from the ones held.
    ///
    /// # Errors
    /// [`DeltaMismatch`] when a list cannot be proved.
    pub fn apply(&self, held: &StoredRows) -> Result<StoredRows, DeltaMismatch> {
        if held.format != LIST_EDITS || !held.lists.keys().eq(self.lists.keys()) {
            return Err(DeltaMismatch);
        }
        let mut lists = BTreeMap::new();
        for ((path, edit), rows) in self.lists.iter().zip(held.lists.values()) {
            let names: Vec<&str> = rows.iter().map(|(name, _)| name.as_str()).collect();
            let list = edit
                .fit(&names)?
                .into_iter()
                .map(|source| match source {
                    RowSource::Held(at) => rows[at].clone(),
                    RowSource::Put(at) => {
                        let (_, name, body) = &edit.put[at];
                        (name.clone(), body.clone())
                    }
                })
                .collect();
            lists.insert(path.clone(), list);
        }
        Ok(StoredRows {
            format: LIST_EDITS,
            rest: self.rest.clone(),
            lists,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{LIST_EDITS, ListEdit, NAMED_LISTS, RowEdits, RowSource, StoredRows, list_sum};
    use serde_json::json;

    fn edit(now: &[&str], gone: &[&str], put: &[usize]) -> ListEdit {
        ListEdit {
            count: now.len(),
            sum: list_sum(now.iter().copied()),
            gone: gone.iter().map(|name| (*name).to_owned()).collect(),
            put: put
                .iter()
                .map(|at| (*at, now[*at].to_owned(), format!("\"{}\"", now[*at])))
                .collect(),
        }
    }

    #[test]
    fn a_changed_list_takes_rows_at_any_place_and_is_proved() {
        use RowSource::{Held, Put};
        let held = ["a", "b", "c"];
        for (now, gone, put, expected) in [
            (
                &["a", "b", "c"][..],
                &[][..],
                &[][..],
                vec![Held(0), Held(1), Held(2)],
            ),
            (
                &["a", "b", "c", "d"],
                &[],
                &[3],
                vec![Held(0), Held(1), Held(2), Put(0)],
            ),
            (
                &["d", "a", "e", "c"],
                &["b"],
                &[0, 2],
                vec![Put(0), Held(0), Put(1), Held(2)],
            ),
            // A row that went and came back, elsewhere, and one never held that is gone again.
            (
                &["b", "c", "a"],
                &["x"],
                &[2],
                vec![Held(1), Held(2), Put(0)],
            ),
            (&[], &["a", "b", "c"], &[], vec![]),
        ] {
            assert_eq!(edit(now, gone, put).fit(&held), Ok(expected), "{now:?}");
        }
        // A missing row, one too many, another order and a place past the end.
        assert!(edit(&["a", "b", "c", "d"], &[], &[]).fit(&held).is_err());
        assert!(edit(&["a", "b"], &[], &[]).fit(&held).is_err());
        assert!(edit(&["b", "a", "c"], &[], &[]).fit(&held).is_err());
        let mut past = edit(&["a", "b", "c", "d"], &[], &[3]);
        past.put[0].0 = 9;
        assert!(past.fit(&held).is_err());
        let mut wrong = edit(&["a", "b", "c", "d"], &[], &[3]);
        wrong.sum = "0".repeat(16);
        assert!(wrong.fit(&held).is_err());
    }

    #[test]
    fn lists_are_taken_at_the_depth_of_their_format_and_put_back() {
        let rows = json!({"catalog": [{"id": 9}], "note": null,
            "owner": {"stock_value": 3, "book": {"sales": [1, 2], "crates": {"last_id": 4,
                "templates": [], "piece_mrps": [[1, 5]]}}}});
        let names = json!({"catalog": ["c"], "owner.book.sales": ["s", "t"],
            "owner.book.crates.piece_mrps": ["p"]});
        let deep = StoredRows::named(rows.clone(), &names, LIST_EDITS).unwrap();
        assert_eq!(
            deep.lists.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                "catalog",
                "owner.book.crates.piece_mrps",
                "owner.book.crates.templates",
                "owner.book.sales"
            ]
        );
        assert_eq!(
            deep.rest,
            r#"{"note":null,"owner":{"book":{"crates":{"last_id":4}},"stock_value":3}}"#
        );
        assert_eq!(deep.rows().unwrap(), rows);
        let shallow = StoredRows::named(rows.clone(), &names, NAMED_LISTS).unwrap();
        assert_eq!(shallow.lists.len(), 2);
        assert_eq!(shallow.rows().unwrap(), rows);
        assert!(StoredRows::named(rows, &json!({"catalog": ["c"]}), LIST_EDITS).is_err());
    }

    #[test]
    fn changes_in_another_format_or_for_other_lists_fit_nothing() {
        let held = StoredRows::named(json!({"a": [1]}), &json!({"a": ["x"]}), LIST_EDITS).unwrap();
        let same = json!({"n": 1, "sum": list_sum(["x"])});
        let delta = json!({"format": 2, "base": 1, "rest": {}, "lists": {"a": same}});
        assert_eq!(
            RowEdits::read(&delta).unwrap().apply(&held),
            Ok(held.clone())
        );
        for format in [json!(1), json!(3), json!(null)] {
            let mut other = delta.clone();
            other["format"] = format;
            assert!(RowEdits::read(&other).is_err());
        }
        let mut more = delta;
        more["lists"]["b"] = json!({"n": 0, "sum": list_sum([])});
        assert!(RowEdits::read(&more).unwrap().apply(&held).is_err());
        let older = StoredRows {
            format: NAMED_LISTS,
            ..held
        };
        more["lists"].as_object_mut().unwrap().remove("b");
        assert!(RowEdits::read(&more).unwrap().apply(&older).is_err());
    }
}
