//! A monitor interface path alone can name a connector shared by two
//! identical external displays. Require a valid EDID serial for external keys.
use sha2::{Digest, Sha256};
use windows::{
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RegGetValueW},
    },
    core::{PCWSTR, w},
};

fn edid(path: &str) -> Option<[u8; 128]> {
    let mut components = path.strip_prefix(r"\\?\DISPLAY#")?.split('#');
    let model = components.next()?;
    let instance = components.next()?;
    if [model, instance]
        .iter()
        .any(|s| s.is_empty() || s.contains(['\\', '/']))
    {
        return None;
    }
    let key: Vec<u16> =
        format!(r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{model}\{instance}\Device Parameters")
            .encode_utf16()
            .chain([0])
            .collect();
    let mut bytes = [0u8; 4096];
    let mut len = bytes.len() as u32;
    // Read only the active target's monitor descriptor, never export its raw bytes.
    if unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key.as_ptr()),
            w!("EDID"),
            RRF_RT_REG_BINARY,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&mut len),
        )
    } != ERROR_SUCCESS
        || len < 128
    {
        return None;
    }
    let block: [u8; 128] = bytes[..128].try_into().ok()?;
    (block[..8] == [0, 255, 255, 255, 255, 255, 255, 0]
        && block.iter().fold(0u8, |a, b| a.wrapping_add(*b)) == 0)
        .then_some(block)
}

pub fn identify(path: &str, internal: bool) -> (Option<String>, Option<String>) {
    let path = path.to_ascii_uppercase();
    if path.is_empty() {
        return (None, None);
    }
    let block = edid(&path);
    let manufacturer = block.as_ref().and_then(|b| {
        let id = u16::from_be_bytes([b[8], b[9]]);
        let letters = [10, 5, 0].map(|shift| ((id >> shift) & 31) as u8 + b'@');
        letters
            .iter()
            .all(u8::is_ascii_uppercase)
            .then(|| String::from_utf8_lossy(&letters).into_owned())
    });
    let mut digest = Sha256::new();
    if internal {
        digest.update(path.as_bytes());
    } else if let Some(b) = block.as_ref() {
        let serial = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
        let text = b[54..126]
            .as_chunks::<18>()
            .0
            .iter()
            .find(|d| d[..5] == [0, 0, 0, 255, 0])
            .map(|d| String::from_utf8_lossy(&d[5..]).trim().to_owned())
            .unwrap_or_default();
        if matches!(serial, 0 | 1 | 0xffffffff | 0x01010101)
            && (text.len() < 4 || !text.bytes().any(|c| c.is_ascii_alphanumeric() && c != b'0'))
        {
            return (None, manufacturer);
        }
        digest.update(&b[8..16]);
        digest.update(text.as_bytes());
    } else {
        return (None, None);
    }
    let key = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    (Some(key), manufacturer)
}
