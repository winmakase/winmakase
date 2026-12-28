//! What a monitor says of itself: VESA's EDID, of which the first 128 bytes are enough.

/// What tells one monitor from another. Read as Hyprland reads it, because Omarchy
/// remembers a monitor by these three.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Identity {
    /// Three letters.
    pub make: String,
    pub model: String,
    /// Empty when the monitor has none, as many do.
    pub serial: String,
}

const HEADER: [u8; 8] = [0, 255, 255, 255, 255, 255, 255, 0];
/// The texts that say what the model is called and what the serial number is.
const NAME: u8 = 0xFC;
const SERIAL: u8 = 0xFF;

pub(crate) fn identity(edid: &[u8]) -> Option<Identity> {
    let block: &[u8; 128] = edid.first_chunk()?;
    if block[..8] != HEADER {
        return None;
    }
    let id = u16::from_be_bytes([block[8], block[9]]);
    let letter = |shift: u16| char::from(b'@' + (id >> shift & 31) as u8);
    let product = u16::from_le_bytes([block[10], block[11]]);
    let number = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
    let text = |tag: u8| {
        let (parts, _) = block[54..126].as_chunks::<18>();
        let is = |part: &&[u8; 18]| part[..3] == [0; 3] && part[3] == tag;
        let found = parts.iter().find(is)?;
        let text = String::from_utf8_lossy(&found[5..]);
        let text = text.split('\n').next()?.trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    let number = (number != 0).then(|| format!("0x{number:08X}"));
    Some(Identity {
        make: [letter(10), letter(5), letter(0)].iter().collect(),
        model: text(NAME).unwrap_or_else(|| format!("0x{product:04X}")),
        serial: text(SERIAL).or(number).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up monitor. The places are from VESA's standard, E-EDID 1.4.
    fn edid(number: u32, texts: &[&[u8; 18]]) -> [u8; 128] {
        let mut block = [0; 128];
        block[..8].copy_from_slice(&HEADER);
        // A, C and M as 1, 3 and 13 in five bits each, highest first.
        block[8..10].copy_from_slice(&(1u16 << 10 | 3 << 5 | 13).to_be_bytes());
        block[10..12].copy_from_slice(&0x0A2Bu16.to_le_bytes());
        block[12..16].copy_from_slice(&number.to_le_bytes());
        // The first of the four parts is a timing on every real monitor.
        block[54..58].copy_from_slice(&[0x56, 0x5E, 0, 0xFC]);
        for (at, text) in texts.iter().enumerate() {
            block[72 + 18 * at..][..18].copy_from_slice(*text);
        }
        block
    }

    #[test]
    fn a_monitor_is_known_by_its_own_words_and_else_by_its_numbers() {
        let name = b"\0\0\0\xFC\0Wide 34\n     ";
        let serial = b"\0\0\0\xFF\0AC-0042\n     ";
        let blank = b"\0\0\0\xFF\0\n            ";
        for (block, model, number) in [
            (edid(7, &[serial, name]), "Wide 34", "AC-0042"),
            (edid(7, &[name, blank]), "Wide 34", "0x00000007"),
            (edid(0, &[name]), "Wide 34", ""),
            (edid(0, &[]), "0x0A2B", ""),
        ] {
            let known = identity(&block).expect("a sound block");
            assert_eq!(
                (&*known.make, &*known.model, &*known.serial),
                ("ACM", model, number)
            );
        }
        assert_eq!(identity(&edid(7, &[name])[..127]), None);
        assert_eq!(identity(&[0; 128]), None);
    }
}
