pub mod reader;
pub mod seeker;
pub mod tokenizer;

#[allow(dead_code)]
#[repr(u8)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ascii {
    Null = 0,                       // U+0000
    StartOfHeading = 1,             // U+0001
    StartOfText = 2,                // U+0002
    EndOfText = 3,                  // U+0003
    EndOfTransmission = 4,          // U+0004
    Enquiry = 5,                    // U+0005
    Acknowledge = 6,                // U+0006
    Bell = 7,                       // '\a' (U+0007)
    Backspace = 8,                  // '\b' (U+0008)
    CharacterTabulation = 9,        // '\t' (U+0009)
    LineFeed = 10,                  // '\n' (U+000A)
    LineTabulation = 11,            // '\v' (U+000B)
    FormFeed = 12,                  // '\f' (U+000C)
    CarriageReturn = 13,            // '\r' (U+000D)
    ShiftOut = 14,                  // U+000E
    ShiftIn = 15,                   // U+000F
    DataLinkEscape = 16,            // U+0010
    DeviceControlOne = 17,          // U+0011
    DeviceControlTwo = 18,          // U+0012
    DeviceControlThree = 19,        // U+0013
    DeviceControlFour = 20,         // U+0014
    NegativeAcknowledge = 21,       // U+0015
    SynchronousIdle = 22,           // U+0016
    EndOfTransmissionBlock = 23,    // U+0017
    Cancel = 24,                    // U+0018
    EndOfMedium = 25,               // U+0019
    Substitute = 26,                // U+001A
    Escape = 27,                    // '\x1B' (U+001B)
    InformationSeparatorFour = 28,  // U+001C
    InformationSeparatorThree = 29, // U+001D
    InformationSeparatorTwo = 30,   // U+001E
    InformationSeparatorOne = 31,   // U+001F
    Space = 32,                     // ' '
    ExclamationMark = 33,           // '!'
    QuotationMark = 34,             // '"'
    NumberSign = 35,                // '#'
    DollarSign = 36,                // '$'
    PercentSign = 37,               // '%'
    Ampersand = 38,                 // '&'
    Apostrophe = 39,                // '''
    LeftParenthesis = 40,           // '('
    RightParenthesis = 41,          // ')'
    Asterisk = 42,                  // '*'
    PlusSign = 43,                  // '+'
    Comma = 44,                     // ','
    HyphenMinus = 45,               // '-'
    FullStop = 46,                  // '.'
    Solidus = 47,                   // '/'
    Digit0 = 48,                    // '0'
    Digit1 = 49,                    // '1'
    Digit2 = 50,                    // '2'
    Digit3 = 51,                    // '3'
    Digit4 = 52,                    // '4'
    Digit5 = 53,                    // '5'
    Digit6 = 54,                    // '6'
    Digit7 = 55,                    // '7'
    Digit8 = 56,                    // '8'
    Digit9 = 57,                    // '9'
    Colon = 58,                     // ':'
    Semicolon = 59,                 // ';'
    LessThanSign = 60,              // '<'
    EqualsSign = 61,                // '='
    GreaterThanSign = 62,           // '>'
    QuestionMark = 63,              // '?'
    CommercialAt = 64,              // '@'
    CapitalA = 65,                  // 'A'
    CapitalB = 66,                  // 'B'
    CapitalC = 67,                  // 'C'
    CapitalD = 68,                  // 'D'
    CapitalE = 69,                  // 'E'
    CapitalF = 70,                  // 'F'
    CapitalG = 71,                  // 'G'
    CapitalH = 72,                  // 'H'
    CapitalI = 73,                  // 'I'
    CapitalJ = 74,                  // 'J'
    CapitalK = 75,                  // 'K'
    CapitalL = 76,                  // 'L'
    CapitalM = 77,                  // 'M'
    CapitalN = 78,                  // 'N'
    CapitalO = 79,                  // 'O'
    CapitalP = 80,                  // 'P'
    CapitalQ = 81,                  // 'Q'
    CapitalR = 82,                  // 'R'
    CapitalS = 83,                  // 'S'
    CapitalT = 84,                  // 'T'
    CapitalU = 85,                  // 'U'
    CapitalV = 86,                  // 'V'
    CapitalW = 87,                  // 'W'
    CapitalX = 88,                  // 'X'
    CapitalY = 89,                  // 'Y'
    CapitalZ = 90,                  // 'Z'
    LeftSquareBracket = 91,         // '['
    ReverseSolidus = 92,            // '\'
    RightSquareBracket = 93,        // ']'
    CircumflexAccent = 94,          // '^'
    LowLine = 95,                   // '_'
    GraveAccent = 96,               // '`'
    SmallA = 97,                    // 'a'
    SmallB = 98,                    // 'b'
    SmallC = 99,                    // 'c'
    SmallD = 100,                   // 'd'
    SmallE = 101,                   // 'e'
    SmallF = 102,                   // 'f'
    SmallG = 103,                   // 'g'
    SmallH = 104,                   // 'h'
    SmallI = 105,                   // 'i'
    SmallJ = 106,                   // 'j'
    SmallK = 107,                   // 'k'
    SmallL = 108,                   // 'l'
    SmallM = 109,                   // 'm'
    SmallN = 110,                   // 'n'
    SmallO = 111,                   // 'o'
    SmallP = 112,                   // 'p'
    SmallQ = 113,                   // 'q'
    SmallR = 114,                   // 'r'
    SmallS = 115,                   // 's'
    SmallT = 116,                   // 't'
    SmallU = 117,                   // 'u'
    SmallV = 118,                   // 'v'
    SmallW = 119,                   // 'w'
    SmallX = 120,                   // 'x'
    SmallY = 121,                   // 'y'
    SmallZ = 122,                   // 'z'
    LeftCurlyBracket = 123,         // '{'
    VerticalLine = 124,             // '|'
    RightCurlyBracket = 125,        // '}'
    Tilde = 126,                    // '~'
    Delete = 127,                   // U+007F
}

impl Ascii {
    /// Creates an ascii character from the byte `b`,
    /// or returns `None` if it's too large.
    #[inline]
    pub const fn from_u8(b: u8) -> Option<Self> {
        if b <= 127 {
            // SAFETY: Just checked that `b` is in-range
            Some(unsafe { Self::from_u8_unchecked(b) })
        } else {
            None
        }
    }

    /// Creates an ascii character from the char `c`,
    /// or returns `None` if it's too large.
    #[inline]
    pub const fn from_char(c: char) -> Option<Self> {
        Self::from_u8(c as u8)
    }

    /// Returns the byte of an Ascii value
    #[inline]
    pub const fn to_u8(self) -> u8 {
        // SAFETY: Ascii value is always in range (representaiton IS u8).
        unsafe { std::mem::transmute(self) }
    }

    /// Creates an ASCII character from the byte `b`,
    /// without checking whether it's valid.
    ///
    /// # Safety
    ///
    /// `b` must be in `0..=127`, or else this is UB.
    #[inline]
    pub const unsafe fn from_u8_unchecked(b: u8) -> Self {
        // SAFETY: Our safety precondition is that `b` is in-range.
        unsafe { std::mem::transmute(b) }
    }

    pub fn is_whitespace(&self) -> bool {
        matches!(
            self,
            Ascii::CharacterTabulation
                | Ascii::LineFeed
                | Ascii::LineTabulation
                | Ascii::FormFeed
                | Ascii::CarriageReturn
                | Ascii::Space
        )
    }

    pub fn is_alphanumeric(&self) -> bool {
        *self >= Ascii::Digit0 && *self <= Ascii::Digit9
            || *self >= Ascii::CapitalA && *self <= Ascii::CapitalZ
            || *self >= Ascii::SmallA && *self <= Ascii::SmallZ
        //matches!(*self, '0'..='9') | matches!(*self, 'A'..='Z') | matches!(*self, 'a'..='z')
    }

    pub fn is_digit(&self) -> bool {
        matches!(
            self,
            Ascii::Digit0
                | Ascii::Digit1
                | Ascii::Digit2
                | Ascii::Digit3
                | Ascii::Digit4
                | Ascii::Digit5
                | Ascii::Digit6
                | Ascii::Digit7
                | Ascii::Digit8
                | Ascii::Digit9
        )
    }

    pub fn is_numeric(&self) -> bool {
        matches!(
            self,
            Ascii::Digit0
                | Ascii::Digit1
                | Ascii::Digit2
                | Ascii::Digit3
                | Ascii::Digit4
                | Ascii::Digit5
                | Ascii::Digit6
                | Ascii::Digit7
                | Ascii::Digit8
                | Ascii::Digit9
                | Ascii::Colon
                | Ascii::HyphenMinus
                | Ascii::FullStop
                | Ascii::LowLine
        )
    }
}
