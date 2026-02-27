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
    /**
     * Text must be smaller than the size of usize. That is, text.len() < usize::MAX. Otherwise iterations will never stop.
     */
    pub fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            head: usize::MAX,
        }
    }

    pub fn next_ascii(&mut self) -> Option<Ascii> {
        loop {
            self.head = self.head.wrapping_add(1);
            let byte = *self.bytes.get(self.head)?;
            if let Some(value) = Ascii::from_u8(byte) {
                return Some(value);
            }
        }
    }

    pub fn next_start_byte(&mut self) -> Option<u8> {
        loop {
            self.head = self.head.wrapping_add(1);
            let byte = *self.bytes.get(self.head)?;
            if Self::start_byte(byte) {
                return Some(byte);
            }
        }
    }

    /**
     * Advances to the next char. This function should usally not be needed.
     *
     * Performance: As we peek up to the 4 next bytes, this iteration is kinda slow.
     */
    pub fn next_char(&mut self) -> Option<char> {
        loop {
            self.head = self.head.wrapping_add(1);
            let byte = *self.bytes.get(self.head)?;
            if Self::start_byte(byte) {
                // SAFETY: checked if start is a starting byte. End point must be correct.
                return unsafe {
                    str::from_utf8_unchecked(&self.bytes[self.head..])
                        .chars()
                        .next()
                };
            }
        }
    }

    /**
     * Returns the current byte as ascii. If it is not an ascii value, Ascii::Substitute is returned.
     *
     * The returned value is the last byte returned by one of the next methods.
     * So it will be None at the start and at the end of the iterator.
     */
    pub fn current_ascii(&self) -> Option<Ascii> {
        self.bytes
            .get(self.head)
            .map(|byte| Ascii::from_u8(*byte).unwrap_or(Ascii::Substitute))
    }

    /**
     * Returns the current byte.
     *
     * The returned value is the last byte returned by one of the next methods.
     * So it will be None at the start and at the end of the iterator.
     */
    pub fn current_start_byte(&self) -> Option<u8> {
        self.bytes.get(self.head).copied()
    }

    /**
     * Returns the current char.
     *
     * The returned value starts at the last byte returned by one of the next methods.
     * So it will be None at the start and at the end of the iterator.
     */
    pub fn current_char(&self) -> Option<char> {
        // SAFETY: head is always at a starting byte or none
        self.bytes.get(self.head)?;
        unsafe {
            str::from_utf8_unchecked(&self.bytes[self.head..])
                .chars()
                .next()
        }
    }

    /**
     * Returns position of the current head
     */
    #[deprecated]
    pub fn head(&self) -> usize {
        self.head
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /**
     * SAFETY: tail must be a valid start_byte
     */
    unsafe fn slice(&self, tail: usize) -> &'a str {
        // Safety: We only get valid str, self.head is always a valid starting point and tail must be valid by contract.
        unsafe { std::str::from_utf8_unchecked(&self.bytes[tail..self.head]) }
    }

    /**
     * Move forward until the given ascii is found and return everything prior.
     */
    pub fn until_ascii(&mut self, c: Ascii) -> &'a str {
        let tail = self.head;
        while self.next_ascii().is_some_and(|ascii| ascii != c) {}
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    pub fn until_ascii_alphanumeric(&mut self) -> &'a str {
        self.until_ascii_fn(|a| a.is_alphanumeric())
    }

    pub fn until_ascii_numeric(&mut self) -> &'a str {
        self.until_ascii_fn(|a| a.is_numeric())
    }

    pub fn until_ascii_whitespace(&mut self) -> &'a str {
        self.until_ascii_fn(|a| a.is_whitespace())
    }

    pub fn until_ascii_in<const N: usize>(&mut self, chars: &[Ascii; N]) -> &'a str {
        let tail = self.head;
        while self
            .next_ascii()
            .is_some_and(|ascii| !chars.contains(&ascii))
        {}
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    pub fn until_ascii_fn<F>(&mut self, func: F) -> &'a str
    where
        F: Fn(Ascii) -> bool,
    {
        let tail = self.head;
        while self.next_ascii().is_some_and(|ascii| !func(ascii)) {}
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    pub fn until_byte_fn<F>(&mut self, func: F) -> &'a str
    where
        F: Fn(u8) -> bool,
    {
        let tail = self.head;
        while self.next_start_byte().is_some_and(|ascii| !func(ascii)) {}
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    /**
     * Move forward until the given char is found and return everything prior.
     */
    pub fn until_char(&mut self, c: char) -> &'a str {
        let tail = self.head;
        let mut iter = unsafe { str::from_utf8_unchecked(&self.bytes[self.head..]).char_indices() };
        let mut max = 0;
        while iter.next().is_some_and(|(index, ch)| {
            max = index;
            ch != c
        }) {}
        self.head += max;
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    pub fn until_whitespace(&mut self) -> &'a str {
        self.until_char_fn(|c| c.is_whitespace())
    }

    /**
     * Move forward until the given char is found and return everything prior.
     */
    pub fn until_char_fn<F>(&mut self, func: F) -> &'a str
    where
        F: Fn(char) -> bool,
    {
        let tail = self.head;
        let mut iter = unsafe { str::from_utf8_unchecked(&self.bytes[self.head..]).char_indices() };
        let mut max = 0;
        while iter.next().is_some_and(|(index, ch)| {
            max = index;
            !func(ch)
        }) {}
        self.head += max;
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    fn start_byte(byte: u8) -> bool {
        byte & 0b11000000u8 != 0b10000000u8
    }

    pub fn eof(&self) -> bool {
        self.head >= self.bytes.len()
    }

    pub fn sof(&self) -> bool {
        self.head == 0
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

    fn clamp_to_next_starting_byte(&mut self, head: u64) {
        self.head = head as usize;
        while self
            .bytes
            .get(self.head)
            .is_some_and(|byte| Self::start_byte(*byte))
        {
            self.head += 1;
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

impl<'a> std::io::Seek for AsciiTokenizer<'a> {
    /**
     * Seeking is done in bytes and clamped to the start byte. Panic might occur when seeking backwards.
     */
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        let (base_pos, offset) = match pos {
            std::io::SeekFrom::Start(n) => {
                self.clamp_to_next_starting_byte(n);
                return Ok(self.head as u64);
            }
            std::io::SeekFrom::End(n) => (self.bytes.len() as u64, n),
            std::io::SeekFrom::Current(n) => (self.head as u64, n),
        };
        match base_pos.checked_add_signed(offset) {
            Some(n) => {
                self.clamp_to_next_starting_byte(n);
                Ok(self.head as u64)
            }
            None => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid seek to a negative or overflowing position",
            )),
        }
    }
}

pub struct AsciiIterator<'a> {
    inner: AsciiTokenizer<'a>,
}

impl<'a> AsciiIterator<'a> {
    /**
     * Text must be smaller than the size of usize. That is, text.len() < usize::MAX. Otherwise iterations will never stop.
     */
    pub fn new(text: &'a str) -> Self {
        let mut tok = AsciiTokenizer::new(text);
        tok.clamp_to_next_ascii(0);
        Self { inner: tok }
    }

    pub fn current(&self) -> Option<Ascii> {
        self.inner.current_ascii()
    }
}

impl<'a> Iterator for AsciiIterator<'a> {
    type Item = Ascii;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next_ascii()
    }
}

impl<'a> std::io::Seek for AsciiIterator<'a> {
    /**
     * Seeking is done in bytes and clamped to the start byte. Panic might occur when seeking backwards.
     */
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        let (base_pos, offset) = match pos {
            std::io::SeekFrom::Start(n) => {
                self.inner.clamp_to_next_ascii(n);
                return Ok(self.inner.head as u64);
            }
            std::io::SeekFrom::End(n) => (self.inner.len() as u64, n),
            std::io::SeekFrom::Current(n) => (self.inner.head as u64, n),
        };
        match base_pos.checked_add_signed(offset) {
            Some(n) => {
                self.inner.clamp_to_next_ascii(n);
                Ok(self.inner.head as u64)
            }
            None => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid seek to a negative or overflowing position",
            )),
        }
    }
}

pub struct StartByteIterator<'a> {
    inner: AsciiTokenizer<'a>,
}

impl<'a> StartByteIterator<'a> {
    /**
     * Text must be smaller than the size of usize. That is, text.len() < usize::MAX. Otherwise iterations will never stop.
     */
    pub fn new(text: &'a str) -> Self {
        Self {
            inner: AsciiTokenizer::new(text),
        }
    }

    pub fn current(&self) -> Option<Ascii> {
        self.inner.current_ascii()
    }
}

impl<'a> Iterator for StartByteIterator<'a> {
    type Item = Ascii;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next_ascii()
    }
}

impl<'a> std::io::Seek for StartByteIterator<'a> {
    /**
     * Seeking is done in bytes and clamped to the start byte. Panic might occur when seeking backwards.
     */
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        let (base_pos, offset) = match pos {
            std::io::SeekFrom::Start(n) => {
                self.inner.clamp_to_next_starting_byte(n);
                return Ok(self.inner.head as u64);
            }
            std::io::SeekFrom::End(n) => (self.inner.len() as u64, n),
            std::io::SeekFrom::Current(n) => (self.inner.head as u64, n),
        };
        match base_pos.checked_add_signed(offset) {
            Some(n) => {
                self.inner.clamp_to_next_starting_byte(n);
                Ok(self.inner.head as u64)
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
    use std::io::Seek;

    use crate::database::parser::ascii::{Ascii, tokenizer::AsciiIterator};

    #[test]
    fn test_iteration() {
        // empty string
        let text = "";
        assert_eq!(AsciiIterator::new(text).collect::<Vec<_>>(), vec![]);

        // ascii only
        let text = "Hello, World!";
        assert_eq!(
            AsciiIterator::new(text).collect::<Vec<_>>(),
            text.chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // non-ascii only
        let text = "éöß你好🚀";
        assert_eq!(AsciiIterator::new(text).collect::<Vec<_>>(), vec![]);

        // mixed
        let text = "Héllö Wørld 🚀!";
        assert_eq!(
            AsciiIterator::new(text).collect::<Vec<_>>(),
            "Hll Wrld !"
                .chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // leading and trailing unicode
        let text = "🚀🚀Hello🚀🚀";
        assert_eq!(
            AsciiIterator::new(text).collect::<Vec<_>>(),
            "Hello"
                .chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // consecutive multibyte sequences
        let text = "A你好🚀éB";
        assert_eq!(
            AsciiIterator::new(text).collect::<Vec<_>>(),
            "AB".chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // combining marks
        let text = "e\u{301}x";
        assert_eq!(
            AsciiIterator::new(text).collect::<Vec<_>>(),
            "ex".chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );

        // null byte
        let text = "A\0B";
        assert_eq!(
            AsciiIterator::new(text).collect::<Vec<_>>(),
            "A\0B"
                .chars()
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_iterator_exhaustion() {
        let text = "A🚀B";
        let mut it = AsciiIterator::new(text);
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
            AsciiIterator::new(text).collect::<Vec<_>>(),
            text.chars()
                .filter(|c| c.is_ascii())
                .map(|c| Ascii::from_char(c).unwrap())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_seek_from_start() {
        let text = "éA🚀BöC中D";
        let mut tok = AsciiIterator::new(text);

        for start in 0..=text.len() {
            let offset = tok
                .seek(std::io::SeekFrom::Start(start as u64))
                .expect("no error should occur");

            // if there was some ascii point found
            if let Some(byte) = text.as_bytes().get(offset as usize) {
                // must be valid ascii offset
                let ascii = Ascii::from_u8(*byte).expect("no valid ascii offset");

                // current ascii should be at that offset
                assert_eq!(tok.current(), Some(ascii));
            } else {
                // offset should be len of bytes
                assert_eq!(offset as usize, text.len());

                // current ascii is none
                assert!(tok.current().is_none());
            }
            // ensure no ascii was between start and offset
            for index in start..offset as usize {
                assert!(Ascii::from_u8(*text.as_bytes().get(index).unwrap()).is_none());
            }
        }
    }

    #[test]
    fn test_seek_backwards() {
        let text = "éA🚀BöC中D";
        let mut tok = AsciiIterator::new(text);
        let mut offset = tok
            .seek(std::io::SeekFrom::End(0))
            .expect("no error should occur");

        for start in (0..=text.len()).rev() {
            offset = tok
                .seek(std::io::SeekFrom::Current(start as i64 - offset as i64))
                .expect("no error should occur");

            // if there was some ascii point found
            if let Some(byte) = text.as_bytes().get(offset as usize) {
                // must be valid ascii offset
                let ascii = Ascii::from_u8(*byte).expect("no valid ascii offset");

                // current ascii should be at that offset
                assert_eq!(tok.current(), Some(ascii));
            } else {
                // offset should be len of bytes
                assert_eq!(offset as usize, text.len());

                // current ascii is none
                assert!(tok.current().is_none());
            }
            // ensure no ascii was between start and offset
            for index in start..offset as usize {
                assert!(Ascii::from_u8(*text.as_bytes().get(index).unwrap()).is_none());
            }
        }
    }
}
