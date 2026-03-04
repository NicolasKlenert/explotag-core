use crate::database::parser::Span;

use super::Ascii;

// TODO: while/until should not only return &str, but also span!? --> we can save them in parallel
// TODO: when using next_* methods, we usually know exactly how many bytes, so we can create span from offset() function!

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
     * Returns the next valid starting byte. Values are returnable from the peek_* methods.
     */
    pub fn offset(&self) -> usize {
        self.head
    }

    fn advance(&mut self) {
        self.head += 1;
        while self
            .bytes
            .get(self.head)
            .is_some_and(|byte| !Self::start_byte(*byte))
        {
            self.head += 1;
        }
    }

    /**
     * Advances to the next valid ascii value. The returned value might not coincide with the peek_ascii method.
     */
    pub fn next_ascii(&mut self) -> Option<Ascii> {
        loop {
            let byte = *self.bytes.get(self.head)?;
            self.head += 1;
            if let Some(value) = Ascii::from_u8(byte) {
                return Some(value);
            }
        }
    }

    /**
     * Advances to the next valid start byte. This coincides with the peek_* methods.
     */
    pub fn next_start_byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.head)?;
        self.advance();
        Some(byte)
    }

    /**
     * Advances to the next char. This function should usally not be needed.
     *
     * Performance: As we peek up to the 4 next bytes, this iteration is kinda slow.
     */
    pub fn next_char(&mut self) -> Option<char> {
        if self.head >= self.bytes.len() {
            return None;
        }
        // SAFETY: head is always on a starting byte. End point must be correct.
        let char = unsafe {
            str::from_utf8_unchecked(&self.bytes[self.head..])
                .chars()
                .next()
        };
        self.advance();
        char
    }

    /**
     * Returns the next starting byte value, but does not advance.
     * If the next value is not a valid ascii value, we return Ascii::Substitute
     */
    pub fn peek_ascii(&self) -> Option<Ascii> {
        self.bytes
            .get(self.head)
            .map(|b| Ascii::from_u8(*b).unwrap_or(Ascii::Substitute))
    }

    /**
     * Returns the next starting byte value, but does not advance.
     */
    pub fn peek_start_byte(&self) -> Option<u8> {
        // Invariant holds: head is always on starting byte
        self.bytes.get(self.head).copied()
    }

    /**
     * Returns the nth starting byte value, but does not advance.
     */
    pub fn peek_nth_start_byte(&self, mut count: usize) -> Option<u8> {
        let mut index = self.head;
        while count > 0 {
            index += 1;
            if Self::start_byte(*self.bytes.get(index)?) {
                count -= 1;
            }
        }
        Some(self.bytes[index])
    }

    /**
     * Returns the next char, but does not advance.
     *
     */
    pub fn peek_char(&self) -> Option<char> {
        if self.head >= self.bytes.len() {
            return None;
        }
        // SAFETY: head is always at a starting byte or none
        unsafe {
            str::from_utf8_unchecked(&self.bytes[self.head..])
                .chars()
                .next()
        }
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
    unsafe fn slice(&self, tail: usize) -> (&'a str, Span) {
        // Safety: We only get valid str, self.head is always a valid starting point and tail must be valid by contract.
        unsafe {
            (
                std::str::from_utf8_unchecked(&self.bytes[tail..self.head]),
                Span::new(tail, self.head),
            )
        }
    }

    /**
     * Move forward as long as the function returns true. Return everything consumed.
     */
    pub fn while_ascii_fn<F>(&mut self, func: F) -> (&'a str, Span)
    where
        F: Fn(Ascii) -> bool,
    {
        let tail = self.head;
        while let Some(b) = self.peek_start_byte()
            && Ascii::from_u8(b).is_some_and(&func)
        {
            self.next_start_byte();
        }
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    /**
     * Move forward until the function returns true. Return everything consumed until then.
     */
    pub fn until_ascii_fn<F>(&mut self, func: F) -> (&'a str, Span)
    where
        F: Fn(Ascii) -> bool,
    {
        let tail = self.head;
        while let Some(b) = self.peek_start_byte()
            && Ascii::from_u8(b).is_none_or(|ascii| !func(ascii))
        {
            self.next_start_byte();
        }
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    /**
     * Move forward until the given ascii is found and return everything consumed to this point.
     */
    pub fn until_ascii(&mut self, c: Ascii) -> (&'a str, Span) {
        self.until_ascii_fn(|a| a == c)
    }

    pub fn until_ascii_alphanumeric(&mut self) -> (&'a str, Span) {
        self.until_ascii_fn(|a| a.is_alphanumeric())
    }

    pub fn while_ascii_numeric(&mut self) -> (&'a str, Span) {
        self.while_ascii_fn(|a| a.is_numeric())
    }

    pub fn until_ascii_whitespace(&mut self) -> (&'a str, Span) {
        self.until_ascii_fn(|a| a.is_whitespace())
    }

    pub fn until_ascii_in<const N: usize>(&mut self, chars: &[Ascii; N]) -> (&'a str, Span) {
        self.until_ascii_fn(|a| chars.contains(&a))
    }

    pub fn until_byte_fn<F>(&mut self, func: F) -> (&'a str, Span)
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
    pub fn until_char_fn<F>(&mut self, func: F) -> (&'a str, Span)
    where
        F: Fn(char) -> bool,
    {
        let tail = self.head;
        // SAFETY:
        let mut iter = unsafe { str::from_utf8_unchecked(&self.bytes[self.head..]).char_indices() };
        let max = loop {
            let Some((index, ch)) = iter.next() else {
                break self.bytes[self.head..].len();
            };
            if func(ch) {
                break index;
            }
        };
        self.head += max;
        // SAFETY: tail was at some point self.head which is a valid starting point
        unsafe { self.slice(tail) }
    }

    /**
     * Move forward until the given char is found and return everything consumed to this point.
     */
    pub fn until_char(&mut self, c: char) -> (&'a str, Span) {
        self.until_char_fn(|ch| c == ch)
    }

    pub fn until_whitespace(&mut self) -> (&'a str, Span) {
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
            .is_some_and(|byte| !Self::start_byte(*byte))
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
        tokenizer::{AsciiIterator, AsciiTokenizer, StartByteIterator},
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
        let texts = [
            // empty string
            "",
            // stop at match
            "abc123def",
            // match immediatly
            "1abc",
            // no match
            "abcdef",
            // unicode included
            "ab🚀cd3ef",
        ];

        let expected = ["", "abc", "", "abcdef", "ab🚀cd"];
        let next_ascii = [
            None,
            Some(Ascii::Digit1),
            Some(Ascii::Digit1),
            None,
            Some(Ascii::Digit3),
        ];

        // until ascii
        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.until_ascii_fn(|c| c.is_digit()).0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_ascii(), next_ascii[i]);
        }

        // while ascii
        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.while_ascii_fn(|c| !c.is_digit()).0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_ascii(), next_ascii[i]);
        }
    }

    #[test]
    fn test_until_ascii_alphanumeric() {
        let texts = ["123abc", "abc123", "🚀abc123", "abc🚀123", "123🚀abc", ""];
        let expected = ["", "", "🚀", "", "", ""];
        let next_ascii = [
            Some(Ascii::Digit1),
            Some(Ascii::SmallA),
            Some(Ascii::SmallA),
            Some(Ascii::SmallA),
            Some(Ascii::Digit1),
            None,
        ];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.until_ascii_alphanumeric().0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_ascii(), next_ascii[i]);
        }
    }

    #[test]
    fn test_while_ascii_numeric() {
        let texts = [
            "123abc",
            "abc123",
            "🚀123abc",
            "123.45",
            "123_45",
            "123:45",
            "",
        ];
        let expected = ["123", "", "", "123.45", "123_45", "123:45", ""];
        let next_ascii = [
            Some(Ascii::SmallA),
            Some(Ascii::SmallA),
            Some(Ascii::Substitute),
            None,
            None,
            None,
            None,
        ];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.while_ascii_numeric().0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_ascii(), next_ascii[i]);
        }
    }

    #[test]
    fn test_until_ascii_whitespace() {
        let texts = [
            "hello world",
            "hello\tworld",
            "hello\nworld",
            "hello\r\nworld",
            "🚀hello world",
            "hello🚀 world",
            "",
        ];
        let expected = ["hello", "hello", "hello", "hello", "🚀hello", "hello🚀", ""];
        let next_ascii = [
            Some(Ascii::Space),
            Some(Ascii::CharacterTabulation),
            Some(Ascii::LineFeed),
            Some(Ascii::CarriageReturn),
            Some(Ascii::Space),
            Some(Ascii::Space),
            None,
        ];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.until_ascii_whitespace().0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_ascii(), next_ascii[i]);
        }
    }

    #[test]
    fn test_until_ascii_in() {
        let texts = [
            "hello;world",
            "hello,world",
            "hello:world",
            "hello!world",
            "🚀hello;world",
            "hello🚀;world",
            "",
        ];
        let expected = [
            "hello",
            "hello",
            "hello",
            "hello!world",
            "🚀hello",
            "hello🚀",
            "",
        ];
        let next_ascii = [
            Some(Ascii::Semicolon),
            Some(Ascii::Comma),
            Some(Ascii::Colon),
            None,
            Some(Ascii::Semicolon),
            Some(Ascii::Semicolon),
            None,
        ];
        let chars = [Ascii::Semicolon, Ascii::Comma, Ascii::Colon];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.until_ascii_in(&chars).0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_ascii(), next_ascii[i]);
        }
    }

    #[test]
    fn test_until_byte_fn() {
        let texts = ["hello\x00world", "🚀hello\x00world", "hello🚀\x00world", ""];
        let expected = ["hello", "🚀hello", "hello🚀", ""];
        let next_byte = [Some(0u8), Some(0u8), Some(0u8), None];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.until_byte_fn(|b| b == 0).0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_start_byte(), next_byte[i]);
        }
    }

    #[test]
    fn test_until_char_fn() {
        let texts = [
            "hello world",
            "hello🚀world",
            "hello世界world",
            "🚀hello🚀world",
            "hello🚀世界world",
            "",
        ];
        let expected = ["hello world", "hello", "hello", "", "hello", ""];
        let next_char = [None, Some('🚀'), Some('世'), Some('🚀'), Some('🚀'), None];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.until_char_fn(|c| !c.is_ascii()).0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_char(), next_char[i]);
        }
    }

    #[test]
    fn test_until_char() {
        let texts = [
            "hello world",
            "hello🚀world",
            "🚀hello🚀world",
            "hello world🚀",
            "",
        ];
        let expected = ["hello world", "hello", "", "hello world", ""];
        let next_char = [None, Some('🚀'), Some('🚀'), Some('🚀'), None];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.until_char('🚀').0;
            assert_eq!(consumed, expected[i]);
            assert_eq!(tok.peek_char(), next_char[i]);
        }
    }

    #[test]
    fn test_until_whitespace() {
        let texts = [
            "hello world",
            "hello\tworld",
            "hello\nworld",
            "hello\r\nworld",
            "🚀hello world",
            "hello🚀 world",
            "",
        ];
        let expected = ["hello", "hello", "hello", "hello", "🚀hello", "hello🚀", ""];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let consumed = tok.until_whitespace().0;
            assert_eq!(consumed, expected[i]);
        }
    }

    #[test]
    fn test_while_whitespace() {
        let texts = [
            "   hello",
            "\thello",
            "\nhello",
            "\r\nhello",
            "🚀   hello",
            "   🚀hello",
            "",
            "   ",
        ];
        let expected = ["   ", "\t", "\n", "\r\n", "", "   ", "", "   "];

        for i in 0..texts.len() {
            let mut tok = AsciiTokenizer::new(texts[i]);
            let start_offset = tok.offset();
            tok.while_whitespace();
            let consumed = &texts[i][start_offset..tok.offset()];
            assert_eq!(consumed, expected[i]);
        }
    }

    #[test]
    fn test_next_and_peek_ascii() {
        let text = "Hello🚀World";
        let mut tok = AsciiTokenizer::new(text);

        assert_eq!(tok.peek_ascii(), Some(Ascii::CapitalH));
        assert_eq!(tok.next_ascii(), Some(Ascii::CapitalH));
        assert_eq!(tok.peek_ascii(), Some(Ascii::SmallE));
        assert_eq!(tok.next_ascii(), Some(Ascii::SmallE));
        assert_eq!(tok.peek_ascii(), Some(Ascii::SmallL));
        assert_eq!(tok.next_ascii(), Some(Ascii::SmallL));
        assert_eq!(tok.peek_ascii(), Some(Ascii::SmallL));
        assert_eq!(tok.next_ascii(), Some(Ascii::SmallL));
        assert_eq!(tok.peek_ascii(), Some(Ascii::SmallO));
        assert_eq!(tok.next_ascii(), Some(Ascii::SmallO));
        assert_eq!(tok.peek_ascii(), Some(Ascii::Substitute));
        assert_eq!(tok.next_ascii(), Some(Ascii::CapitalW));
        assert_eq!(tok.peek_ascii(), Some(Ascii::SmallO));
        assert_eq!(tok.next_ascii(), Some(Ascii::SmallO));
        assert_eq!(tok.peek_ascii(), Some(Ascii::SmallR));
        assert_eq!(tok.next_ascii(), Some(Ascii::SmallR));
        assert_eq!(tok.peek_ascii(), Some(Ascii::SmallL));
        assert_eq!(tok.next_ascii(), Some(Ascii::SmallL));
        assert_eq!(tok.peek_ascii(), Some(Ascii::SmallD));
        assert_eq!(tok.next_ascii(), Some(Ascii::SmallD));
        assert_eq!(tok.peek_ascii(), None);
        assert_eq!(tok.next_ascii(), None);
    }

    #[test]
    fn test_next_and_peek_start_byte() {
        let text = "Hello🚀World";
        let mut tok = AsciiTokenizer::new(text);
        assert_eq!(tok.peek_start_byte(), Some(b'H'));
        assert_eq!(tok.next_start_byte(), Some(b'H'));
        assert_eq!(tok.peek_start_byte(), Some(b'e'));
        assert_eq!(tok.next_start_byte(), Some(b'e'));
        assert_eq!(tok.peek_start_byte(), Some(b'l'));
        assert_eq!(tok.next_start_byte(), Some(b'l'));
        assert_eq!(tok.peek_start_byte(), Some(b'l'));
        assert_eq!(tok.next_start_byte(), Some(b'l'));
        assert_eq!(tok.peek_start_byte(), Some(b'o'));
        assert_eq!(tok.next_start_byte(), Some(b'o'));
        assert_eq!(tok.peek_start_byte(), Some(240u8)); // first byte of 🚀
        assert_eq!(tok.next_start_byte(), Some(240u8)); // first byte of 🚀
        assert_eq!(tok.peek_start_byte(), Some(b'W'));
        assert_eq!(tok.next_start_byte(), Some(b'W'));
        assert_eq!(tok.peek_start_byte(), Some(b'o'));
        assert_eq!(tok.next_start_byte(), Some(b'o'));
        assert_eq!(tok.peek_start_byte(), Some(b'r'));
        assert_eq!(tok.next_start_byte(), Some(b'r'));
        assert_eq!(tok.peek_start_byte(), Some(b'l'));
        assert_eq!(tok.next_start_byte(), Some(b'l'));
        assert_eq!(tok.peek_start_byte(), Some(b'd'));
        assert_eq!(tok.next_start_byte(), Some(b'd'));
        assert_eq!(tok.peek_start_byte(), None);
        assert_eq!(tok.next_start_byte(), None);
    }

    #[test]
    fn test_next_and_peek_char() {
        let text = "Hello🚀World";
        let mut tok = AsciiTokenizer::new(text);

        assert_eq!(tok.peek_char(), Some('H'));
        assert_eq!(tok.next_char(), Some('H'));
        assert_eq!(tok.peek_char(), Some('e'));
        assert_eq!(tok.next_char(), Some('e'));
        assert_eq!(tok.peek_char(), Some('l'));
        assert_eq!(tok.next_char(), Some('l'));
        assert_eq!(tok.peek_char(), Some('l'));
        assert_eq!(tok.next_char(), Some('l'));
        assert_eq!(tok.peek_char(), Some('o'));
        assert_eq!(tok.next_char(), Some('o'));
        assert_eq!(tok.peek_char(), Some('🚀'));
        assert_eq!(tok.next_char(), Some('🚀'));
        assert_eq!(tok.peek_char(), Some('W'));
        assert_eq!(tok.next_char(), Some('W'));
        assert_eq!(tok.peek_char(), Some('o'));
        assert_eq!(tok.next_char(), Some('o'));
        assert_eq!(tok.peek_char(), Some('r'));
        assert_eq!(tok.next_char(), Some('r'));
        assert_eq!(tok.peek_char(), Some('l'));
        assert_eq!(tok.next_char(), Some('l'));
        assert_eq!(tok.peek_char(), Some('d'));
        assert_eq!(tok.next_char(), Some('d'));
        assert_eq!(tok.peek_char(), None);
        assert_eq!(tok.next_char(), None);
    }

    #[test]
    fn test_peek_nth_start_byte() {
        let text = "Hello🚀World";
        let tok = AsciiTokenizer::new(text);

        assert_eq!(tok.peek_nth_start_byte(0), Some(b'H'));
        assert_eq!(tok.peek_nth_start_byte(1), Some(b'e'));
        assert_eq!(tok.peek_nth_start_byte(2), Some(b'l'));
        assert_eq!(tok.peek_nth_start_byte(3), Some(b'l'));
        assert_eq!(tok.peek_nth_start_byte(4), Some(b'o'));
        assert_eq!(tok.peek_nth_start_byte(5), Some(240u8)); // first byte of 🚀
        assert_eq!(tok.peek_nth_start_byte(6), Some(b'W'));
        assert_eq!(tok.peek_nth_start_byte(7), Some(b'o'));
        assert_eq!(tok.peek_nth_start_byte(8), Some(b'r'));
        assert_eq!(tok.peek_nth_start_byte(9), Some(b'l'));
        assert_eq!(tok.peek_nth_start_byte(10), Some(b'd'));
        assert_eq!(tok.peek_nth_start_byte(11), None);
    }

    #[test]
    fn test_head_and_offset() {
        let text = "Hello🚀World";
        let mut tok = AsciiTokenizer::new(text);

        assert_eq!(tok.offset(), 0);
        tok.next_ascii();
        assert_eq!(tok.offset(), 1);
        tok.next_ascii();
        assert_eq!(tok.offset(), 2);
        tok.next_start_byte();
        assert_eq!(tok.offset(), 3);
        tok.next_start_byte();
        assert_eq!(tok.offset(), 4);
        tok.next_ascii();
        assert_eq!(tok.offset(), 5); // end of 'o', start of 🚀
        tok.next_ascii();
        assert_eq!(tok.offset(), 10); // 🚀 has 4 bytes, 'W' consumed, looking at 'o'
    }

    #[test]
    fn test_len_and_is_empty() {
        let text = "Hello🚀World";
        let tok = AsciiTokenizer::new(text);

        assert_eq!(tok.len(), text.len());
        assert!(!tok.is_empty());

        let empty = AsciiTokenizer::new("");
        assert_eq!(empty.len(), 0);
        assert!(empty.is_empty());
    }

    #[test]
    fn test_eof_and_sof() {
        let text = "Hello";
        let mut tok = AsciiTokenizer::new(text);

        assert!(tok.sof());
        assert!(!tok.eof());

        tok.next_ascii();
        assert!(!tok.sof());
        assert!(!tok.eof());

        tok.next_ascii();
        tok.next_ascii();
        tok.next_ascii();
        tok.next_ascii();
        assert!(!tok.sof());
        assert!(tok.eof());
    }

    #[test]
    fn test_ascii_iterator_peek() {
        let text = "Hello🚀World";
        let mut it = AsciiIterator::new(text);
        let mut tok = AsciiTokenizer::new(text);

        while tok.peek_ascii().is_some() {
            assert_eq!(it.peek(), tok.peek_ascii());
            assert_eq!(it.next(), tok.next_ascii());
        }
    }

    #[test]
    fn test_ascii_iterator_seek() {
        let text = "éA🚀BöC中D";
        let mut it = AsciiIterator::new(text);

        // Test seeking from start
        let offset = it
            .seek(std::io::SeekFrom::Start(0))
            .expect("no error should occur");
        assert_eq!(offset, text.find("A").unwrap() as u64); // First ASCII char is 'A' at offset 2
        assert_eq!(it.peek(), Some(Ascii::CapitalA));

        let offset = it
            .seek(std::io::SeekFrom::Start(3))
            .expect("no error should occur");
        assert_eq!(offset, text.find("B").unwrap() as u64); // Next ASCII char is 'B' at offset 6
        assert_eq!(it.peek(), Some(Ascii::CapitalB));

        // Test seeking from current
        let offset = it.stream_position().expect("no error should occur");
        assert_eq!(offset, text.find("B").unwrap() as u64);
        assert_eq!(it.peek(), Some(Ascii::CapitalB));

        // Test seeking from end
        let offset = it
            .seek(std::io::SeekFrom::End(-1))
            .expect("no error should occur");
        assert_eq!(offset, text.find("D").unwrap() as u64); // Last ASCII char is 'D'
        assert_eq!(it.peek(), Some(Ascii::CapitalD));

        // Test seeking to end
        let offset = it
            .seek(std::io::SeekFrom::End(0))
            .expect("no error should occur");
        assert_eq!(offset, text.len() as u64);
        assert!(it.peek().is_none());
    }

    #[test]
    fn test_start_byte_iterator() {
        let text = "Hello🚀World";
        let mut it = StartByteIterator::new(text);
        let mut tok = AsciiTokenizer::new(text);

        while tok.peek_ascii().is_some() {
            assert_eq!(it.peek(), tok.peek_start_byte());
            assert_eq!(it.next(), tok.next_start_byte());
        }
    }

    #[test]
    fn test_start_byte_iterator_seek() {
        let text = "éA🚀BöC中D";
        let mut it = StartByteIterator::new(text);

        // Test seeking from start
        let offset = it
            .seek(std::io::SeekFrom::Start(0))
            .expect("no error should occur");
        assert_eq!(offset, 0); // First start byte 'é' is at offset 0
        assert_eq!(it.peek(), Some(0xc3)); // First byte of 'é'

        let offset = it
            .seek(std::io::SeekFrom::Start(3))
            .expect("no error should occur");
        assert_eq!(offset, text.find("🚀").unwrap() as u64); // Next start byte '🚀' is at offset 3
        assert_eq!(it.peek(), Some(0xf0)); // First byte of 🚀

        // Test seeking from current
        let offset = it.stream_position().expect("no error should occur");
        assert_eq!(offset, text.find("🚀").unwrap() as u64);
        assert_eq!(it.peek(), Some(0xf0));

        // Test seeking from end
        let offset = it
            .seek(std::io::SeekFrom::End(-1))
            .expect("no error should occur");
        assert_eq!(offset, text.find("D").unwrap() as u64); // Last start byte is 'D'
        assert_eq!(it.peek(), Some(b'D'));

        // Test seeking to end
        let offset = it
            .seek(std::io::SeekFrom::End(0))
            .expect("no error should occur");
        assert_eq!(offset, text.len() as u64);
        assert!(it.peek().is_none());
    }

    #[test]
    fn test_span_return_values() {
        let text = "Hello🚀 123";
        let mut tok = AsciiTokenizer::new(text);

        // Test until_ascii_whitespace returns correct span
        let (content, span) = tok.until_ascii_whitespace();
        assert_eq!(content, "Hello🚀");
        assert_eq!(span.start, 0);
        assert_eq!(span.end, "Hello🚀".len());

        // consume whitespace
        assert!(tok.next_ascii().is_some_and(|a| a.is_whitespace()));
        let start = tok.offset();

        // Test while_ascii_numeric returns correct span
        let (content, span) = tok.while_ascii_numeric();
        assert_eq!(content, "123");
        assert_eq!(span.start, start);
        assert_eq!(span.end, text.len());
    }
}
