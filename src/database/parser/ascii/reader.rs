use crate::database::parser::Span;

use super::Ascii;

// TODO: Simple parser which starts/stops at valid utf8 starting bytes. Invalid utf8 bytes at the start and end of the string are ignored.
// TODO: is used to return valid spans of utf8 where only ascii relevant data must be checked.
// TODO: To this end, we should have collect_until and discard_until
// TODO: OR: we just always return the slice, but only use it sometimes...
// AsciiSeeker is then not used anymore....
// TODO: how can we guarantee that each slice coincide with the correct string?
// TODO: ---> we should use a "SpanPool". Each Pool contains one string and the corresponding spans.
// TODO: spans are then only returned as a reference (to read from), ownership has the pool.
// TODO: the pool can be the reader --> but then we need to tell the pool to delete spans if we do not need them anymore...
// TODO: OR: we return both the slice and the span. When the span should be used, we have to check again (or use unsafe)

/**
 * Reader which only start/stops at valid utf8 starting bytes or the start and end of the string.
 * It also returns always a valid ascii and each invalid underlying utf8 byte is shown as the ascii substitute.
 * Such one can read valid utf8 and parse it when ascii characters are the only relevant token start- and endpoints.
 */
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

    // slice MUST BE INNER SLICE OF whole, otherwise UB
    pub unsafe fn get_span_unsafe(whole: &'a str, slice: &'a str) -> (usize, usize) {
        let start = unsafe { slice.as_ptr().offset_from_unsigned(whole.as_ptr()) };
        let end = start + slice.len();
        (start, end)
    }

    pub fn get_span(whole: &'a str, slice: &'a str) -> Option<(usize, usize)> {
        let whole_beg = whole.as_ptr() as usize;
        let whole_end = whole_beg + whole.len();
        let slice_beg = slice.as_ptr() as usize;
        let slice_end = slice_beg + slice.len();
        if whole_beg > slice_beg || slice_end > whole_end {
            None
        } else {
            Some((slice_beg - whole_beg, slice_end - slice_beg))
        }
    }

    /**
     * Returns true if the current byte is a starting utf8 byte.
     */
    fn starting_byte(&self, offset: usize) -> bool {
        offset == self.bytes.len() || self.bytes[offset] & 0b11000000u8 != 0b10000000u8
    }

    pub fn current_ascii(&self) -> Option<Ascii> {
        self.ascii(self.head)
    }

    pub fn ascii(&self, offset: usize) -> Option<Ascii> {
        if offset < self.bytes.len() {
            Some(Ascii::from_u8(self.bytes[offset]).unwrap_or(Ascii::Substitute))
        } else {
            None
        }
    }

    /**
     * Returns the next char. If the next char is ascii, returns the ascii value. Otherwise it will return the Ascii::Substitute.
     * The char is always a starting point of utf8. The Ascii::Substitute is used for non-ascii chars.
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

    /**
     * Returns position of the current ascii
     */
    pub fn head(&self) -> usize {
        self.head
    }

    /**
     * Safety:
     * This method should only be called with correct starting bytes tail.
     * All offset values returned by AsciiReader are valid values for tail.
     */
    pub unsafe fn slice_unchecked(&self, tail: usize) -> &'a str {
        // Safety: We only get valid str, self.head is always a valid starting point and tail must be valid by contract.
        unsafe { std::str::from_utf8_unchecked(&self.bytes[tail..self.head]) }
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
     * Get the string from the chars in the range of the collect() method, without advancing tail.
     *
     * Safety: Given span must be valid start and end point for utf8. This is not checked.
     * AsciiSeeker always returns a valid span for this method.
     */
    pub unsafe fn slice_of_unchecked(&self, span: Span) -> &'a str {
        // Safety: We only got a valid str and span must create a valid substring.
        unsafe { std::str::from_utf8_unchecked(&self.bytes[span.start()..span.end()]) }
    }

    pub fn slice_of(&self, span: Span) -> Option<&'a str> {
        if self.starting_byte(span.start()) && self.starting_byte(span.end()) {
            Some(unsafe { self.slice_of_unchecked(span) })
        } else {
            None
        }
    }

    pub fn eof(&self) -> bool {
        self.head >= self.bytes.len()
    }

    fn clamp(&mut self, head: usize) {
        let mut offset = head as i64;
        let dir = if self.head <= head { 1 } else { -1 };
        while !self.starting_byte(offset as usize) && offset > 0 {
            offset += dir;
        }
        self.head = offset as usize;
    }

    // /**
    //  * Safety: Given offset must be a valid starting point for utf-8 bytes
    //  */
    // pub unsafe fn set_unchecked(&mut self, offset: usize) {
    //     self.head = offset;
    // }

    // pub fn set(&mut self, offset: usize) -> bool {
    //     if self.head <= self.bytes.len() && self.starting_byte(offset) {
    //         self.head = offset;
    //         true
    //     } else {
    //         false
    //     }
    // }
}

impl<'a> std::io::Seek for AsciiReader<'a> {
    /**
     * Seeking is done in bytes and clamped to the next starting byte of utf8. Panic might occur when seeking backwards.
     */
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        let (base_pos, offset) = match pos {
            std::io::SeekFrom::Start(n) => {
                self.clamp(n as usize);
                return Ok(self.head as u64);
            }
            std::io::SeekFrom::End(n) => (self.bytes.len() as u64, n),
            std::io::SeekFrom::Current(n) => (self.head as u64, n),
        };
        match base_pos.checked_add_signed(offset) {
            Some(n) => {
                self.clamp(n as usize);
                Ok(self.head as u64)
            }
            None => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid seek to a negative or overflowing position",
            )),
        }
    }
}
