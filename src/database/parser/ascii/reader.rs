use super::Ascii;

pub struct AsciiReader<'a> {
    bytes: &'a [u8],
    head: usize,
}

impl<'a> AsciiReader<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            head: 0,
        }
    }

    fn starting_byte(&self, offset: usize) -> bool {
        offset == self.bytes.len() || self.bytes[offset] & 0b11000000u8 != 0b10000000u8
    }

    pub fn current_ascii(&self) -> Option<Ascii> {
        if self.head < self.bytes.len() {
            Some(Ascii::from_u8(self.bytes[self.head]).unwrap_or(Ascii::Substitute))
        } else {
            None
        }
    }

    /**
     * Returns the next char. If the next char is ascii, returns the ascii value. Otherwise it will return the Ascii::Substitute.
     *
     */
    pub fn next_ascii(&mut self) -> Option<Ascii> {
        loop {
            self.head += 1;
            if self.head >= self.bytes.len() {
                return None;
            }
            if self.starting_byte(self.head) {
                break;
            }
        }
        Some(Ascii::from_u8(self.bytes[self.head]).unwrap_or(Ascii::Substitute))
    }

    pub fn last_ascii(&mut self) -> Option<Ascii> {
        loop {
            self.head -= 1;
            if self.head == 0 {
                return None;
            }
            if self.starting_byte(self.head) {
                break;
            }
        }
        Some(Ascii::from_u8(self.bytes[self.head]).unwrap_or(Ascii::Substitute))
    }

    pub fn offset(&self) -> usize {
        self.head
    }

    /**
     * Safety:
     * This method should only be calles with correct starting bytes tail.
     * All offset values returned by AsciiReader are valid values for tail.
     */
    pub unsafe fn slice_unchecked(&self, tail: usize) -> &'a str {
        // Safety: We only get valid str, self.head is always a valid starting point and tail must be valid by contract.
        std::str::from_utf8_unchecked(&self.bytes[tail..self.head])
    }

    pub fn slice(&self, tail: usize) -> Option<&'a str> {
        if self.starting_byte(tail) {
            // Safety: tail is checked to be valid
            Some(unsafe { self.slice_unchecked(tail) })
        } else {
            None
        }
    }

    /**
     * Safety: Given offset must be a valid starting point for utf-8 bytes
     */
    pub unsafe fn set_unchecked(&mut self, offset: usize) {
        self.head = offset;
    }

    pub fn set(&mut self, offset: usize) -> bool {
        if self.head <= self.bytes.len() && self.starting_byte(offset) {
            self.head = offset;
            true
        } else {
            false
        }
    }
}
