//! One client.h MPV_FORMAT_NODE read for a coherent VO sample. Keep the
//! borrowed node graph private, with one matching mpv_free_node_contents.
use super::{CStr, Player, c_char, c_int};

#[repr(C)]
union Value {
    list: *const List,
    string: *const c_char,
    integer: i64,
    number: f64,
}
#[repr(C)]
pub(super) struct Node {
    value: Value,
    format: c_int,
}
#[repr(C)]
struct List {
    num: c_int,
    values: *const Node,
    keys: *const *const c_char,
}
impl Default for Node {
    fn default() -> Self {
        Self {
            value: Value { integer: 0 },
            format: 0,
        }
    }
}
impl Node {
    fn list(&self, format: c_int) -> Option<(&List, &[Node])> {
        if self.format != format || !matches!(format, 7 | 8) {
            return None;
        }
        // SAFETY: client.h array/map natural tags, backing storage is owned by root.
        unsafe {
            let list = self.value.list.as_ref()?;
            if !(1..=1024).contains(&list.num) || list.values.is_null() {
                return None;
            }
            Some((
                list,
                std::slice::from_raw_parts(list.values, list.num as usize),
            ))
        }
    }
    fn field(&self, name: &CStr) -> Option<&Node> {
        let (list, items) = self.list(8)?;
        if list.keys.is_null() {
            return None;
        }
        // SAFETY: map keys have the same count as values and are NUL-terminated.
        items.iter().enumerate().find_map(|(i, node)| unsafe {
            let key = *list.keys.add(i);
            (!key.is_null() && CStr::from_ptr(key) == name).then_some(node)
        })
    }
    fn sample(&self, kind: &CStr) -> Option<(Option<f64>, Vec<String>)> {
        let (_, items) = self.field(kind)?.list(7)?;
        let mut total = Some(0.);
        let mut names = Vec::new();
        for pass in items {
            let time = pass.field(c"last")?;
            let desc = pass.field(c"desc")?;
            if time.format != 4 || desc.format != 1 {
                return None;
            }
            // SAFETY: checked MPV_FORMAT_INT64 and MPV_FORMAT_STRING tags.
            unsafe {
                let ns = time.value.integer;
                total = total.filter(|_| ns > 0).map(|n| n + ns as f64 / 1e6);
                if !desc.value.string.is_null() {
                    names.push(
                        CStr::from_ptr(desc.value.string)
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
        Some((total, names))
    }
}
impl Player {
    pub fn render_sample(&self, paused: bool) -> Option<(Option<f64>, Vec<String>)> {
        self.sample_pass(if paused { c"redraw" } else { c"fresh" })
    }
    pub(super) fn sample_pass(&self, kind: &CStr) -> Option<(Option<f64>, Vec<String>)> {
        let mut root = self.property::<Node>(c"vo-passes", 6)?;
        let result = root.sample(kind);
        // SAFETY: successful get_property transfers one root to this caller.
        unsafe { (self.api.free_node)(&mut root) };
        result
    }
}
