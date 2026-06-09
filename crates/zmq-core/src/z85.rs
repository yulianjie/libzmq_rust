const Z85_ENCODER: &[u8; 85] =
    b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-:+=^!/*?&<>()[]{}@%$#";

const Z85_DECODER: [u8; 128] = {
    let mut table = [0xFFu8; 128];
    let mut i = 0u8;
    while i < 85 {
        table[Z85_ENCODER[i as usize] as usize] = i;
        i += 1;
    }
    table
};

pub fn z85_encode(data: &[u8]) -> Option<String> {
    if data.len() % 4 != 0 {
        return None;
    }

    let mut result = String::with_capacity(data.len() / 4 * 5);
    for chunk in data.chunks_exact(4) {
        let mut value: u32 =
            (chunk[0] as u32) << 24 | (chunk[1] as u32) << 16 | (chunk[2] as u32) << 8 | chunk[3] as u32;

        let mut encoded = [0u8; 5];
        for j in (0..5).rev() {
            encoded[j] = Z85_ENCODER[(value % 85) as usize];
            value /= 85;
        }
        result.push_str(std::str::from_utf8(&encoded).unwrap());
    }
    Some(result)
}

pub fn z85_decode(encoded: &str) -> Option<Vec<u8>> {
    let bytes = encoded.as_bytes();
    if bytes.len() % 5 != 0 {
        return None;
    }

    let mut result = Vec::with_capacity(bytes.len() / 5 * 4);
    for chunk in bytes.chunks_exact(5) {
        let mut value: u32 = 0;
        for &b in chunk {
            if b >= 128 {
                return None;
            }
            let d = Z85_DECODER[b as usize];
            if d == 0xFF {
                return None;
            }
            value = value * 85 + d as u32;
        }
        result.push((value >> 24) as u8);
        result.push((value >> 16) as u8);
        result.push((value >> 8) as u8);
        result.push(value as u8);
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_z85_encode_decode_roundtrip() {
        let data: Vec<u8> = (0..32).collect();
        let encoded = z85_encode(&data).unwrap();
        let decoded = z85_decode(&encoded).unwrap();
        assert_eq!(data, decoded);
    }

    #[test]
    fn test_z85_known_vector() {
        let data = [0x86, 0x4F, 0xD2, 0x6F, 0xB5, 0x59, 0xF7, 0x5B];
        let encoded = z85_encode(&data).unwrap();
        assert_eq!(encoded, "HelloWorld");
        let decoded = z85_decode("HelloWorld").unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_z85_invalid_length_encode() {
        assert!(z85_encode(&[1, 2, 3]).is_none());
    }

    #[test]
    fn test_z85_invalid_length_decode() {
        assert!(z85_decode("Hello").is_some());
        assert!(z85_decode("Hell").is_none());
    }

    #[test]
    fn test_z85_invalid_char() {
        assert!(z85_decode("\"").is_none());
    }
}
