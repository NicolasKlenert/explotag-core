use crate::database::parser::{lexer::as_ident, Span};

use super::{reader::AsciiReader, Ascii};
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
     * Advance.
     */
    pub fn next(&mut self) -> Option<Ascii> {
        self.reader.next_ascii()
    }

    pub fn current(&self) -> Option<Ascii> {
        self.reader.current_ascii()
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
     * Get a identifier from the chars in the range of the collect() method, without advancing tail.
     */
    pub fn ident(&self) -> SmartString<LazyCompact> {
        as_ident(self.reader.slice(self.tail).unwrap())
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
}
