use std::io::Seek;

use crate::database::parser::{Span, lexer::as_ident};

use super::{Ascii, reader::AsciiReader};
use smartstring::{LazyCompact, SmartString};

/**
 * Struct basically allows to iterator over chars of a string and then later on to return a reference to the substring seeked until last read.
 */
pub struct AsciiSeeker<'a> {
    reader: AsciiReader<'a>,
    tail: usize,
}

impl<'a> AsciiSeeker<'a> {
    pub fn new(text: &'a str) -> AsciiSeeker<'a> {
        Self {
            reader: AsciiReader::new(text),
            tail: 0,
        }
    }

    /**
     * Start from the next valid Ascii after or at start offset.
     */
    pub fn start_from(text: &'a str, start: usize) -> AsciiSeeker<'a> {
        let mut reader = AsciiReader::new(text);
        reader.seek(std::io::SeekFrom::Start(start as u64));
        let tail = reader.head();
        Self { reader, tail }
    }

    pub fn head(&self) -> usize {
        self.reader.head()
    }

    /**
     * Advance.
     */
    pub fn next(&mut self) -> Option<Ascii> {
        self.reader.next_ascii()
    }

    pub fn current(&self) -> Option<Ascii> {
        self.reader.current_ascii()
    }

    /**
     * Update tail without advancing.
     */
    pub fn discard_tail(&mut self) {
        self.tail = self.reader.head();
    }

    /**
     * Advance and update tail.
     */
    pub fn discard(&mut self) {
        self.next();
        self.tail = self.reader.head();
    }

    /**
     * Collect without current char. Update tail.
     */
    pub fn collect(&mut self) -> Span {
        let index = self.tail;
        self.tail = self.reader.head();
        Span::new(index, self.tail)
    }

    /**
     * Like collect, but returns the string instead of the range.
     */
    pub fn consume(&mut self) -> &'a str {
        let index = self.tail;
        self.tail = self.reader.head();
        // tail is always given by offset
        self.reader.slice(index).unwrap()
    }

    /**
     * Get the string from the chars in the range of the collect() method, without advancing tail.
     */
    pub fn str(&self) -> &'a str {
        self.reader.slice(self.tail).unwrap()
    }

    /**
     * Returns the span given by collect, without updating the tail.
     */
    pub fn span(&self) -> Span {
        Span::new(self.tail, self.reader.head())
    }

    /**
     * Get the string from the chars in the range of the collect() method, without advancing tail.
     *
     * Safety: Given span must be valid start and end point for utf8. This is not checked.
     * AsciiSeeker always returns a valid span for this method.
     * The method str() should be considered as an alternative.
     */
    pub fn str_of(&self, span: Span) -> &'a str {
        unsafe { self.reader.slice_of_unchecked(span) }
    }

    /**
     * Get an identifier from the chars in the range of the collect() method, without advancing tail.
     */
    pub fn ident(&self) -> SmartString<LazyCompact> {
        as_ident(self.reader.slice(self.tail).unwrap())
    }

    /**
     * Advances the seeker until either the end of the text is reached or the given ascii is found.
     */
    pub fn advance_until(&mut self, ascii: Ascii) {
        while self.next().is_some_and(|a| a != ascii) {}
    }

    /**
     * Advances the seeker until either the end of the text is reached or one of the given ascii is found.
     */
    pub fn advance_until_either(&mut self, a: Ascii, b: Ascii) {
        while self.next().is_some_and(|x| x != a && x != b) {}
    }

    /**
     * Advances until end of text or the given ascii is reached and consumes.
     */
    pub fn consume_until(&mut self, ascii: Ascii) -> &'a str {
        self.advance_until(ascii);
        self.consume()
    }

    /**
     * Advances to end of text or the given ascii is reached and consumes. The searched-for ascii is included.
     */
    pub fn consume_to(&mut self, ascii: Ascii) -> &'a str {
        self.advance_until(ascii);
        self.next();
        self.consume()
    }

    /**
     * Advances until end of text or the given ascii is reached and collects.
     */
    pub fn collect_until(&mut self, ascii: Ascii) -> Span {
        self.advance_until(ascii);
        self.collect()
    }

    /**
     * Advances to end of text or the given ascii is reached and collects. The searched-for ascii is included.
     */
    pub fn collect_to(&mut self, ascii: Ascii) -> Span {
        self.advance_until(ascii);
        self.next();
        self.collect()
    }

    /**
     * Returns true if the end was reached.
     */
    pub fn eof(&self) -> bool {
        self.reader.eof()
    }
}

impl<'a> std::io::Seek for AsciiSeeker<'a> {
    /**
     * Seeking is done in bytes and clamped to the next starting byte of utf8. Panic might occur when seeking backwards.
     */
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.reader.seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_seeker() {
        let input = "test seeker";
        let mut seeker = AsciiSeeker::new(input);
        assert_eq!(seeker.current(), Some(Ascii::SmallT));
        assert_eq!(seeker.next(), Some(Ascii::SmallE));
        assert_eq!(seeker.next(), Some(Ascii::SmallS));
        assert_eq!(seeker.next(), Some(Ascii::SmallT));
        assert_eq!(seeker.next(), Some(Ascii::Space));
        let token1 = seeker.consume();
        assert_eq!(token1, "test");
        assert_eq!(seeker.next(), Some(Ascii::SmallS));
        let token2 = seeker.consume();
        assert_eq!(token2, " ");
        assert_eq!(seeker.next(), Some(Ascii::SmallE));
        assert_eq!(seeker.next(), Some(Ascii::SmallE));
        assert_eq!(seeker.next(), Some(Ascii::SmallK));
        assert_eq!(seeker.next(), Some(Ascii::SmallE));
        assert_eq!(seeker.next(), Some(Ascii::SmallR));
        assert_eq!(seeker.next(), None);
        let token3 = seeker.consume();
        assert_eq!(token3, "seeker");
    }

    #[test]
    fn test_seeker_advance_until() {
        let input = "test seeker";
        let mut seeker = AsciiSeeker::new(input);
        assert_eq!(seeker.consume_to(Ascii::SmallE), "t");
        assert_eq!(seeker.consume_to(Ascii::SmallE), "est s");
        assert_eq!(seeker.consume_to(Ascii::SmallE), "e");
        assert_eq!(seeker.consume_to(Ascii::SmallE), "ek");
        assert_eq!(seeker.consume_to(Ascii::SmallE), "er");
        assert!(seeker.eof());
    }
}
