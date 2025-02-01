// We might want to use a macro like https://docs.rs/strum/latest/strum/derive.EnumDiscriminants.html
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TagType {
    Label,
    EnumString,
    Integer,
    Float,
    Date,
    Time,
    Group,
    // Singleton Tags, which are not represented by an index, but a value
    Stop,
    Head,
}

impl TagType {
    pub const fn index(&self) -> usize {
        match self {
            TagType::Label => 0,
            TagType::EnumString => 1,
            TagType::Integer => 2,
            TagType::Float => 3,
            TagType::Date => 4,
            TagType::Time => 5,
            TagType::Group => 6,
            TagType::Stop => panic!(),
            TagType::Head => panic!(),
        }
    }

    pub const fn from_index(index: u32) -> Self {
        match index {
            0u32 => TagType::Label,
            1u32 => TagType::EnumString,
            2u32 => TagType::Integer,
            3u32 => TagType::Float,
            4u32 => TagType::Date,
            5u32 => TagType::Time,
            6u32 => TagType::Group,
            _ => panic!(),
        }
    }

    pub const fn size() -> usize {
        7
    }
}
