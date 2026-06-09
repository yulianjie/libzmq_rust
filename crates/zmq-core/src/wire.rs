#[inline]
pub fn put_u8(buf: &mut [u8], offset: usize, val: u8) {
    buf[offset] = val;
}

#[inline]
pub fn get_u8(buf: &[u8], offset: usize) -> u8 {
    buf[offset]
}

#[inline]
pub fn put_u16(buf: &mut [u8], offset: usize, val: u16) {
    buf[offset..offset + 2].copy_from_slice(&val.to_be_bytes());
}

#[inline]
pub fn get_u16(buf: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([buf[offset], buf[offset + 1]])
}

#[inline]
pub fn put_u32(buf: &mut [u8], offset: usize, val: u32) {
    buf[offset..offset + 4].copy_from_slice(&val.to_be_bytes());
}

#[inline]
pub fn get_u32(buf: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

#[inline]
pub fn put_u64(buf: &mut [u8], offset: usize, val: u64) {
    buf[offset..offset + 8].copy_from_slice(&val.to_be_bytes());
}

#[inline]
pub fn get_u64(buf: &[u8], offset: usize) -> u64 {
    u64::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
        buf[offset + 4],
        buf[offset + 5],
        buf[offset + 6],
        buf[offset + 7],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_u8_roundtrip() {
        let mut buf = [0u8; 4];
        put_u8(&mut buf, 0, 0xAB);
        assert_eq!(get_u8(&buf, 0), 0xAB);
    }

    #[test]
    fn test_u16_roundtrip() {
        let mut buf = [0u8; 4];
        put_u16(&mut buf, 0, 0x1234);
        assert_eq!(get_u16(&buf, 0), 0x1234);
        assert_eq!(buf[0], 0x12);
        assert_eq!(buf[1], 0x34);
    }

    #[test]
    fn test_u32_roundtrip() {
        let mut buf = [0u8; 8];
        put_u32(&mut buf, 0, 0xDEADBEEF);
        assert_eq!(get_u32(&buf, 0), 0xDEADBEEF);
    }

    #[test]
    fn test_u64_roundtrip() {
        let mut buf = [0u8; 16];
        put_u64(&mut buf, 0, 0x0102030405060708);
        assert_eq!(get_u64(&buf, 0), 0x0102030405060708);
    }
}
