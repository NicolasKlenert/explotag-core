use std::str::CharIndices;

/**
 * Struct basically allows to iterator over chars of a string and then later on to return a reference to the substring seeked until last read.
 */
pub struct SubStringSeeker<'a> {
    text: &'a str,
    tail: usize,
    head: usize,
}

impl<'a> SubStringSeeker<'a> {
    pub fn new(text: &'a str) -> SubStringSeeker<'a> {
        Self {
            text,
            tail: 0,
            head: 0,
        }
    }

    pub fn seek(&mut self) -> Option<char> {
        let mut iter = self.text[self.head..].char_indices();
        if let Some((_, c)) = iter.next() {
            self.head += iter.offset();
            Some(c)
        } else {
            self.head = self.text.len();
            None
        }
    }

    pub fn peek(&mut self) -> Option<char> {
        self.text[self.head..].char_indices().next().map(|(_, c)| c)
    }

    pub fn consume(&mut self) -> &'a str {
        let index = self.tail;
        self.tail = self.head;
        &self.text[index..self.head]
    }

    pub fn discard(&mut self) {
        self.tail = self.head;
    }

    /**
     * discards the next char, if it is equal to the one given. Otherwise it does nothing.
     */
    pub fn discard_if(&mut self, c: char) -> bool {
        if Some(c) == self.peek() {
            self.seek();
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
        let mut seeker = SubStringSeeker::new(input);
        assert_eq!(seeker.seek(), Some('t'));
        assert_eq!(seeker.seek(), Some('e'));
        assert_eq!(seeker.seek(), Some('s'));
        assert_eq!(seeker.seek(), Some('t'));
        let token1 = seeker.consume();
        assert_eq!(token1, "test");
        assert_eq!(seeker.seek(), Some(' '));
        let token2 = seeker.consume();
        assert_eq!(token2, " ");
        assert_eq!(seeker.seek(), Some('s'));
        assert_eq!(seeker.seek(), Some('e'));
        assert_eq!(seeker.seek(), Some('e'));
        assert_eq!(seeker.seek(), Some('k'));
        assert_eq!(seeker.seek(), Some('e'));
        assert_eq!(seeker.seek(), Some('r'));
        assert_eq!(seeker.seek(), None);
        let token3 = seeker.consume();
        assert_eq!(token3, "seeker");
    }
}
