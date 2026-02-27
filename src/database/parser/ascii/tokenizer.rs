use crate::database::parser::Span;

use super::Ascii;

// TODO: have until() methods -> until_alpha_numeric() and so on. Always returns a &str. If span is needed, can be calculated by "get_span".
// TODO: we might want to return the span anyways.... unclear for now. Basically we want to guarantee that the "cover" of the token is not overlapping
// TODO: as long as no seeking was involved.

// TODO: until can hve either a function or an array of breakpoints. For ease of use, some common breakpoints are hardcoded (like parse until some non-space comes)

/**
 * Reader which only start/stops at valid utf8 starting bytes or the start and end of the string.
 * It also returns always a valid ascii and each invalid underlying utf8 byte is shown as the ascii substitute.
 * Such one can read valid utf8 and parse it when ascii characters are the only relevant token start- and endpoints.
 */
pub struct AsciiTokenizer<'a> {
    bytes: &'a [u8],
    head: usize,
}

impl<'a> AsciiTokenizer<'a> {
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
        self.bytes[offset] & 0b11000000u8 != 0b10000000u8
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
    pub fn next_starting_byte(&mut self) -> Option<Ascii> {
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
     * All offset values returned by AsciiTokenizer are valid values for tail.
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

    pub fn sof(&self) -> bool {
        self.head == 0
    }

    /**
     * Set head to next ascii value from wanted head.
     */
    fn clamp_to_starting_byte(&mut self, head: usize) {
        let mut offset = head as i64;
        let dir = if self.head <= head { 1 } else { -1 };
        while !self.starting_byte(offset as usize) && offset > 0 {
            offset += dir;
        }
        self.head = offset as usize;
    }

    fn clamp_to_next_ascii(&mut self, head: u64) {
        self.head = head as usize;
        while self
            .bytes
            .get(self.head)
            .is_some_and(|byte| Ascii::from_u8(*byte).is_none())
        {
            self.head += 1;
        }
    }

    fn clamp_to_prev_ascii(&mut self, head: u64) {
        self.head = head as usize;
        while self.head > 0
            && self
                .bytes
                .get(self.head)
                .is_some_and(|byte| Ascii::from_u8(*byte).is_none())
        {
            self.head -= 1;
        }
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

impl<'a> Iterator for AsciiTokenizer<'a> {
    type Item = Ascii;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let byte = *self.bytes.get(self.head)?;
            self.head += 1;
            if let Some(value) = Ascii::from_u8(byte) {
                return Some(value);
            }
        }
    }
}

impl<'a> std::io::Seek for AsciiTokenizer<'a> {
    /**
     * Seeking is done in bytes and clamped to the next ascii value (in the direction of the seeking). Panic might occur when seeking backwards.
     */
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        let (base_pos, offset) = match pos {
            std::io::SeekFrom::Start(n) => {
                self.clamp_to_next_ascii(n);
                return Ok(self.head as u64);
            }
            std::io::SeekFrom::End(n) => (self.bytes.len() as u64, n),
            std::io::SeekFrom::Current(n) => (self.head as u64, n),
        };
        match base_pos.checked_add_signed(offset) {
            Some(n) => {
                if offset >= 0 {
                    self.clamp_to_next_ascii(n);
                } else {
                    self.clamp_to_prev_ascii(n);
                }
                Ok(self.head as u64)
            }
            None => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid seek to a negative or overflowing position",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::database::parser::ascii::{Ascii, tokenizer::AsciiTokenizer};

    #[test]
    fn test_iteration() {
        // empty string
        let text = "";
        assert_eq!(AsciiTokenizer::new(text).collect::<Vec<_>>(), vec![]);

        // ascii only
        let text = "Hello, World!";
        assert_eq!(
            AsciiTokenizer::new(text).collect::<Vec<_>>(),
            text.chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // non-ascii only
        let text = "éöß你好🚀";
        assert_eq!(AsciiTokenizer::new(text).collect::<Vec<_>>(), vec![]);

        // mixed
        let text = "Héllö Wørld 🚀!";
        assert_eq!(
            AsciiTokenizer::new(text).collect::<Vec<_>>(),
            "Hll Wrld !"
                .chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // leading and trailing unicode
        let text = "🚀🚀Hello🚀🚀";
        assert_eq!(
            AsciiTokenizer::new(text).collect::<Vec<_>>(),
            "Hello"
                .chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // consecutive multibyte sequences
        let text = "A你好🚀éB";
        assert_eq!(
            AsciiTokenizer::new(text).collect::<Vec<_>>(),
            "AB".chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // combining marks
        let text = "e\u{301}x";
        assert_eq!(
            AsciiTokenizer::new(text).collect::<Vec<_>>(),
            "ex".chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // null byte
        let text = "A\0B";
        assert_eq!(
            AsciiTokenizer::new(text).collect::<Vec<_>>(),
            "A\0B"
                .chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_iterator_exhaustion() {
        let text = "A🚀B";
        let mut it = AsciiTokenizer::new(text);
        assert_eq!(it.next(), Some(Ascii::from_char('A').unwrap()));
        assert_eq!(it.next(), Some(Ascii::from_char('B').unwrap()));
        assert_eq!(it.next(), None);
        assert_eq!(it.next(), None); // must stay None
    }

    #[test]
    fn fuzz_ascii_test() {
        //text should be fuzzed
        let text = "Héllö 🚀 ASCII テスト 123";
        assert_eq!(
            AsciiTokenizer::new(text).collect::<Vec<_>>(),
            text.chars()
                .filter(|c| c.is_ascii())
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );
    }
}
