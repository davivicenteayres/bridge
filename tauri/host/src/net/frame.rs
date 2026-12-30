use crate::crossing::ledger::CrossingId;
use crate::crossing::parcel::PIECE;

pub const MARK: u8 = b'P';
const HEAD: usize = 32 + 8;
pub const LONGEST_FRAME: usize = HEAD + PIECE;

pub struct Frame {
    pub crossing: CrossingId,
    pub at: u64,
    pub piece: Vec<u8>,
}

impl Frame {
    pub fn read(mut bytes: Vec<u8>) -> Option<Self> {
        let (id, rest) = bytes.split_first_chunk::<32>()?;
        let (at, piece) = rest.split_first_chunk::<8>()?;
        let crossing = CrossingId::new(std::str::from_utf8(id).ok()?)?;
        let at = u64::from_be_bytes(*at);
        if piece.is_empty() || piece.len() > PIECE {
            return None;
        }
        bytes.drain(..HEAD);
        Some(Self {
            crossing,
            at,
            piece: bytes,
        })
    }

    pub fn head(crossing: &CrossingId, at: u64) -> Vec<u8> {
        let mut head = vec![MARK];
        head.extend_from_slice(crossing.as_str().as_bytes());
        head.extend_from_slice(&at.to_be_bytes());
        head
    }
}
