use super::*;

impl TestCrc {
    pub(super) fn checksum_pair(first: &[u8], second: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &byte in first.iter().chain(second.iter()) {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask: u32 = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        crc ^ 0xFFFF_FFFF
    }
}

impl TestWriter {
    pub(super) fn empty() -> Self {
        Self { buffer: Vec::new() }
    }

    pub(super) fn with_capacity(capacity: usize) -> Self {
        Self {
            buffer: Vec::with_capacity(capacity),
        }
    }

    pub(super) fn get_buffer(&self) -> &[u8] {
        &self.buffer
    }

    pub(super) fn into_bytes(self) -> Vec<u8> {
        self.buffer
    }

    pub(super) fn write_u8(&mut self, value: u8) {
        self.buffer.push(value);
    }

    pub(super) fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    pub(super) fn write_i8(&mut self, value: i8) {
        self.write_u8(value as u8);
    }

    pub(super) fn write_u16_le(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub(super) fn write_u32_le(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub(super) fn write_u64_le(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub(super) fn write_bytes(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    pub(super) fn write_u64_varint(&mut self, mut value: u64) {
        loop {
            let mut byte: u8 = (value as u8) & 0x7F;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
                self.buffer.push(byte);
            } else {
                self.buffer.push(byte);
                break;
            }
        }
    }

    pub(super) fn write_u32_varint(&mut self, value: u32) {
        self.write_u64_varint(u64::from(value));
    }

    pub(super) fn write_u16_varint(&mut self, value: u16) {
        self.write_u64_varint(u64::from(value));
    }

    pub(super) fn write_usize_varint(&mut self, value: usize) {
        self.write_u64_varint(value as u64);
    }

    pub(super) fn write_i16_zigzag(&mut self, value: i16) {
        self.write_u16_varint(((value << 1) ^ (value >> 15)) as u16);
    }

    pub(super) fn write_i64_zigzag(&mut self, value: i64) {
        self.write_u64_varint(((value << 1) ^ (value >> 63)) as u64);
    }

    pub(super) fn write_delta_u16(&mut self, values: &[u16], _limit: u32) -> Result<(), ()> {
        self.write_usize_varint(values.len());
        let mut base: u16 = 0;
        for (idx, &value) in values.iter().enumerate() {
            let delta: u16 = if idx == 0 { value } else { value - base };
            self.write_u16_varint(delta);
            base = value;
        }
        Ok(())
    }
}

impl<'a> TestReader<'a> {
    pub(super) fn from_slice(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    pub(super) fn read_u64_varint(&mut self) -> Result<u64, ()> {
        let mut result: u64 = 0;
        let mut shift: u32 = 0;
        loop {
            let byte: u8 = *self.data.get(self.offset).ok_or(())?;
            self.offset += 1;
            result |= u64::from(byte & 0x7F) << shift;
            if (byte & 0x80) == 0 {
                return Ok(result);
            }
            shift += 7;
        }
    }

    pub(super) fn read_u32_varint(&mut self) -> Result<u32, ()> {
        Ok(self.read_u64_varint()? as u32)
    }

    pub(super) fn read_usize_varint(&mut self, _max_len: usize) -> Result<usize, ()> {
        Ok(self.read_u64_varint()? as usize)
    }

    pub(super) fn read_u64_le(&mut self) -> Result<u64, ()> {
        let slice: &[u8] = self.data.get(self.offset..self.offset + 8).ok_or(())?;
        self.offset += 8;
        Ok(u64::from_le_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ]))
    }

    pub(super) fn read_delta_u16(&mut self, _max_len: usize, _limit: u32) -> Result<Vec<u16>, ()> {
        let count: usize = self.read_usize_varint(0)?;
        let mut out: Vec<u16> = Vec::with_capacity(count);
        let mut current: u16 = 0;
        for idx in 0..count {
            let delta: u16 = self.read_u64_varint()? as u16;
            current = if idx == 0 { delta } else { current + delta };
            out.push(current);
        }
        Ok(out)
    }
}
