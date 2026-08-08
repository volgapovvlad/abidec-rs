use crate::hexutil::to_hex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbiType {
    Uint(u16),
    Int(u16),
    Address,
    Bool,
    FixedBytes(usize),
}

impl AbiType {
    pub fn parse(input: &str) -> Result<Self, String> {
        let value = input.trim();
        match value {
            "address" => return Ok(Self::Address),
            "bool" => return Ok(Self::Bool),
            "uint" => return Ok(Self::Uint(256)),
            "int" => return Ok(Self::Int(256)),
            _ => {}
        }
        if let Some(rest) = value.strip_prefix("uint") {
            return Ok(Self::Uint(parse_bits(rest, "uint")?));
        }
        if let Some(rest) = value.strip_prefix("int") {
            return Ok(Self::Int(parse_bits(rest, "int")?));
        }
        if let Some(rest) = value.strip_prefix("bytes") {
            return Ok(Self::FixedBytes(parse_bytes_width(rest)?));
        }
        Err(format!("unsupported abi type: {value}"))
    }

    pub fn as_str(&self) -> String {
        match self {
            Self::Uint(bits) => format!("uint{bits}"),
            Self::Int(bits) => format!("int{bits}"),
            Self::Address => String::from("address"),
            Self::Bool => String::from("bool"),
            Self::FixedBytes(width) => format!("bytes{width}"),
        }
    }
}

fn parse_bits(rest: &str, name: &str) -> Result<u16, String> {
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("{name} width must be a number"));
    }
    let bits: u16 = rest.parse().map_err(|_| format!("{name} width is out of range"))?;
    if bits < 8 || bits > 256 || bits % 8 != 0 {
        return Err(format!("{name} width must be 8..256 in steps of 8"));
    }
    Ok(bits)
}

fn parse_bytes_width(rest: &str) -> Result<usize, String> {
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(String::from("bytesN width must be a number"));
    }
    let width: usize = rest.parse().map_err(|_| String::from("bytesN width is out of range"))?;
    if width == 0 || width > 32 {
        return Err(String::from("bytesN width must be 1..32"));
    }
    Ok(width)
}

pub fn decode_static(types: &[AbiType], data: &[u8]) -> Result<Vec<String>, String> {
    let expected = types.len() * 32;
    if data.len() != expected {
        return Err(format!("expected {expected} bytes for {} values, got {}", types.len(), data.len()));
    }
    let mut values = Vec::with_capacity(types.len());
    for (index, abi_type) in types.iter().enumerate() {
        let start = index * 32;
        let word = &data[start..start + 32];
        let value = decode_word(abi_type, word)
            .map_err(|error| format!("word {index} ({}): {error}", abi_type.as_str()))?;
        values.push(value);
    }
    Ok(values)
}

fn decode_word(abi_type: &AbiType, word: &[u8]) -> Result<String, String> {
    let fixed: &[u8; 32] = word.try_into().map_err(|_| String::from("word must be 32 bytes"))?;
    match abi_type {
        AbiType::Uint(bits) => decode_uint(*bits, fixed),
        AbiType::Int(bits) => decode_int(*bits, fixed),
        AbiType::Address => decode_address(fixed),
        AbiType::Bool => decode_bool(fixed),
        AbiType::FixedBytes(width) => decode_fixed_bytes(*width, fixed),
    }
}

fn decode_uint(bits: u16, word: &[u8; 32]) -> Result<String, String> {
    let width = (bits / 8) as usize;
    let start = 32 - width;
    if word[..start].iter().any(|byte| *byte != 0) {
        return Err(format!("uint{bits} has non-zero padding"));
    }
    Ok(decimal_from_be(&word[start..]))
}

fn decode_int(bits: u16, word: &[u8; 32]) -> Result<String, String> {
    let width = (bits / 8) as usize;
    let start = 32 - width;
    let negative = word[start] & 0x80 != 0;
    let fill = if negative { 0xff } else { 0x00 };
    if word[..start].iter().any(|byte| *byte != fill) {
        return Err(format!("int{bits} has invalid sign extension"));
    }
    if !negative {
        return Ok(decimal_from_be(word));
    }
    let mut magnitude = *word;
    for byte in magnitude.iter_mut() {
        *byte = !*byte;
    }
    add_one(&mut magnitude);
    Ok(format!("-{}", decimal_from_be(&magnitude)))
}

fn decode_address(word: &[u8; 32]) -> Result<String, String> {
    if word[..12].iter().any(|byte| *byte != 0) {
        return Err(String::from("address has non-zero padding"));
    }
    Ok(format!("0x{}", to_hex(&word[12..])))
}

fn decode_bool(word: &[u8; 32]) -> Result<String, String> {
    if word[..31].iter().any(|byte| *byte != 0) {
        return Err(String::from("bool has non-zero padding"));
    }
    match word[31] {
        0 => Ok(String::from("false")),
        1 => Ok(String::from("true")),
        _ => Err(String::from("bool must be 0 or 1")),
    }
}

fn decode_fixed_bytes(width: usize, word: &[u8; 32]) -> Result<String, String> {
    if word[width..].iter().any(|byte| *byte != 0) {
        return Err(format!("bytes{width} has non-zero right padding"));
    }
    Ok(format!("0x{}", to_hex(&word[..width])))
}

fn decimal_from_be(bytes: &[u8]) -> String {
    let mut digits = vec![0u8];
    for byte in bytes {
        let mut carry = *byte as u32;
        for digit in digits.iter_mut() {
            let value = (*digit as u32) * 256 + carry;
            *digit = (value % 10) as u8;
            carry = value / 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    digits.iter().rev().map(|digit| char::from(b'0' + *digit)).collect()
}

fn add_one(bytes: &mut [u8; 32]) {
    for index in (0..32).rev() {
        let (value, carry) = bytes[index].overflowing_add(1);
        bytes[index] = value;
        if !carry {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word_with_last(byte: u8) -> [u8; 32] {
        let mut word = [0u8; 32];
        word[31] = byte;
        word
    }

    #[test]
    fn parses_aliases_and_widths() {
        assert_eq!(AbiType::parse("uint").unwrap(), AbiType::Uint(256));
        assert_eq!(AbiType::parse("int24").unwrap(), AbiType::Int(24));
        assert_eq!(AbiType::parse("bytes4").unwrap(), AbiType::FixedBytes(4));
        assert!(AbiType::parse("string").is_err());
        assert!(AbiType::parse("uint7").is_err());
        assert!(AbiType::parse("bytes33").is_err());
    }

    #[test]
    fn decodes_unsigned_values() {
        let mut word = [0u8; 32];
        word[31] = 42;
        assert_eq!(decode_uint(256, &word).unwrap(), "42");
        assert_eq!(decode_uint(8, &word).unwrap(), "42");
    }

    #[test]
    fn decodes_signed_values() {
        let mut minus_one = [0xffu8; 32];
        assert_eq!(decode_int(256, &minus_one).unwrap(), "-1");
        minus_one[31] = 0x80;
        assert_eq!(decode_int(8, &minus_one).unwrap(), "-128");
        let positive = word_with_last(7);
        assert_eq!(decode_int(8, &positive).unwrap(), "7");
    }

    #[test]
    fn decodes_address_bool_and_bytes() {
        let mut address_word = [0u8; 32];
        address_word[31] = 1;
        assert_eq!(decode_address(&address_word).unwrap(), "0x0000000000000000000000000000000000000001");
        assert_eq!(decode_bool(&word_with_last(1)).unwrap(), "true");
        let mut bytes_word = [0u8; 32];
        bytes_word[0] = 0xde;
        bytes_word[1] = 0xad;
        assert_eq!(decode_fixed_bytes(2, &bytes_word).unwrap(), "0xdead");
    }

    #[test]
    fn rejects_bad_padding_and_lengths() {
        let mut bad_uint = [0u8; 32];
        bad_uint[0] = 1;
        assert!(decode_uint(8, &bad_uint).is_err());
        assert!(decode_bool(&word_with_last(2)).is_err());
        let types = [AbiType::Uint(256), AbiType::Bool];
        assert!(decode_static(&types, &[0u8; 31]).is_err());
    }
}
