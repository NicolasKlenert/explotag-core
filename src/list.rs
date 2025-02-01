use std::{collections::HashMap, ptr::NonNull};

/// A linked list of segments and a hashmap pointing to the positions in the segmented list. We are lazy and only evaluat the hashmap anew when necessary?
/// The hashmap must be included in this structure, as we must change it when we delete a whole segment. Or we never delete a segment...
/// Most important part: we have a u32 (bigger digits of the u64) which have a specific HEAD value, and the other u32 give as the size of the file!
/// We also have a specific STOP value (just 0). We use this instead of a size value (for the segment), as we assume most segments to be totally full.
/// All values inside are tags. Maybe we want to represent them as tags instead of u64.
pub struct SegList {
    map: HashMap<u128, SegIndex>,
    start: Option<Box<SegNode>>,
}

#[derive(Debug)]
pub struct SegNode {
    values: [u64; 256],
    next: Option<Box<SegNode>>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
/// For now we implement SegIndex as pointer to the segment and position in the segment. In the future we can decode it in one u64!
/// Safety: We may use Pointer here as we never return them to the user. They are only internally used.
pub struct SegIndex {
    pointer: NonNull<SegNode>,
    pos: u8,
}

// impl SegIndex {
//     pub fn new(segment: u64, position: u8) -> Self {
//         SegIndex(segment << 8 | position as u64)
//     }

//     pub fn segment(&self) -> usize {
//         (self.0 >> 8) as usize
//     }

//     pub fn pos(&self) -> usize {
//         (self.0 & ((1 << 9) - 1)) as usize
//     }
// }

impl SegList {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            start: None,
        }
    }

    // pub fn push(&mut self, hash: u128){

    // }

    pub fn segments(&self) -> SegIterator {
        SegIterator {
            current: self.start.as_deref(),
        }
    }

    // fn cap_unchecked(&self, pos: SegIndex) -> u8 {
    //     let pointer = self.pointers[pos.segment()];
    //     println!("{:?}", pointer.as_ptr() as usize);
    //     0u8
    // }

    // fn insert_segment()
}

pub struct SegIterator<'a> {
    current: Option<&'a SegNode>,
}

impl<'a> Iterator for SegIterator<'a> {
    type Item = &'a [u64; 256];

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.current?;
        let res = &node.values;
        self.current = node.next.as_deref();
        Some(res)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_of_segnode() {
        assert_eq!(
            std::mem::size_of::<SegNode>(),
            8 * 256 + std::mem::size_of::<Box<SegNode>>()
        )
    }

    #[test]
    fn segment_iterator() {
        let mut list = SegList::new();
        let mut iter = list.segments();
        assert_eq!(iter.next(), None);
    }
}
