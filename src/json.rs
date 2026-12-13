//! Minimal JSON: bedside-proto's reader and writer (agent-coord's
//! state.json, the jobs and agents answers, the files' summaries).
pub use bedside_proto::json::*;

/// The same JSON, members in any order (numbers compared as numbers: the
/// daemon writes `3.000`, bedside-proto's writer `3`): what the tests of
/// the crate's typed answers compare.
#[cfg(test)]
pub fn same_json(a: &Value, b: &Value) -> bool {
    use Value::{Arr, Obj};
    match (a, b) {
        (Obj(x), Obj(y)) => x.len() == y.len() && x.iter().all(|(k, v)| b.get(k).is_some_and(|w| same_json(v, w))),
        (Arr(x), Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_json(v, w)),
        _ => a == b,
    }
}
