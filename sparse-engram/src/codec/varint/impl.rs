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
    pub(crate) const fn encode_zigzag_i16(value: i16) -> u16 {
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
    pub(crate) const fn decode_zigzag_i16(encoded: u16) -> i16 {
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
    pub(crate) const fn encode_zigzag_i64(value: i64) -> u64 {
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
    pub(crate) const fn decode_zigzag_i64(encoded: u64) -> i64 {
        ((encoded >> 1) as i64) ^ -((encoded & 1) as i64)
    }

    /// Returns the exact canonical unsigned LEB128 byte length of `value`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned 64-bit integer.
    ///
    /// # Returns
    ///
    /// - `usize` - Encoded byte length in `1..=10`.
    #[inline(always)]
    #[must_use]
    pub(crate) const fn u64_len(value: u64) -> usize {
        (u64::BITS - (value | 1).leading_zeros()).div_ceil(SHIFT_STEP) as usize
    }
}

/// Canonical binary encoding methods for [`CodecWriter`].
impl CodecWriter {
    /// Creates an empty writer with at least `capacity` bytes reserved.
    ///
    /// # Arguments
    ///
    /// - `usize` - Initial byte capacity.
    #[inline(always)]
    #[must_use]
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self {
            buffer: Vec::with_capacity(capacity),
            written: 0,
            count_only: false,
        }
    }

    /// Returns the number of bytes written so far.
    ///
    /// # Returns
    ///
    /// - `usize` - Encoded byte count.
    #[inline(always)]
    #[must_use]
    pub(crate) fn len(&self) -> usize {
        if self.get_count_only() {
            self.get_written()
        } else {
            self.get_buffer().len()
        }
    }

    /// Consumes the writer and returns the owned encoded byte vector.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - Complete encoded byte buffer.
    #[inline(always)]
    #[must_use]
    pub(crate) fn into_bytes(mut self) -> Vec<u8> {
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
    pub(crate) fn write_u8(&mut self, value: u8) {
        if self.get_count_only() {
            *self.get_mut_written() += 1;
        } else {
            self.get_mut_buffer().push(value);
        }
    }

    /// Appends a boolean encoded as `0` (`false`) or `1` (`true`).
    ///
    /// # Arguments
    ///
    /// - `bool` - Boolean value to append.
    #[inline(always)]
    pub(crate) fn write_bool(&mut self, value: bool) {
        self.write_u8(if value { BOOL_TRUE } else { BOOL_FALSE });
    }

    /// Appends a raw signed 8-bit integer in two's complement representation.
    ///
    /// # Arguments
    ///
    /// - `i8` - Signed byte to append.
    #[inline(always)]
    pub(crate) fn write_i8(&mut self, value: i8) {
        self.write_u8(value as u8);
    }

    /// Appends a fixed 8-byte little-endian `u64`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned 64-bit integer.
    #[inline(always)]
    pub(crate) fn write_u64_le(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    /// Appends a raw byte slice verbatim.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Bytes to append.
    #[inline(always)]
    pub(crate) fn write_bytes(&mut self, bytes: &[u8]) {
        if self.get_count_only() {
            *self.get_mut_written() += bytes.len();
        } else {
            self.get_mut_buffer().extend_from_slice(bytes);
        }
    }

    /// Appends a canonical unsigned LEB128 `u64`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned 64-bit integer.
    #[inline]
    pub(crate) fn write_u64_varint(&mut self, mut value: u64) {
        if self.get_count_only() {
            *self.get_mut_written() += VarintCodec::u64_len(value);
            return;
        }
        let buffer: &mut Vec<u8> = self.get_mut_buffer();
        if value < u64::from(CONT_BIT) {
            buffer.push(value as u8);
            return;
        }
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
    pub(crate) fn write_u32_varint(&mut self, value: u32) {
        self.write_u64_varint(u64::from(value));
    }

    /// Appends a canonical unsigned LEB128 `u16`.
    ///
    /// # Arguments
    ///
    /// - `u16` - Unsigned 16-bit integer.
    #[inline(always)]
    pub(crate) fn write_u16_varint(&mut self, value: u16) {
        self.write_u64_varint(u64::from(value));
    }

    /// Appends a canonical unsigned LEB128 `usize`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Unsigned platform-sized integer.
    #[inline(always)]
    pub(crate) fn write_usize_varint(&mut self, value: usize) {
        self.write_u64_varint(value as u64);
    }

    /// Appends a zigzag-encoded LEB128 `i16`.
    ///
    /// # Arguments
    ///
    /// - `i16` - Signed 16-bit integer.
    #[inline(always)]
    pub(crate) fn write_i16_zigzag(&mut self, value: i16) {
        self.write_u16_varint(VarintCodec::encode_zigzag_i16(value));
    }

    /// Appends a zigzag-encoded LEB128 `i64`.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed 64-bit integer.
    #[inline(always)]
    pub(crate) fn write_i64_zigzag(&mut self, value: i64) {
        self.write_u64_varint(VarintCodec::encode_zigzag_i64(value));
    }

    /// Appends a varint byte length followed by the raw slice.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Byte payload to frame.
    #[inline(always)]
    pub(crate) fn write_len_bytes(&mut self, bytes: &[u8]) {
        self.reserve(VarintCodec::u64_len(bytes.len() as u64).saturating_add(bytes.len()));
        self.write_usize_varint(bytes.len());
        self.write_bytes(bytes);
    }

    /// Appends a varint byte length followed by UTF-8 string bytes.
    ///
    /// # Arguments
    ///
    /// - `&str` - UTF-8 string slice to frame.
    #[inline(always)]
    pub(crate) fn write_str(&mut self, text: &str) {
        self.write_len_bytes(text.as_bytes());
    }

    /// Writes a strictly ascending `u16` slice as count plus delta-varints.
    ///
    /// # Arguments
    ///
    /// - `&[u16]` - Strictly ascending `u16` values from a validated internal store.
    #[inline(always)]
    pub(crate) fn write_delta_u16(&mut self, values: &[u16]) {
        self.write_delta_u16_by(values, |&value: &u16| value);
    }

    /// Creates a non-allocating writer that only counts encoded bytes.
    #[inline(always)]
    #[must_use]
    pub(crate) fn counter() -> Self {
        Self {
            buffer: Vec::new(),
            written: 0,
            count_only: true,
        }
    }

    /// Reserves capacity for at least `additional` more bytes when writing to the backing buffer.
    ///
    /// # Arguments
    ///
    /// - `usize` - Additional byte capacity to reserve.
    #[inline(always)]
    pub(crate) fn reserve(&mut self, additional: usize) {
        if !self.get_count_only() {
            self.get_mut_buffer().reserve(additional);
        }
    }

    /// Writes a strictly ascending projected `u16` slice without temporary allocation.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Input items ordered by strictly ascending projected `u16` value.
    /// - `F` - Extractor mapping each slice item to its `u16` value.
    pub(crate) fn write_delta_u16_by<T, F>(&mut self, items: &[T], get_value: F)
    where
        F: Fn(&T) -> u16,
    {
        if self.get_count_only() {
            let mut total: usize = VarintCodec::u64_len(items.len() as u64);
            let mut base: u16 = 0;
            for (idx, item) in items.iter().enumerate() {
                let value: u16 = get_value(item);
                let delta: u16 = if idx == 0 { value } else { value - base };
                total += if delta < 0x80 {
                    1
                } else if delta < 0x4000 {
                    2
                } else {
                    3
                };
                base = value;
            }
            *self.get_mut_written() += total;
            return;
        }
        let max_bytes: usize =
            VarintCodec::u64_len(items.len() as u64).saturating_add(items.len().saturating_mul(3));
        self.reserve(max_bytes);
        self.write_usize_varint(items.len());
        let buffer: &mut Vec<u8> = self.get_mut_buffer();
        let old_len: usize = buffer.len();
        let mut dst: *mut u8 = unsafe { buffer.as_mut_ptr().add(old_len) };
        let start_ptr: *mut u8 = dst;
        let mut base: u16 = 0;
        for (idx, item) in items.iter().enumerate() {
            let value: u16 = get_value(item);
            let delta: u16 = if idx == 0 { value } else { value - base };
            base = value;
            unsafe {
                if delta < 0x80 {
                    dst.write(delta as u8);
                    dst = dst.add(1);
                } else if delta < 0x4000 {
                    dst.write(((delta as u8) & LOW_7_MASK) | CONT_BIT);
                    dst.add(1).write((delta >> SHIFT_STEP) as u8);
                    dst = dst.add(2);
                } else {
                    dst.write(((delta as u8) & LOW_7_MASK) | CONT_BIT);
                    dst.add(1)
                        .write((((delta >> SHIFT_STEP) as u8) & LOW_7_MASK) | CONT_BIT);
                    dst.add(2).write((delta >> (SHIFT_STEP * 2)) as u8);
                    dst = dst.add(3);
                }
            }
        }
        let written: usize = unsafe { dst.offset_from(start_ptr) as usize };
        // SAFETY: `buffer` had at least `items.len() * 3` spare capacity and `written <= items.len() * 3` bytes were written.
        unsafe {
            buffer.set_len(old_len + written);
        }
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
    pub(crate) const fn from_slice(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    /// Returns the number of unread bytes remaining.
    ///
    /// # Returns
    ///
    /// - `usize` - Remaining unread byte count.
    #[inline(always)]
    #[must_use]
    pub(crate) const fn remaining(&self) -> usize {
        let Self { data, offset }: &Self = self;
        data.len().saturating_sub(*offset)
    }

    /// Ensures the cursor has consumed the entire slice, returning `TrailingBytes` otherwise.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` at EOF or [`EngramError::TrailingBytes`].
    #[inline(always)]
    pub(crate) fn finish(&self) -> Result<(), EngramError> {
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
    /// - `Result<&'a [u8], EngramError>` - Borrowed slice or [`EngramError::UnexpectedEof`].
    pub(crate) fn read_exact(&mut self, count: usize) -> Result<&'a [u8], EngramError> {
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
    /// - `Result<u8, EngramError>` - Decoded byte or [`EngramError::UnexpectedEof`].
    #[inline(always)]
    pub(crate) fn read_u8(&mut self) -> Result<u8, EngramError> {
        let slice: &'a [u8] = self.read_exact(1)?;
        Ok(slice[0])
    }

    /// Reads a canonical boolean byte (`0` or `1`).
    ///
    /// # Returns
    ///
    /// - `Result<bool, EngramError>` - Decoded boolean or corruption/EOF error.
    #[inline(always)]
    pub(crate) fn read_bool(&mut self) -> Result<bool, EngramError> {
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
    /// - `Result<i8, EngramError>` - Decoded signed byte or EOF error.
    #[inline(always)]
    pub(crate) fn read_i8(&mut self) -> Result<i8, EngramError> {
        Ok(self.read_u8()? as i8)
    }

    /// Reads a fixed 2-byte little-endian `u16`.
    ///
    /// # Returns
    ///
    /// - `Result<u16, EngramError>` - Decoded integer or EOF error.
    #[inline(always)]
    pub(crate) fn read_u16_le(&mut self) -> Result<u16, EngramError> {
        let slice: &'a [u8] = self.read_exact(LEN_U16)?;
        Ok(u16::from_le_bytes([slice[0], slice[1]]))
    }

    /// Reads a fixed 4-byte little-endian `u32`.
    ///
    /// # Returns
    ///
    /// - `Result<u32, EngramError>` - Decoded integer or EOF error.
    #[inline(always)]
    pub(crate) fn read_u32_le(&mut self) -> Result<u32, EngramError> {
        let slice: &'a [u8] = self.read_exact(LEN_U32)?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    /// Reads a fixed 8-byte little-endian `u64`.
    ///
    /// # Returns
    ///
    /// - `Result<u64, EngramError>` - Decoded integer or EOF error.
    #[inline(always)]
    pub(crate) fn read_u64_le(&mut self) -> Result<u64, EngramError> {
        let slice: &'a [u8] = self.read_exact(LEN_U64)?;
        Ok(u64::from_le_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ]))
    }

    /// Reads a canonical unsigned LEB128 `u64`, rejecting truncation, overflow, and overlong encodings.
    ///
    /// # Returns
    ///
    /// - `Result<u64, EngramError>` - Decoded integer or EOF/corruption error.
    #[inline]
    pub(crate) fn read_u64_varint(&mut self) -> Result<u64, EngramError> {
        let data: &'a [u8] = self.get_data();
        let len: usize = data.len();
        let mut pos: usize = self.get_offset();
        if pos >= len {
            return Err(EngramError::UnexpectedEof);
        }
        let first: u8 = unsafe { *data.get_unchecked(pos) };
        pos += 1;
        if first < CONT_BIT {
            self.set_offset(pos);
            return Ok(u64::from(first));
        }
        let mut result: u64 = u64::from(first & LOW_7_MASK);
        let mut shift: u32 = SHIFT_STEP;
        loop {
            if pos >= len {
                return Err(EngramError::UnexpectedEof);
            }
            let byte: u8 = unsafe { *data.get_unchecked(pos) };
            pos += 1;
            let payload: u8 = byte & LOW_7_MASK;
            let has_more: bool = (byte & CONT_BIT) != 0;
            if shift == MAX_SHIFT_U64 && (has_more || payload > LAST_U64_BYTE) {
                return Err(EngramError::CorruptData(ERR_OVERFLOW.to_string()));
            }
            if !has_more && payload == 0 {
                return Err(EngramError::CorruptData(ERR_NON_CANONICAL.to_string()));
            }
            result |= u64::from(payload) << shift;
            if !has_more {
                self.set_offset(pos);
                return Ok(result);
            }
            shift += SHIFT_STEP;
        }
    }

    /// Reads a canonical unsigned LEB128 `u32`.
    ///
    /// # Returns
    ///
    /// - `Result<u32, EngramError>` - Decoded integer or overflow/EOF error.
    #[inline(always)]
    pub(crate) fn read_u32_varint(&mut self) -> Result<u32, EngramError> {
        let raw: u64 = self.read_u64_varint()?;
        u32::try_from(raw).map_err(|_| EngramError::CorruptData(ERR_OVERFLOW.to_string()))
    }

    /// Reads a canonical unsigned LEB128 `u16`.
    ///
    /// # Returns
    ///
    /// - `Result<u16, EngramError>` - Decoded integer or overflow/EOF error.
    #[inline(always)]
    pub(crate) fn read_u16_varint(&mut self) -> Result<u16, EngramError> {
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
    /// - `Result<usize, EngramError>` - Decoded bounded length or error.
    #[inline(always)]
    pub(crate) fn read_usize_varint(&mut self, max_len: usize) -> Result<usize, EngramError> {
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
    /// - `Result<i16, EngramError>` - Decoded signed 16-bit integer or error.
    #[inline(always)]
    pub(crate) fn read_i16_zigzag(&mut self) -> Result<i16, EngramError> {
        Ok(VarintCodec::decode_zigzag_i16(self.read_u16_varint()?))
    }

    /// Reads a zigzag-encoded LEB128 `i64`.
    ///
    /// # Returns
    ///
    /// - `Result<i64, EngramError>` - Decoded signed 64-bit integer or error.
    #[inline(always)]
    pub(crate) fn read_i64_zigzag(&mut self) -> Result<i64, EngramError> {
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
    /// - `Result<&'a [u8], EngramError>` - Borrowed payload slice or error.
    #[inline(always)]
    pub(crate) fn read_len_bytes(&mut self, max_len: usize) -> Result<&'a [u8], EngramError> {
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
    /// - `Result<String, EngramError>` - Validated UTF-8 string or [`EngramError::InvalidUtf8`]/EOF/limit error.
    pub(crate) fn read_str(&mut self, max_len: usize) -> Result<String, EngramError> {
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
    /// - `Result<Vec<u16>, EngramError>` - Strictly ascending decoded `u16` values or error.
    pub(crate) fn read_delta_u16(
        &mut self,
        max_len: usize,
        limit: u32,
    ) -> Result<Vec<u16>, EngramError> {
        let count: usize = self.read_usize_varint(max_len)?;
        let data: &'a [u8] = self.get_data();
        let data_len: usize = data.len();
        let mut pos: usize = self.get_offset();
        if count > data_len.saturating_sub(pos) {
            return Err(EngramError::UnexpectedEof);
        }
        let mut out: Vec<u16> = Vec::with_capacity(count.min(MAX_INITIAL_CAPACITY));
        let mut current: u16 = 0;
        for idx in 0..count {
            let delta: u16 = if pos + 1 < data_len {
                let b0: u8 = unsafe { *data.get_unchecked(pos) };
                if b0 < CONT_BIT {
                    pos += 1;
                    u16::from(b0)
                } else {
                    let b1: u8 = unsafe { *data.get_unchecked(pos + 1) };
                    if b1.wrapping_sub(1) < CONT_BIT - 1 {
                        pos += 2;
                        u16::from(b0 & LOW_7_MASK) | (u16::from(b1) << SHIFT_STEP)
                    } else {
                        self.set_offset(pos);
                        let val: u16 = self.read_u16_varint()?;
                        pos = self.get_offset();
                        val
                    }
                }
            } else {
                self.set_offset(pos);
                let val: u16 = self.read_u16_varint()?;
                pos = self.get_offset();
                val
            };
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
        self.set_offset(pos);
        Ok(out)
    }
}
