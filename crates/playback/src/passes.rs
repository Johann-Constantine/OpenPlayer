//! One client.h MPV_FORMAT_NODE read for a coherent VO sample. Keep the
//! borrowed node graph private, with one matching mpv_free_node_contents.
use super::{CStr, Player, c_char, c_int};

#[repr(C)]
union Value {
    list: *const List,
    string: *const c_char,
    integer: i64,
    number: f64,
    bytes: *const ByteArray,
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
#[repr(C)]
struct ByteArray {
    data: *const u8,
    size: usize,
}
impl Node {
    pub(super) fn video_frame(&self) -> Option<(usize, usize, usize, &[u8])> {
        let integer = |name: &CStr| {
            let v = self.field(name)?;
            // SAFETY: MPV_FORMAT_INT64 checked before reading its union arm.
            if v.format != 4 {
                return None;
            }
            usize::try_from(unsafe { v.value.integer }).ok()
        };
        let format = self.field(c"format")?;
        // SAFETY: format 1 is a borrowed NUL-terminated MPV_FORMAT_STRING.
        if format.format != 1
            || unsafe {
                format.value.string.is_null() || CStr::from_ptr(format.value.string) != c"bgr0"
            }
        {
            return None;
        }
        let data = self.field(c"data")?;
        if data.format != 9 {
            return None;
        }
        // SAFETY: MPV_FORMAT_BYTE_ARRAY from screenshot-raw (default bgr0).
        // libmpv owns the result until the next event. Reject negative strides.
        let (w, h, stride) = (integer(c"w")?, integer(c"h")?, integer(c"stride")?);
        unsafe {
            let b = data.value.bytes.as_ref()?;
            if b.data.is_null() || b.size > 32 * 1024 * 1024 {
                return None;
            }
            Some((w, h, stride, std::slice::from_raw_parts(b.data, b.size)))
        }
    }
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

impl Player {
    pub(super) fn devices(&self) -> Vec<(String, String)> {
        let Some(mut root) = self.property::<Node>(c"audio-device-list", 6) else {
            return vec![];
        };
        let mut out = vec![];
        if let Some((_, items)) = root.list(7) {
            for device in items {
                let read = |key: &CStr| -> Option<String> {
                    let value = device.field(key)?;
                    // SAFETY: checked MPV_FORMAT_STRING while the parent node is alive.
                    unsafe {
                        (value.format == 1 && !value.value.string.is_null()).then(|| {
                            CStr::from_ptr(value.value.string)
                                .to_string_lossy()
                                .into_owned()
                        })
                    }
                };
                if let Some(name) = read(c"name")
                    && name != "auto"
                {
                    out.push((name, read(c"description").unwrap_or_default()));
                }
            }
        }
        // SAFETY: get_property transferred one initialized root.
        unsafe { (self.api.free_node)(&mut root) };
        out
    }
}
