use super::*;

/// Zigzag encoding and decoding helpers for signed integers.
impl VarintCodec {
    /// Maps a signed `i16` bijectively to `u16` so small magnitudes stay small.
    ///
    /// # Arguments
    ///
    /// - `i16` - Signed 16-bit integer.
    ///
    /// # Returns
    ///
    /// - `u16` - Zigzag-encoded unsigned 16-bit integer.
    #[inline(always)]
    #[must_use]
    pub fn encode_zigzag_i16(value: i16) -> u16 {
        ((value << 1) ^ (value >> ZIGZAG_SHIFT_16)) as u16
    }

    /// Reverses [`VarintCodec::encode_zigzag_i16`].
    ///
    /// # Arguments
    ///
    /// - `u16` - Zigzag-encoded unsigned 16-bit integer.
    ///
    /// # Returns
    ///
    /// - `i16` - Original signed 16-bit integer.
    #[inline(always)]
    #[must_use]
    pub fn decode_zigzag_i16(encoded: u16) -> i16 {
        ((encoded >> 1) as i16) ^ -((encoded & 1) as i16)
    }

    /// Maps a signed `i64` bijectively to `u64` so small magnitudes stay small.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed 64-bit integer.
    ///
    /// # Returns
    ///
    /// - `u64` - Zigzag-encoded unsigned 64-bit integer.
    #[inline(always)]
    #[must_use]
    pub fn encode_zigzag_i64(value: i64) -> u64 {
        ((value << 1) ^ (value >> ZIGZAG_SHIFT_64)) as u64
    }

    /// Reverses [`VarintCodec::encode_zigzag_i64`].
    ///
    /// # Arguments
    ///
    /// - `u64` - Zigzag-encoded unsigned 64-bit integer.
    ///
    /// # Returns
    ///
    /// - `i64` - Original signed 64-bit integer.
    #[inline(always)]
    #[must_use]
    pub fn decode_zigzag_i64(encoded: u64) -> i64 {
        ((encoded >> 1) as i64) ^ -((encoded & 1) as i64)
    }
}

/// Canonical binary encoding methods for [`CodecWriter`].
impl CodecWriter {
    /// Creates a new empty writer with no preallocated capacity.
    #[inline(always)]
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Creates an empty writer with at least `capacity` bytes reserved.
    ///
    /// # Arguments
    ///
    /// - `usize` - Initial byte capacity.
    #[inline(always)]
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buffer: Vec::with_capacity(capacity),
        }
    }

    /// Returns the number of bytes written so far.
    ///
    /// # Returns
    ///
    /// - `usize` - Encoded byte count.
    #[inline(always)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.get_buffer().len()
    }

    /// Returns `true` when zero bytes have been written.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the buffer is empty.
    #[inline(always)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.get_buffer().is_empty()
    }

    /// Consumes the writer and returns the owned encoded byte vector.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - Complete encoded byte buffer.
    #[inline(always)]
    #[must_use]
    pub fn into_bytes(mut self) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        out.append(self.get_mut_buffer());
        out
    }

    /// Appends a raw unsigned byte.
    ///
    /// # Arguments
    ///
    /// - `u8` - Byte value to append.
    #[inline(always)]
    pub fn write_u8(&mut self, value: u8) {
        self.get_mut_buffer().push(value);
    }

    /// Appends a boolean encoded as `0` (`false`) or `1` (`true`).
    ///
    /// # Arguments
    ///
    /// - `bool` - Boolean value to append.
    #[inline(always)]
    pub fn write_bool(&mut self, value: bool) {
        self.write_u8(if value { BOOL_TRUE } else { BOOL_FALSE });
    }

    /// Appends a raw signed 8-bit integer in two's complement representation.
    ///
    /// # Arguments
    ///
    /// - `i8` - Signed byte to append.
    #[inline(always)]
    pub fn write_i8(&mut self, value: i8) {
        self.write_u8(value as u8);
    }

    /// Appends a fixed 2-byte little-endian `u16`.
    ///
    /// # Arguments
    ///
    /// - `u16` - Unsigned 16-bit integer.
    #[inline(always)]
    pub fn write_u16_le(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    /// Appends a fixed 4-byte little-endian `u32`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Unsigned 32-bit integer.
    #[inline(always)]
    pub fn write_u32_le(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    /// Appends a fixed 8-byte little-endian `u64`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned 64-bit integer.
    #[inline(always)]
    pub fn write_u64_le(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    /// Appends a raw byte slice verbatim.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Bytes to append.
    #[inline(always)]
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.get_mut_buffer().extend_from_slice(bytes);
    }

    /// Appends a canonical unsigned LEB128 `u64`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned 64-bit integer.
    pub fn write_u64_varint(&mut self, mut value: u64) {
        let buffer: &mut Vec<u8> = self.get_mut_buffer();
        loop {
            let mut byte: u8 = (value as u8) & LOW_7_MASK;
            value >>= SHIFT_STEP;
            if value != 0 {
                byte |= CONT_BIT;
                buffer.push(byte);
            } else {
                buffer.push(byte);
                break;
            }
        }
    }

    /// Appends a canonical unsigned LEB128 `u32`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Unsigned 32-bit integer.
    #[inline(always)]
    pub fn write_u32_varint(&mut self, value: u32) {
        self.write_u64_varint(u64::from(value));
    }

    /// Appends a canonical unsigned LEB128 `u16`.
    ///
    /// # Arguments
    ///
    /// - `u16` - Unsigned 16-bit integer.
    #[inline(always)]
    pub fn write_u16_varint(&mut self, value: u16) {
        self.write_u64_varint(u64::from(value));
    }

    /// Appends a canonical unsigned LEB128 `usize`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Unsigned platform-sized integer.
    #[inline(always)]
    pub fn write_usize_varint(&mut self, value: usize) {
        self.write_u64_varint(value as u64);
    }

    /// Appends a zigzag-encoded LEB128 `i16`.
    ///
    /// # Arguments
    ///
    /// - `i16` - Signed 16-bit integer.
    #[inline(always)]
    pub fn write_i16_zigzag(&mut self, value: i16) {
        self.write_u16_varint(VarintCodec::encode_zigzag_i16(value));
    }

    /// Appends a zigzag-encoded LEB128 `i64`.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed 64-bit integer.
    #[inline(always)]
    pub fn write_i64_zigzag(&mut self, value: i64) {
        self.write_u64_varint(VarintCodec::encode_zigzag_i64(value));
    }

    /// Appends a varint byte length followed by the raw slice.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Byte payload to frame.
    #[inline(always)]
    pub fn write_len_bytes(&mut self, bytes: &[u8]) {
        self.write_usize_varint(bytes.len());
        self.write_bytes(bytes);
    }

    /// Appends a varint byte length followed by UTF-8 string bytes.
    ///
    /// # Arguments
    ///
    /// - `&str` - UTF-8 string slice to frame.
    #[inline(always)]
    pub fn write_str(&mut self, text: &str) {
        self.write_len_bytes(text.as_bytes());
    }

    /// Writes a strictly ascending `u16` list with elements `< limit` as count plus delta-varints.
    ///
    /// # Arguments
    ///
    /// - `&[u16]` - Strictly ascending `u16` values.
    /// - `u32` - Exclusive upper bound checked against every element.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` or ordering/range error.
    pub fn write_delta_u16(&mut self, values: &[u16], limit: u32) -> EngramResult<()> {
        let mut previous: Option<u16> = None;
        for &value in values {
            if u32::from(value) >= limit {
                return Err(EngramError::CorruptData(ERR_VALUE_RANGE.to_string()));
            }
            if let Some(prev) = previous
                && value <= prev
            {
                return Err(EngramError::UnsortedOrDuplicateBits);
            }
            previous = Some(value);
        }
        self.write_usize_varint(values.len());
        let mut base: u16 = 0;
        for (idx, &value) in values.iter().enumerate() {
            let delta: u16 = if idx == 0 { value } else { value - base };
            self.write_u16_varint(delta);
            base = value;
        }
        Ok(())
    }

    /// Writes a strictly ascending `u32` list as count plus delta-varints.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Strictly ascending `u32` values.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` or ordering error.
    pub fn write_delta_u32(&mut self, values: &[u32]) -> EngramResult<()> {
        let mut previous: Option<u32> = None;
        for &value in values {
            if let Some(prev) = previous
                && value <= prev
            {
                return Err(EngramError::CorruptData(ERR_DELTA_ORDER.to_string()));
            }
            previous = Some(value);
        }
        self.write_usize_varint(values.len());
        let mut base: u32 = 0;
        for (idx, &value) in values.iter().enumerate() {
            let delta: u32 = if idx == 0 { value } else { value - base };
            self.write_u32_varint(delta);
            base = value;
        }
        Ok(())
    }
}

/// Bounded canonical binary decoding methods for [`CodecReader`].
impl<'a> CodecReader<'a> {
    /// Creates a read cursor positioned at byte `0` of `data`.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Borrowed input byte slice.
    #[inline(always)]
    #[must_use]
    pub fn from_slice(data: &'a [u8]) -> Self {
        Self::new(data)
    }

    /// Returns the number of unread bytes remaining.
    ///
    /// # Returns
    ///
    /// - `usize` - Remaining unread byte count.
    #[inline(always)]
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.get_data().len().saturating_sub(self.get_offset())
    }

    /// Returns `true` when no unread bytes remain.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the cursor reached EOF.
    #[inline(always)]
    #[must_use]
    pub fn is_eof(&self) -> bool {
        self.remaining() == 0
    }

    /// Ensures the cursor has consumed the entire slice, returning `TrailingBytes` otherwise.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` at EOF or [`EngramError::TrailingBytes`].
    #[inline(always)]
    pub fn finish(&self) -> EngramResult<()> {
        let rem: usize = self.remaining();
        if rem == 0 {
            Ok(())
        } else {
            Err(EngramError::TrailingBytes(rem))
        }
    }

    /// Reads exactly `count` bytes without allocation.
    ///
    /// # Arguments
    ///
    /// - `usize` - Exact byte length to consume.
    ///
    /// # Returns
    ///
    /// - `EngramResult<&'a [u8]>` - Borrowed slice or [`EngramError::UnexpectedEof`].
    pub fn read_exact(&mut self, count: usize) -> EngramResult<&'a [u8]> {
        let start: usize = self.get_offset();
        let data: &'a [u8] = self.get_data();
        let end: usize = start.checked_add(count).ok_or(EngramError::UnexpectedEof)?;
        if end > data.len() {
            return Err(EngramError::UnexpectedEof);
        }
        self.set_offset(end);
        Ok(&data[start..end])
    }

    /// Reads a single unsigned byte.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u8>` - Decoded byte or [`EngramError::UnexpectedEof`].
    #[inline(always)]
    pub fn read_u8(&mut self) -> EngramResult<u8> {
        let slice: &'a [u8] = self.read_exact(1)?;
        Ok(slice[0])
    }

    /// Reads a canonical boolean byte (`0` or `1`).
    ///
    /// # Returns
    ///
    /// - `EngramResult<bool>` - Decoded boolean or corruption/EOF error.
    #[inline(always)]
    pub fn read_bool(&mut self) -> EngramResult<bool> {
        match self.read_u8()? {
            BOOL_FALSE => Ok(false),
            BOOL_TRUE => Ok(true),
            _ => Err(EngramError::CorruptData(ERR_BOOL.to_string())),
        }
    }

    /// Reads a raw signed 8-bit integer.
    ///
    /// # Returns
    ///
    /// - `EngramResult<i8>` - Decoded signed byte or EOF error.
    #[inline(always)]
    pub fn read_i8(&mut self) -> EngramResult<i8> {
        Ok(self.read_u8()? as i8)
    }

    /// Reads a fixed 2-byte little-endian `u16`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u16>` - Decoded integer or EOF error.
    #[inline(always)]
    pub fn read_u16_le(&mut self) -> EngramResult<u16> {
        let slice: &'a [u8] = self.read_exact(LEN_U16)?;
        Ok(u16::from_le_bytes([slice[0], slice[1]]))
    }

    /// Reads a fixed 4-byte little-endian `u32`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u32>` - Decoded integer or EOF error.
    #[inline(always)]
    pub fn read_u32_le(&mut self) -> EngramResult<u32> {
        let slice: &'a [u8] = self.read_exact(LEN_U32)?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    /// Reads a fixed 8-byte little-endian `u64`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u64>` - Decoded integer or EOF error.
    #[inline(always)]
    pub fn read_u64_le(&mut self) -> EngramResult<u64> {
        let slice: &'a [u8] = self.read_exact(LEN_U64)?;
        Ok(u64::from_le_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ]))
    }

    /// Reads a canonical unsigned LEB128 `u64`, rejecting truncation, overflow, and overlong encodings.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u64>` - Decoded integer or EOF/corruption error.
    pub fn read_u64_varint(&mut self) -> EngramResult<u64> {
        let mut result: u64 = 0;
        let mut shift: u32 = 0;
        loop {
            let byte: u8 = self.read_u8()?;
            let payload: u8 = byte & LOW_7_MASK;
            let has_more: bool = (byte & CONT_BIT) != 0;
            if shift == MAX_SHIFT_U64 && (has_more || payload > LAST_U64_BYTE) {
                return Err(EngramError::CorruptData(ERR_OVERFLOW.to_string()));
            }
            if !has_more && shift > 0 && payload == 0 {
                return Err(EngramError::CorruptData(ERR_NON_CANONICAL.to_string()));
            }
            result |= u64::from(payload) << shift;
            if !has_more {
                return Ok(result);
            }
            shift += SHIFT_STEP;
        }
    }

    /// Reads a canonical unsigned LEB128 `u32`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u32>` - Decoded integer or overflow/EOF error.
    #[inline(always)]
    pub fn read_u32_varint(&mut self) -> EngramResult<u32> {
        let raw: u64 = self.read_u64_varint()?;
        u32::try_from(raw).map_err(|_| EngramError::CorruptData(ERR_OVERFLOW.to_string()))
    }

    /// Reads a canonical unsigned LEB128 `u16`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u16>` - Decoded integer or overflow/EOF error.
    #[inline(always)]
    pub fn read_u16_varint(&mut self) -> EngramResult<u16> {
        let raw: u64 = self.read_u64_varint()?;
        u16::try_from(raw).map_err(|_| EngramError::CorruptData(ERR_OVERFLOW.to_string()))
    }

    /// Reads a canonical unsigned LEB128 `usize` bounded by `max_len`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Inclusive maximum accepted length.
    ///
    /// # Returns
    ///
    /// - `EngramResult<usize>` - Decoded bounded length or error.
    #[inline(always)]
    pub fn read_usize_varint(&mut self, max_len: usize) -> EngramResult<usize> {
        let raw: u64 = self.read_u64_varint()?;
        let value: usize =
            usize::try_from(raw).map_err(|_| EngramError::CorruptData(ERR_OVERFLOW.to_string()))?;
        if value > max_len {
            return Err(EngramError::CorruptData(ERR_LEN_LIMIT.to_string()));
        }
        Ok(value)
    }

    /// Reads a zigzag-encoded LEB128 `i16`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<i16>` - Decoded signed 16-bit integer or error.
    #[inline(always)]
    pub fn read_i16_zigzag(&mut self) -> EngramResult<i16> {
        Ok(VarintCodec::decode_zigzag_i16(self.read_u16_varint()?))
    }

    /// Reads a zigzag-encoded LEB128 `i64`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<i64>` - Decoded signed 64-bit integer or error.
    #[inline(always)]
    pub fn read_i64_zigzag(&mut self) -> EngramResult<i64> {
        Ok(VarintCodec::decode_zigzag_i64(self.read_u64_varint()?))
    }

    /// Reads a varint-length-prefixed byte slice capped at `max_len` bytes.
    ///
    /// # Arguments
    ///
    /// - `usize` - Inclusive maximum byte length.
    ///
    /// # Returns
    ///
    /// - `EngramResult<&'a [u8]>` - Borrowed payload slice or error.
    #[inline(always)]
    pub fn read_len_bytes(&mut self, max_len: usize) -> EngramResult<&'a [u8]> {
        let len: usize = self.read_usize_varint(max_len)?;
        self.read_exact(len)
    }

    /// Reads a varint-length-prefixed UTF-8 string capped at `max_len` bytes.
    ///
    /// # Arguments
    ///
    /// - `usize` - Inclusive maximum UTF-8 byte length.
    ///
    /// # Returns
    ///
    /// - `EngramResult<String>` - Validated UTF-8 string or [`EngramError::InvalidUtf8`]/EOF/limit error.
    pub fn read_str(&mut self, max_len: usize) -> EngramResult<String> {
        let bytes: &'a [u8] = self.read_len_bytes(max_len)?;
        let text: &str = from_utf8(bytes).map_err(|_| EngramError::InvalidUtf8)?;
        Ok(text.to_string())
    }

    /// Reads a strictly ascending delta-varint `u16` list bounded by `max_len` and exclusive `limit`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Inclusive maximum element count.
    /// - `u32` - Exclusive upper bound checked against every decoded element.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Vec<u16>>` - Strictly ascending decoded `u16` values or error.
    pub fn read_delta_u16(&mut self, max_len: usize, limit: u32) -> EngramResult<Vec<u16>> {
        let count: usize = self.read_usize_varint(max_len)?;
        if count > self.remaining() {
            return Err(EngramError::UnexpectedEof);
        }
        let mut out: Vec<u16> = Vec::with_capacity(count.min(MAX_INITIAL_CAPACITY));
        let mut current: u16 = 0;
        for idx in 0..count {
            let delta: u16 = self.read_u16_varint()?;
            if idx == 0 {
                current = delta;
            } else {
                if delta == 0 {
                    return Err(EngramError::UnsortedOrDuplicateBits);
                }
                current = current
                    .checked_add(delta)
                    .ok_or_else(|| EngramError::CorruptData(ERR_DELTA.to_string()))?;
            }
            if u32::from(current) >= limit {
                return Err(EngramError::CorruptData(ERR_VALUE_RANGE.to_string()));
            }
            out.push(current);
        }
        Ok(out)
    }

    /// Reads a strictly ascending delta-varint `u32` list bounded by `max_len`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Inclusive maximum element count.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Vec<u32>>` - Strictly ascending decoded `u32` values or error.
    pub fn read_delta_u32(&mut self, max_len: usize) -> EngramResult<Vec<u32>> {
        let count: usize = self.read_usize_varint(max_len)?;
        if count > self.remaining() {
            return Err(EngramError::UnexpectedEof);
        }
        let mut out: Vec<u32> = Vec::with_capacity(count.min(MAX_INITIAL_CAPACITY));
        let mut current: u32 = 0;
        for idx in 0..count {
            let delta: u32 = self.read_u32_varint()?;
            if idx == 0 {
                current = delta;
            } else {
                if delta == 0 {
                    return Err(EngramError::CorruptData(ERR_DELTA_ORDER.to_string()));
                }
                current = current
                    .checked_add(delta)
                    .ok_or_else(|| EngramError::CorruptData(ERR_DELTA.to_string()))?;
            }
            out.push(current);
        }
        Ok(out)
    }
}
