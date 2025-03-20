use super::{PayloadType, TagId};

pub trait TagManager {
    fn get_raw(&self, name: &str) -> Option<(TagId, PayloadType)>;
    fn get(&self, name: &str) -> Option<(TagId, PayloadType)> {
        let mut raw_bytes = Vec::new();
        for &byte in name.as_bytes() {
            // escape character / and quotes ""
            if byte != 34u8 && byte != 92u8 {
                raw_bytes.push(byte);
            }
        }
        // Safety: we deleted only ascii characters, which are 1 byte long, thus the resulting string is still valid utf-8
        self.get_raw(unsafe { std::str::from_utf8_unchecked(raw_bytes.as_slice()) })
    }
}
