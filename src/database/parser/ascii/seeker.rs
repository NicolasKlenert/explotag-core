use super::{reader::AsciiReader, Ascii};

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

    pub fn next(&mut self) -> Option<Ascii> {
        self.reader.next_ascii()
    }

    pub fn current(&self) -> Option<Ascii> {
        self.reader.current_ascii()
    }

    pub fn consume(&mut self) -> &'a str {
        let index = self.tail;
        self.tail = self.reader.offset();
        // tail is always given by offset
        self.reader.slice(index).unwrap()
    }

    pub fn discard(&mut self) {
        self.next();
        self.tail = self.reader.offset();
    }

    /**
     * discards the next char, if it is equal to the one given. Otherwise it does nothing.
     */
    pub fn discard_if(&mut self, c: Ascii) -> bool {
        if Some(c) == self.current() {
            self.discard();
            return true;
        }
        false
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
