use super::Ascii;

// TODO: next is basically advance and return "current"
// TODO: peek is what next would return the next time
// TODO: there should be no "current"
// TODO: until/while return the next element to the "last" of the condition, but not the "current"
// TODO: we assume the "current" to be already consumed!
// TODO: such, our usize can be 0 --> our head would be the "next" byte (which we still have to check if it's valid)

/**
 * Reader which only start/stops at valid utf8 starting bytes or the start and end of the string.
 * It also returns always a valid ascii and each invalid underlying utf8 byte is shown as the ascii substitute.
 * Such one can read valid utf8 and parse it when ascii characters are the only relevant token start- and endpoints.
 */
pub struct AsciiTokenizer<'a> {
    bytes: &'a [u8],
    /// Head is always the next starting byte. This is an invariant which must hold.
    head: usize,
}

impl<'a> AsciiTokenizer<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            head: 0,
        }
    }

    /**
     * Returns the next offset for which the underyling value is ascii
     */
    fn offset_ascii(&self) -> usize {
        let mut index = self.head;
        while self
            .bytes
            .get(index)
            .is_some_and(|byte| Ascii::from_u8(*byte).is_none())
        {
            index += 1;
        }
        index
    }

    /**
     * Returns the next offset for which the underlying byte is a starting utf8 byte.
     */
    fn offset_start_byte(&self) -> usize {
        let mut index = self.head;
        while self
            .bytes
            .get(index)
            .is_some_and(|byte| Self::start_byte(*byte))
        {
            index += 1;
        }
        index
    }

    pub fn next_ascii(&mut self) -> Option<Ascii> {
        loop {
            let byte = *self.bytes.get(self.head)?;
            self.head += 1;
            if let Some(value) = Ascii::from_u8(byte) {
                return Some(value);
            }
        }
    }

    pub fn next_start_byte(&mut self) -> Option<u8> {
        loop {
            let byte = *self.bytes.get(self.head)?;
            self.head += 1;
            if Self::start_byte(byte) {
                return Some(byte);
            }
        }
    }

    /**
     * Goes to next start byte and returns only some if the byte is also ascii
     */
    pub fn next_start_byte_is_ascii(&mut self) -> Option<Ascii> {
        self.next_start_byte().and_then(Ascii::from_u8)
    }

    /**
     * Advances to the next char. This function should usally not be needed.
     *
     * Performance: As we peek up to the 4 next bytes, this iteration is kinda slow.
     */
    pub fn next_char(&mut self) -> Option<char> {
        loop {
            let byte = *self.bytes.get(self.head)?;
            self.head += 1;
            if Self::start_byte(byte) {
                // SAFETY: checked if start is a starting byte. End point must be correct.
                return unsafe {
                    str::from_utf8_unchecked(&self.bytes[(self.head - 1)..])
                        .chars()
                        .next()
                };
            }
        }
    }

    /**
     * Returns the next ascii value, but does not advance.
     */
    pub fn peek_ascii(&self) -> Option<Ascii> {
        self.bytes
            .get(self.offset_ascii())
            // SAFETY: offset_ascii already checked
            .map(|byte| unsafe { Ascii::from_u8_unchecked(*byte) })
    }

    /**
     * Returns the next starting byte value, but does not advance.
     */
    pub fn peek_start_byte(&self) -> Option<u8> {
        self.bytes.get(self.offset_start_byte()).copied()
    }

    /**
     * Returns the current char.
     *
     * The returned value starts at the last byte returned by one of the next methods.
     * So it will be None at the start and at the end of the iterator.
     */
    pub fn peek_char(&self) -> Option<char> {
        // SAFETY: head is always at a starting byte or none
        let offset = self.offset_start_byte();
        self.bytes.get(offset)?;
        unsafe {
            str::from_utf8_unchecked(&self.bytes[offset..])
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
     * Move forward as long as the function returns true. Return everything consumed.
     */
    pub fn while_ascii_fn<F>(&mut self, func: F) -> &'a str
    where
        F: Fn(Ascii) -> bool,
    {
        let tail = self.head;
        while self.peek_ascii().is_some_and(&func) {
            self.next_ascii();
        }
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    /**
     * Move forward until the function returns true. Return everything consumed until then.
     */
    pub fn until_ascii_fn<F>(&mut self, func: F) -> &'a str
    where
        F: Fn(Ascii) -> bool,
    {
        let tail = self.head;
        while self.peek_ascii().is_some_and(|ascii| !func(ascii)) {
            self.next_ascii();
        }
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    /**
     * Move forward until the given ascii is found and return everything consumed to this point.
     */
    pub fn until_ascii(&mut self, c: Ascii) -> &'a str {
        self.until_ascii_fn(|a| a == c)
    }

    pub fn until_ascii_alphanumeric(&mut self) -> &'a str {
        self.until_ascii_fn(|a| a.is_alphanumeric())
    }

    pub fn while_ascii_numeric(&mut self) -> &'a str {
        self.while_ascii_fn(|a| a.is_numeric())
    }

    pub fn until_ascii_whitespace(&mut self) -> &'a str {
        self.until_ascii_fn(|a| a.is_whitespace())
    }

    pub fn until_ascii_in<const N: usize>(&mut self, chars: &[Ascii; N]) -> &'a str {
        self.until_ascii_fn(|a| !chars.contains(&a))
    }

    pub fn until_byte_fn<F>(&mut self, func: F) -> &'a str
    where
        F: Fn(u8) -> bool,
    {
        let tail = self.head;
        while self.peek_start_byte().is_some_and(|ascii| !func(ascii)) {
            self.next_start_byte();
        }
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    /**
     * Move forward until the given char is found and return everything consumed to this point.
     */
    pub fn until_char_fn<F>(&mut self, func: F) -> &'a str
    where
        F: Fn(char) -> bool,
    {
        let tail = self.head;
        // SAFETY:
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

    /**
     * Move forward until the given char is found and return everything consumed to this point.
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

    pub fn while_whitespace(&mut self) {
        self.until_char_fn(|c| !c.is_whitespace());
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
    pub fn new(text: &'a str) -> Self {
        let mut tok = AsciiTokenizer::new(text);
        tok.clamp_to_next_ascii(0);
        Self { inner: tok }
    }

    pub fn peek(&self) -> Option<Ascii> {
        self.inner.peek_ascii()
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
     * Seeking is done in bytes and clamped to the next ascii. Panic might occur when seeking backwards.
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
    pub fn new(text: &'a str) -> Self {
        Self {
            inner: AsciiTokenizer::new(text),
        }
    }

    pub fn peek(&self) -> Option<u8> {
        self.inner.peek_start_byte()
    }
}

impl<'a> Iterator for StartByteIterator<'a> {
    type Item = u8;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next_start_byte()
    }
}

impl<'a> std::io::Seek for StartByteIterator<'a> {
    /**
     * Seeking is done in bytes and clamped to the next start byte. Panic might occur when seeking backwards.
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

    use crate::database::parser::ascii::{
        Ascii,
        tokenizer::{AsciiIterator, AsciiTokenizer},
    };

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
                assert_eq!(tok.peek(), Some(ascii));
            } else {
                // offset should be len of bytes
                assert_eq!(offset as usize, text.len());

                // current ascii is none
                assert!(tok.peek().is_none());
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

                // next ascii should be at that offset
                assert_eq!(tok.peek(), Some(ascii));
            } else {
                // offset should be len of bytes
                assert_eq!(offset as usize, text.len());

                // next ascii is none
                assert!(tok.peek().is_none());
            }
            // ensure no ascii was between start and offset
            for index in start..offset as usize {
                assert!(Ascii::from_u8(*text.as_bytes().get(index).unwrap()).is_none());
            }
        }
    }

    #[test]
    fn test_until_ascii() {
        // stop at match
        let text = "abc123def";
        let mut tok = AsciiTokenizer::new(text);
        let consumed = tok.until_ascii_fn(|c| c.is_digit());

        assert_eq!(consumed, "abc");
        assert_eq!(tok.peek_ascii(), Some(Ascii::Digit1));
    }
}
