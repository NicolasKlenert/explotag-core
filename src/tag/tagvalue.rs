use std::mem::transmute;

use serde::{Deserialize, Serialize};

use super::tagtype::TagType;

#[repr(C)]
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub struct LabelPayload {
    size: u16,
    from: u8,
    to: u8,
}

impl LabelPayload {
    pub fn new(from: u8, to: u8) -> Self {
        LabelPayload {
            size: 0u16,
            from,
            to,
        }
    }
}

// #[repr(C)]
// #[derive(Debug, Copy, Clone, Serialize, Deserialize)]
// pub struct EdgePayload {
//     from: u16,
//     to: u16,
// }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CompactTime {
    // |---5--|---5--|---6---|---6---|-----10-----|
    // unused, hours, minutes, seconds, milliseconds
    bits: u32,
}

impl CompactTime {
    pub fn new_unchecked(hours: u8, minutes: u8, seconds: u8, milliseconds: u16) -> Self {
        let mut bits = 0u32;
        bits |= (hours as u32) << 22;
        bits |= (minutes as u32) << 16;
        bits |= (seconds as u32) << 10;
        bits |= milliseconds as u32;
        CompactTime { bits }
    }

    pub fn as_hms_milli(&self) -> (u8, u8, u8, u16) {
        let millis = self.bits & 0b1111111111;
        let seconds = self.bits >> 10 & 0b111111;
        let minutes = self.bits >> 16 & 0b111111;
        let hours = self.bits >> 22 & 0b11111;
        (hours as u8, minutes as u8, seconds as u8, millis as u16)
    }
}

impl From<time::Time> for CompactTime {
    fn from(value: time::Time) -> Self {
        let (hours, minutes, seconds, milliseconds) = value.as_hms_milli();
        // range checks were performed by time::time
        Self::new_unchecked(hours, minutes, seconds, milliseconds)
    }
}

impl std::str::FromStr for CompactTime {
    type Err = time::error::Parse;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(time::Time::parse(s, &time::format_description::well_known::Iso8601::TIME)?.into())
    }
}

pub enum TagValue {
    Label(LabelPayload),
    // Edge(EdgePayload),
    EnumString(u32), //basically string values but saved in the database
    Integer(u32),
    Float(f32),
    Date(time::Date),
    Time(CompactTime),
    //variations of the file, group contains also other files
    Group(u32),
    // Specialized TagValues
    Stop,
    Head(u32),
}

impl TagValue {
    pub fn tagtype(&self) -> TagType {
        match self {
            TagValue::Label(_) => TagType::Label,
            // TagValue::Edge(_) => TagType::Edge,
            TagValue::EnumString(_) => TagType::EnumString,
            TagValue::Integer(_) => TagType::Integer,
            TagValue::Float(_) => TagType::Float,
            TagValue::Date(_) => TagType::Date,
            TagValue::Time(_) => TagType::Time,
            TagValue::Group(_) => TagType::Group,
            TagValue::Stop => TagType::Stop,
            TagValue::Head(_) => TagType::Head,
        }
    }

    pub fn to_raw(&self) -> u32 {
        match *self {
            TagValue::Label(val) => unsafe { transmute::<LabelPayload, u32>(val) }, // always safe and also valid, as we have a constant bit representation
            // TagValue::Edge(val) => self.value = unsafe { transmute::<EdgePayload, u32>(val) }, // always safe and also valid, as we have a constant bit representation
            TagValue::EnumString(val) => val,
            TagValue::Integer(val) => val,
            TagValue::Float(val) => val.to_bits(),
            TagValue::Date(val) => unsafe { transmute::<time::Date, u32>(val) }, // safe because all values of u32 are allowed
            TagValue::Time(val) => unsafe { transmute::<CompactTime, u32>(val) }, // safe because all values of u32 are allowed
            TagValue::Group(val) => val,
            TagValue::Stop => 0u32,
            TagValue::Head(val) => val,
        }
    }

    /**
     * SAFETY: the u32 MUST be a valid bit representation of the correspoding TagValue.
     */
    pub unsafe fn from_raw(val: u32, tagtype: TagType) -> Self {
        match tagtype {
            TagType::Label => TagValue::Label(transmute::<u32, LabelPayload>(val)), // all values are valid
            // TagType::Edge => TagValue::Edge(transmute::<u32, EdgePayload>(val)), // all values are valid
            TagType::EnumString => TagValue::EnumString(val),
            TagType::Integer => TagValue::Integer(val),
            TagType::Float => TagValue::Float(f32::from_bits(val)),
            TagType::Date => TagValue::Date(transmute::<u32, time::Date>(val)), // only valid dates can be set into TagValue
            TagType::Time => TagValue::Time(transmute::<u32, CompactTime>(val)), // only valid times can be set
            TagType::Group => TagValue::Group(val),
            TagType::Stop => TagValue::Stop,
            TagType::Head => TagValue::Head(val),
        }
    }
}
