//! Just enough of the PBO format to find and read files: the header, and
//! entries stored plain or LZSS-compressed.

use std::io::{Read, Seek, SeekFrom};

const VERS: u32 = 0x5665_7273;
const CPRS: u32 = 0x4370_7273;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    mime: u32,
    original_size: u32,
    data_size: u32,
    offset: u64,
}

/// The files of a PBO.
pub struct Pbo<R> {
    reader: R,
    /// Where the game has its files: `a3/language_f`
    pub prefix: Option<String>,
    pub entries: Vec<Entry>,
}

fn cstring(reader: &mut impl Read) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    let mut byte = [0u8];
    loop {
        reader.read_exact(&mut byte)?;
        if byte[0] == 0 {
            break;
        }
        bytes.push(byte[0]);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn u32le(reader: &mut impl Read) -> std::io::Result<u32> {
    let mut bytes = [0u8; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

impl<R: Read + Seek> Pbo<R> {
    /// Read the header.
    ///
    /// # Errors
    /// If the header can't be read.
    pub fn read(mut reader: R) -> std::io::Result<Self> {
        let mut headers = Vec::new();
        let mut prefix = None;
        loop {
            let name = cstring(&mut reader)?;
            let mime = u32le(&mut reader)?;
            let original_size = u32le(&mut reader)?;
            let _reserved = u32le(&mut reader)?;
            let _timestamp = u32le(&mut reader)?;
            let data_size = u32le(&mut reader)?;
            if name.is_empty() && mime == VERS {
                // header extensions: key/value strings up to an empty one
                loop {
                    let key = cstring(&mut reader)?;
                    if key.is_empty() {
                        break;
                    }
                    let value = cstring(&mut reader)?;
                    if key.eq_ignore_ascii_case("prefix") && !value.is_empty() {
                        prefix = Some(value.replace('\\', "/"));
                    }
                }
                continue;
            }
            if name.is_empty() {
                break;
            }
            headers.push((name, mime, original_size, data_size));
        }
        let mut offset = reader.stream_position()?;
        let entries = headers
            .into_iter()
            .map(|(name, mime, original_size, data_size)| {
                let entry = Entry {
                    name: name.replace('\\', "/"),
                    mime,
                    original_size,
                    data_size,
                    offset,
                };
                offset += u64::from(data_size);
                entry
            })
            .collect();
        Ok(Self {
            reader,
            prefix,
            entries,
        })
    }

    /// The contents of an entry.
    ///
    /// # Errors
    /// If it can't be read or decompressed.
    pub fn file(&mut self, entry: &Entry) -> std::io::Result<Vec<u8>> {
        self.reader.seek(SeekFrom::Start(entry.offset))?;
        let mut data = vec![0u8; entry.data_size as usize];
        self.reader.read_exact(&mut data)?;
        if entry.mime == CPRS && entry.original_size != entry.data_size && entry.original_size != 0
        {
            return lzss(&data, entry.original_size as usize).ok_or_else(|| {
                std::io::Error::other(format!("{}: bad compressed data", entry.name))
            });
        }
        Ok(data)
    }
}

/// BI's LZSS: a flag byte, then for each bit a literal byte (1) or a 2-byte
/// back reference (0): 12-bit distance, 4-bit length - 3.
#[must_use]
pub fn lzss(input: &[u8], out_len: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let mut i = 0;
    while out.len() < out_len {
        let flags = *input.get(i)?;
        i += 1;
        for bit in 0..8 {
            if out.len() >= out_len {
                break;
            }
            if flags & (1 << bit) != 0 {
                out.push(*input.get(i)?);
                i += 1;
            } else {
                let b1 = usize::from(*input.get(i)?);
                let b2 = usize::from(*input.get(i + 1)?);
                i += 2;
                let distance = b1 | ((b2 & 0xF0) << 4);
                let length = (b2 & 0x0F) + 3;
                for _ in 0..length {
                    if out.len() >= out_len {
                        break;
                    }
                    // before the start of the output: spaces
                    let byte = out.len().checked_sub(distance).map_or(b' ', |at| out[at]);
                    out.push(byte);
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn header(name: &str, mime: u32, original: u32, size: u32) -> Vec<u8> {
        let mut out = name.as_bytes().to_vec();
        out.push(0);
        for v in [mime, original, 0, 0, size] {
            out.extend(v.to_le_bytes());
        }
        out
    }

    #[test]
    fn reads_entries() {
        let mut pbo = header("", VERS, 0, 0);
        pbo.extend(b"prefix\0a3\\test\0\0");
        pbo.extend(header("a\\b.txt", 0, 0, 5));
        pbo.extend(header("stringtable.xml", 0, 0, 3));
        pbo.extend(header("", 0, 0, 0));
        pbo.extend(b"helloxml");
        let mut pbo = Pbo::read(Cursor::new(pbo)).expect("reads");
        assert_eq!(pbo.prefix.as_deref(), Some("a3/test"));
        assert_eq!(pbo.entries.len(), 2);
        assert_eq!(pbo.entries[0].name, "a/b.txt");
        let entry = pbo.entries[1].clone();
        assert_eq!(pbo.file(&entry).expect("reads"), b"xml");
    }

    #[test]
    fn decompresses() {
        // "abcabcabc": three literals, then a back reference of 6 bytes, distance 3
        let input = [0b0000_0111, b'a', b'b', b'c', 3, 6 - 3];
        assert_eq!(lzss(&input, 9).expect("valid"), b"abcabcabc");
    }
}
