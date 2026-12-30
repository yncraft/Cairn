// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Framing codec for Named Pipe length-prefixed postcard streams.

use crate::message::PROTOCOL_VERSION;
use serde::Serialize;
use serde::de::DeserializeOwned;
use thiserror::Error;

/// Largest accepted frame payload; a larger frame is refused instead of buffered.
pub const MAX_FRAME_PAYLOAD: usize = 16 * 1024 * 1024;
/// `[u32 length][u16 version]` preceding every payload.
pub const HEADER_SIZE: usize = 6;

#[derive(Error, Debug)]
pub enum CodecError {
    #[error("Frame payload too large: {0} bytes (max {MAX_FRAME_PAYLOAD})")]
    FrameTooLarge(usize),
    #[error("Incompatible protocol version: received {received}, supported {PROTOCOL_VERSION}")]
    IncompatibleVersion { received: u16 },
    #[error("Serialization error: {0}")]
    Serialization(#[from] postcard::Error),
    #[error("Frame payload contains {0} trailing bytes")]
    TrailingBytes(usize),
}

/// Encodes a message into a length-prefixed frame:
/// `[u32 LE: payload_len][u16 LE: protocol_version][postcard payload]`
pub fn encode_frame<T: Serialize>(payload: &T) -> Result<Vec<u8>, CodecError> {
    encode_frame_with_version(PROTOCOL_VERSION, payload)
}

struct BoundedFlavor<'a> {
    buf: &'a mut Vec<u8>,
    remaining: usize,
}

impl<'a> postcard::ser_flavors::Flavor for BoundedFlavor<'a> {
    type Output = &'a mut Vec<u8>;

    fn try_push(&mut self, data: u8) -> Result<(), postcard::Error> {
        if self.remaining == 0 {
            return Err(postcard::Error::SerializeBufferFull);
        }
        self.remaining -= 1;
        self.buf.push(data);
        Ok(())
    }

    fn try_extend(&mut self, data: &[u8]) -> Result<(), postcard::Error> {
        if data.len() > self.remaining {
            return Err(postcard::Error::SerializeBufferFull);
        }
        self.remaining -= data.len();
        self.buf.extend_from_slice(data);
        Ok(())
    }

    fn finalize(self) -> Result<Self::Output, postcard::Error> {
        Ok(self.buf)
    }
}

/// Encodes a message into an existing byte buffer, appending the length-prefixed frame:
/// `[u32 LE: payload_len][u16 LE: protocol_version][postcard payload]`
pub fn encode_frame_into<T: Serialize>(
    buf: &mut Vec<u8>,
    version: u16,
    payload: &T,
) -> Result<(), CodecError> {
    let start_offset = buf.len();
    buf.resize(start_offset + HEADER_SIZE, 0u8);
    let encoded = postcard::serialize_with_flavor::<T, BoundedFlavor<'_>, _>(
        payload,
        BoundedFlavor {
            buf,
            remaining: MAX_FRAME_PAYLOAD,
        },
    );
    match encoded {
        Ok(_) => {}
        Err(postcard::Error::SerializeBufferFull) => {
            buf.truncate(start_offset);
            return Err(CodecError::FrameTooLarge(MAX_FRAME_PAYLOAD + 1));
        }
        Err(e) => {
            buf.truncate(start_offset);
            return Err(CodecError::Serialization(e));
        }
    }
    let payload_len = buf.len() - start_offset - HEADER_SIZE;
    if payload_len > MAX_FRAME_PAYLOAD {
        buf.truncate(start_offset);
        return Err(CodecError::FrameTooLarge(payload_len));
    }

    let payload_len_u32 = payload_len as u32;
    buf[start_offset..start_offset + 4].copy_from_slice(&payload_len_u32.to_le_bytes());
    buf[start_offset + 4..start_offset + 6].copy_from_slice(&version.to_le_bytes());
    Ok(())
}

/// Encodes a message with an explicit protocol version in the frame header.
///
/// Needed to answer a client that speaks another version: a rejection the recipient cannot decode is
/// indistinguishable from a broken service, and the GUI must explain the mismatch.
pub fn encode_frame_with_version<T: Serialize>(
    version: u16,
    payload: &T,
) -> Result<Vec<u8>, CodecError> {
    let mut frame = Vec::with_capacity(512);
    encode_frame_into(&mut frame, version, payload)?;
    Ok(frame)
}

/// A frame header: how many payload bytes follow and which protocol version the sender declared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHeader {
    pub payload_len: u32,
    pub version: u16,
}

impl FrameHeader {
    /// Total size of the frame including its header.
    pub fn total_len(&self) -> usize {
        HEADER_SIZE + self.payload_len as usize
    }
}

/// Reads the frame header without touching the payload, `Ok(None)` while it is incomplete.
///
/// The payload is deliberately not decoded here: a peer of another protocol version may serialize a
/// message that would deserialize into the wrong variant, so the version gate has to run first.
pub fn peek_frame_header(buf: &[u8]) -> Result<Option<FrameHeader>, CodecError> {
    if buf.len() < HEADER_SIZE {
        return Ok(None);
    }

    let payload_len = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    if payload_len as usize > MAX_FRAME_PAYLOAD {
        return Err(CodecError::FrameTooLarge(payload_len as usize));
    }

    let version = u16::from_le_bytes([buf[4], buf[5]]);
    Ok(Some(FrameHeader {
        payload_len,
        version,
    }))
}

pub fn try_decode_frame<T: DeserializeOwned>(buf: &[u8]) -> Result<Option<(usize, T)>, CodecError> {
    let Some(header) = peek_frame_header(buf)? else {
        return Ok(None);
    };

    if header.version != PROTOCOL_VERSION {
        return Err(CodecError::IncompatibleVersion {
            received: header.version,
        });
    }

    let total_len = header.total_len();
    if buf.len() < total_len {
        return Ok(None);
    }

    let (payload, rest) = postcard::take_from_bytes(&buf[HEADER_SIZE..total_len])?;
    if !rest.is_empty() {
        return Err(CodecError::TrailingBytes(rest.len()));
    }
    Ok(Some((total_len, payload)))
}

#[cfg(test)]
#[path = "../../tests/cairn-protocol/codec/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/cairn-protocol/codec/wire_layout.rs"]
mod wire_layout;
