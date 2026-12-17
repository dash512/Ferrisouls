//! This module handles anything to do with DCX compressed files. Includes type detection and de/compression functions.

use std::error::Error;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::{fmt, fs};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::fs::{File};

use zstd::{Decoder as ZstdDecoder, Encoder as ZstdEncoder};
use flate2::read::{DeflateDecoder, ZlibDecoder};
use flate2::write::{DeflateEncoder, ZlibEncoder};
use flate2::Compression as ZCompression;

use crate::errors::{BinaryReaderError, DCXError, FerrisoulsError};
use crate::oodle::{self, Oodle, Oodle26, Oodle28, Oodle29, OodleType, OodleSettings};
use crate::binary::{BinaryReader, BinaryWriter, IO};

pub use header_structs::*;


pub mod header_structs {
    use crate::errors::BinaryWriterError;
    use super::*;
     
     ///Info struct containing the variable fields in a DCX file's header
    pub struct DCXVersionInfo {
        pub compression_type: [u8; 4],
        pub version1: u32,
        pub version2: u32,
        pub version3: Option<u32>, // not constant for `DCX_EDGE`
        pub compression_level: Option<u8>, // not constant for `DCX_ZSTD`
        pub version5: u32,
        pub version6: u32,
        pub version7: u32,
    }
    
    impl PartialEq for DCXVersionInfo {
        fn eq(&self, other: &Self) -> bool {
            if self.compression_type != other.compression_type {
                return false;
            }
            if self.version1 != other.version1 {
                return false;
            }
            if self.version2 != other.version2 {
                return false;
            }

            if let (Some(a), Some(b)) = (self.version3, other.version3) {
                if a != b {
                    return false;
                }
            }

            if let (Some(a), Some(b)) = (self.compression_level, other.compression_level) {
                if a != b {
                    return false;
                }
            }

            if self.version5 != other.version5 {
                return false;
            }
            if self.version6 != other.version6 {
                return false;
            }
            if self.version7 != other.version7 {
                return false;
            }

            true
        }
    }
    
    impl Hash for DCXVersionInfo {
        fn hash<H: Hasher>(&self, state: &mut H) {
            "DCXVersionInfo".hash(state);
        }
    }
    
    //Debug implementation to format integers into hex strings
    impl fmt::Debug for DCXVersionInfo {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut debug = f.debug_struct("DCXVersionInfo");
            
            debug.field("compression_type", &format_args!("{}", String::from_utf8_lossy(&self.compression_type)));
            debug.field("version1", &format_args!("{:#x}", self.version1));
            debug.field("version2", &format_args!("{:#x}", self.version2));

            match self.version3 {
                Some(v) => debug.field("version3", &format_args!("Some({:#x})", v)),
                None => debug.field("version3", &None::<i32>),
            };

            match self.compression_level {
                Some(v) => debug.field("compression_level", &format_args!("Some({:#x})", v)),
                None => debug.field("compression_level", &None::<i32>),
            };

            debug.field("version5", &format_args!("{:#x}", self.version5));
            debug.field("version6", &format_args!("{:#x}", self.version6));
            debug.field("version7", &format_args!("{:#x}", self.version7));

            debug.finish()
        }
    }


    ///Early, abbreviated compression version (Demon's Souls only).
    pub struct DCPHeader {
        dcp: [u8; 4], // asserted b"DCP"
        dflt: [u8; 4], // asserted b"DFLT"
        unks: [u32; 6], // asserted [0x20, 0x9000000, 0, 0, 0, 0x10100]
        dcs: [u8; 4], // asserted b"DCS"
        pub decompressed_size: u32,
        pub compressed_size: u32,
    }
    
    impl DCPHeader {
        pub fn new(decompressed: u32, compressed: u32) -> Self {
            Self {
                dcp: *b"DCP\0",
                dflt: *b"DFLT",
                unks: [0x20, 0x9000000, 0, 0, 0, 0x10100],
                dcs: *b"DCS\0",
                decompressed_size: decompressed,
                compressed_size: compressed,
            }
        }

        pub fn compressed_size(&self) -> u32 {
            self.compressed_size
        }

        pub fn decompressed_size(&self) -> u32 {
            self.decompressed_size
        }

    }
    
    impl IO for DCPHeader {
        fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> {
            reader.assert_bytes(b"DCP\0")?;
            reader.assert_bytes(b"DFLT")?;
            let unks: Vec<u32> = reader.read_vec(6)?;
            reader.assert_bytes(b"DCS\0")?;

            let decompressed_size = reader.read_u32()?;
            let compressed_size = reader.read_u32()?;

            Ok(
                Self {
                    dcp: *b"DCP\0",
                    dflt: *b"DFLT", 
                    unks: 
                    *unks.as_array().unwrap(), 
                    dcs: *b"DCS\0", 
                    decompressed_size,
                    compressed_size, 
                }
            )  
        }

        fn to_writer(&mut self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
            writer.write_bytes(b"DCP\0")?;
            writer.write_bytes(b"DFLT")?;

            writer.write_u32(0x20u32)?;//unk1
            writer.write_u32(0x9000000u32)?;//unk2
            writer.write_u32(0u32)?;//unk3
            writer.write_u32(0u32)?;//unk4
            writer.write_u32(0u32)?;//unk5
            writer.write_u32(0x10100u32)?;//unk6

            writer.write_bytes(b"DCS\0")?;

            writer.write_u32(self.decompressed_size)?;
            writer.write_u32(self.compressed_size)?;

            debug_assert_eq!(writer.length(), 44);

            Ok(())
        }
    }

    /// Compression header (with variation in the `version` fields) in all FromSoft games after Demon's Souls.
    /// NOTE: Not asserting the five 'version' fields so that we can guess when a new format is available.
    pub struct DCXHeader {
        dcx: [u8; 4], // asserted b"DCX\0"
        version1: u32, // [0x10000, 0x11000]
        unk1: u32, // asserted 0x18
        unk2: u32, // asserted 0x24
        version2: u32, // [0x24, 0x44]
        version3: u32, //  [0x2C, 0x4C, `0x50 + chunk_count * 0x10` (DCX_EDGE)]
        dcs: [u8; 4], // asserted b"DCS\0"
        pub decompressed_size: u32,
        pub compressed_size: u32,
        dcp: [u8; 4], // asserted b"DCP\0"
        compression_type: [u8; 4], // asserted (b"ZSTD", b"EDGE", b"DFLT", b"KRAK")
        unk3: u32, // asserted 0x20
        compression_level: u8, // [6, 8, 9, variable (DCX_ZSTD)]
        _compression_level_pad: [u8; 3], // 3 * b"\0" padding
        version5: u32, // [0, 0x10000]
        version6: u32, // [0, 0xF000000]
        unk4: u32, // asserted 0
        version7: u32, // [0x10100, 0x101000]
    }
    
    impl DCXHeader {
        pub fn new(
            v1: u32,
            v2: u32,
            v3: u32,
            decompressed: u32,
            compressed: u32,
            compression_type: [u8; 4],
            compression_level: u8,
            v5: u32,
            v6: u32,
            v7: u32
            ) -> Self {

            Self {
                dcx: *b"DCX\0",
                version1: v1,
                unk1: 0x18,
                unk2: 0x24,
                version2: v2,
                version3: v3,
                dcs: *b"DCS\0",
                decompressed_size: decompressed,
                compressed_size: compressed,
                dcp: *b"DCP\0",
                compression_type: compression_type,
                unk3: 0x20,
                compression_level: compression_level,
                _compression_level_pad: *b"\0\0\0",
                version5: v5,
                version6: v6,
                unk4: 0u32,
                version7: v7,
            }
        }

        pub fn from_version_info(vinfo: DCXVersionInfo, compressed_size: u32, decompressed_size: u32, compression_level: Option<u8>) -> Self {
            DCXHeader::new(
                vinfo.version1,
                vinfo.version2,
                vinfo.version3.unwrap(),
                decompressed_size,
                compressed_size,
                vinfo.compression_type,
                compression_level.or(vinfo.compression_level).unwrap_or(0),
                vinfo.version5,
                vinfo.version6,
                vinfo.version7,
            )
        }

        ///Extract non-constant field values.
        pub fn get_version_info(&self) -> DCXVersionInfo {
            DCXVersionInfo {
                compression_type: self.compression_type,
                version1: self.version1,
                version2: self.version2,
                version3: Some(self.version3),
                compression_level: Some(self.compression_level),
                version5: self.version5,
                version6: self.version6,
                version7: self.version7,
            }
        } 
    
        pub fn compressed_size(&self) -> u32 {
            self.compressed_size
        }

        pub fn decompressed_size(&self) -> u32 {
            self.decompressed_size
        }
        
        pub fn compression_type(&self) -> [u8;4] {
            self.compression_type
        }
    }
    
    impl IO for DCXHeader {
        fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> {
            reader.assert_bytes(b"DCX\0")?;

            let version1 = reader.read_u32()?;
            reader.assert::<u32>(0x18)?; // unk1
            reader.assert::<u32>(0x24)?; // unk2
            let version2 = reader.read_u32()?;
            let version3 = reader.read_u32()?;

            reader.assert_bytes(b"DCS\0")?;

            let decompressed_size = reader.read_u32()?;
            let compressed_size = reader.read_u32()?;

            reader.assert_bytes(b"DCP\0")?;

            let compression_type: [u8;4] = reader.read_bytes(4)?
                .as_slice()
                .try_into()
                .unwrap();

            if !matches!(
                &compression_type,
                b"ZSTD" | b"EDGE" | b"DFLT" | b"KRAK"
            ) {
                return Err(format!("Compression type `{:?}` is Invalid!", compression_type).into());
            }

            reader.assert::<u32>(0x20)?; //unk3

            let compression_level = reader.read_u8()?;
            reader.assert_bytes(b"\0\0\0")?; // compression level pad

            let version5 = reader.read_u32()?;
            let version6 = reader.read_u32()?;
            reader.assert::<u32>(0u32)?; // unk4
            let version7 = reader.read_u32()?;

            Ok(Self::new(
                version1,
                version2,
                version3,
                decompressed_size,
                compressed_size,
                compression_type,
                compression_level,
                version5,
                version6,
                version7
            ))
        }

        // Expects a 68 byte header from a file, which is then parsed into a DCXHeader instance
        fn from_bytes(buffer: &[u8]) -> Result<Self, BinaryReaderError> {
            if buffer.len() < 68 {
                return Err("Invalid Header Size!".into());
            }
            Self::from_reader(&mut BinaryReader::new(buffer, true, false))
        }

        fn from_file(path: &Path) -> Result<Self, BinaryReaderError> {
            let mut file = File::open(path)?;

            let mut buffer = [0u8; 68];
            file.read_exact(&mut buffer)?;

            Self::from_bytes(&buffer)
        }

        fn to_writer(&mut self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
            writer.write_bytes(b"DCX\0")?;

            writer.write_u32(self.version1)?;
            writer.write_u32(0x18u32)?;
            writer.write_u32(0x24u32)?;
            writer.write_u32(self.version2)?;
            writer.write_u32(self.version3)?;

            writer.write_bytes(b"DCS\0")?;

            writer.write_u32(self.decompressed_size as u32)?;
            writer.write_u32(self.compressed_size as u32)?;

            writer.write_bytes(b"DCP\0")?;
            writer.write_bytes(&self.compression_type)?;

            writer.write_u32(0x20u32)?;

            writer.write_u8(self.compression_level)?;
            writer.write_bytes(&self._compression_level_pad)?;

            writer.write_u32(self.version5)?;
            writer.write_u32(self.version6)?;
            writer.write_u32(0u32)?;
            writer.write_u32(self.version7)?;

            debug_assert_eq!(writer.length(), 68);

            Ok(())
        }

    }
    
    impl fmt::Debug for DCXHeader {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut debug = f.debug_struct("DCXHeader");
            debug.field("Compressed Size", &self.compressed_size());
            debug.field("Uncompressed Size", &self.decompressed_size());
            debug.field("Version Info", &self.get_version_info());

            debug.finish()
        }
    }
    
    impl fmt::Display for DCXHeader {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{:#?}", self)
        }
    }


    pub struct DCXEdgeSubheader {
        dca: [u8; 4], // asserted b"DCA\0"
        pub dca_size: u32,
        egdt: [u8; 4], // asserted b"EgdT"
        unk1: u32, // asserted 0x10100
        unk2: u32, // asserted 0x24
        unk3: u32, // asserted 0x10
        unk4: u32, // asserted 0x10000
        pub last_block_decompressed_size: u32,
        pub egdt_size: u32,
        pub chunk_count: u32,
        unk5: u32, // asserted 0x100000
    }
    
    impl DCXEdgeSubheader {
        pub fn new(dca_size: u32, last_block_size: u32, egdt_size: u32, chunk_count: u32) -> Self {
            Self {
                dca: *b"DCA\0",
                dca_size: dca_size,
                egdt: *b"EgdT",
                unk1: 0x10100,
                unk2: 0x24,
                unk3: 0x10,
                unk4: 0x10000,
                last_block_decompressed_size: last_block_size,
                egdt_size: egdt_size,
                chunk_count: chunk_count,
                unk5: 0x100000,
            }
        }
    }
    
    impl IO for DCXEdgeSubheader {
        fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> {
            reader.assert_bytes(b"DCA\0")?;
            
            let dca_size = reader.read_u32()?;

            reader.assert_bytes(b"EgdT")?;

            reader.assert(0x10100u32)?; // unk1
            reader.assert(0x24u32)?; // unk2
            reader.assert(0x10u32)?; // unk3
            reader.assert(0x10000u32)?; // unk4

            let last_block_size = reader.read_u32()?;
            let egdt_size = reader.read_u32()?;
            let chunk_count = reader.read_u32()?;

            reader.assert(0x100000u32)?; // unk5

            Ok(Self::new(dca_size, last_block_size, egdt_size, chunk_count))
        }

        fn to_writer(&mut self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
            writer.write_bytes(b"DCA\0")?;

            writer.write_u32(self.dca_size)?;
            writer.write_bytes(b"EgdT")?;

            writer.write_u32(0x10100u32)?;//unk1
            writer.write_u32(0x24u32)?;//unk2
            writer.write_u32(0x10u32)?;//unk3
            writer.write_u32(0x10000u32)?;//unk4

            writer.write_u32(self.last_block_decompressed_size)?;
            writer.write_u32(self.egdt_size)?;
            writer.write_u32(self.chunk_count)?;

            writer.write_u32(0x100000u32)?;//unk5

            debug_assert_eq!(writer.length(), 44);

            Ok(())
        }
    }

}

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DCXType {
    Unknown = -1, // could not be detected
    ///No compression
    Null = 0,
    ///Not DCX, supported anyway.
    Zlib = 1,
    /// DCP header, chunked deflate compression. Used in ACE:R TPFs.
    DCP_EDGE = 2, 
    /// DCP header, deflate compression. Used in DeS test maps.
    DCP_DFLT = 3, 
    /// DCX header, chunked deflate compression. Primarily used in DeS.
    DCX_EDGE = 4, 
    /// DCX header, deflate compression. Primarily used in DS1 and DS2.
    DCX_DFLT_10000_24_9 = 5, // DCX header, deflate compression. Primarily used in DS1 and DS2.
    /// DCX header, deflate compression. Primarily used in BB and DS3.
    DCX_DFLT_10000_44_9 = 6,
    /// DCX header, deflate compression. Used for the backup regulation in DS3 save files.
    DCX_DFLT_11000_44_8 = 7, 
    /// DCX header, deflate compression. Used in Sekiro.
    DCX_DFLT_11000_44_9 = 8, 
    /// DCX header, deflate compression. Used in old ER regulation.
    DCX_DFLT_11000_44_9_15 = 9, 
    /// DCX header, Oodle compression. Used in Sekiro and Elden Ring.
    DCX_KRAK = 10, 
    /// ZSTD compression. Used in new ER regulation.
    DCX_ZSTD = 11, 
}

impl DCXType {
    pub fn has_dcx_extension(&self) -> bool {
        (*self as i32) >= 2
    }

    pub fn detect_from_file(path: &Path) -> Result<Self, FerrisoulsError> {
        let mut file = File::open(path)?;
        
        let mut header = [0u8;68];
        file.read_exact(&mut header)?;

        Self::detect(
            &mut BinaryReader::new(&header, true, false)
        )
    }

    ///Takes first 68 bytes of a file (DCXHeader) and detects the DCXType.
    pub fn detect(reader: &mut BinaryReader) -> Result<Self, FerrisoulsError> {
        let magic = reader.read_bytes(4)?;

        if magic == b"DCP\0" {
            let dcx_fmt = reader.read_bytes(4)?;

            match dcx_fmt.as_slice() {
                b"DFLT" => return Ok(Self::DCP_DFLT),
                b"EDGE" => return Ok(Self::DCP_EDGE),
                _ => return Ok(Self::Unknown)
            }
        }

        if magic != b"DCX\0" {
            reader.set_position(0)?;
            let b0 = reader.read_u8()?;
            let b1 = reader.read_u8()?;

            if b0 == 0x78 && matches!(b1, 0x01 | 0x5E | 0x9C | 0xDA) {
                return Ok(Self::Zlib);
            }
            return Ok(Self::Unknown);// very unlikely to be DCX at this point - Grimrukh
        }

        reader.set_position(0)?;
        let header = DCXHeader::from_reader(reader)?;
        let header_vinfo = header.get_version_info();
        let dcx_type = DCXType::from_version_info(&header_vinfo);

        #[allow(irrefutable_let_patterns)]
        if let dcx = dcx_type.unwrap_or(Self::Unknown) {
            return Ok(dcx);
        }

        Ok(Self::Unknown) // just for transparency's sake
    }

    pub fn get_version_info(self) -> Option<DCXVersionInfo> {
        match self {
            DCXType::DCP_DFLT | DCXType::DCP_EDGE | DCXType::Zlib | DCXType::Null | DCXType::Unknown => None,

            DCXType::DCX_EDGE => {
                Some(DCXVersionInfo {
                    compression_type: *b"EDGE",
                    version1: 0x10000,
                    version2: 0x24,
                    version3: None,
                    compression_level: Some(9),
                    version5: 0x10000,
                    version6: 0,
                    version7: 0x100100,
                })
            },

            DCXType::DCX_DFLT_10000_24_9 => {
                Some(DCXVersionInfo {
                    compression_type: *b"DFLT",
                    version1: 0x10000,
                    version2: 0x24,
                    version3: Some(0x2C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100,
                })
            },

            DCXType::DCX_DFLT_10000_44_9 => {
                Some(DCXVersionInfo {
                    compression_type: *b"DFLT",
                    version1: 0x10000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                })
            },

            DCXType::DCX_DFLT_11000_44_8 => {
                Some(DCXVersionInfo {
                    compression_type: *b"DFLT",
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(8),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                })
            },

            DCXType::DCX_DFLT_11000_44_9 => {
                Some(DCXVersionInfo {
                    compression_type: *b"DFLT",
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                })
            },

            DCXType::DCX_DFLT_11000_44_9_15 => {
                Some(DCXVersionInfo {
                    compression_type: *b"DFLT",
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0xF000000,
                    version7: 0x010100
                })
            },

            DCXType::DCX_KRAK => {
                Some(DCXVersionInfo {
                    compression_type: *b"KRAK",
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(6),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                })
            },

            DCXType::DCX_ZSTD => {
                Some(DCXVersionInfo {
                    compression_type: *b"ZSTD",
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: None,
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                })
            }
        
        }
    }

    pub fn from_version_info(vinfo: &DCXVersionInfo) -> Option<Self> {
         match vinfo {
            DCXVersionInfo {
                    compression_type: [b'E', b'D', b'G', b'E'],
                    version1: 0x10000,
                    version2: 0x24,
                    version3: _,
                    compression_level: Some(9),
                    version5: 0x10000,
                    version6: 0,
                    version7: 0x100100,
            } => Some(DCXType::DCX_EDGE),

            DCXVersionInfo {
                    compression_type: [b'D', b'F', b'L', b'T'],
                    version1: 0x10000,
                    version2: 0x24,
                    version3: Some(0x2C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100,
            } => Some(DCXType::DCX_DFLT_10000_24_9),

            DCXVersionInfo {
                    compression_type: [b'D', b'F', b'L', b'T'],
                    version1: 0x10000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                } => Some(DCXType::DCX_DFLT_10000_44_9),

            DCXVersionInfo {
                    compression_type: [b'D', b'F', b'L', b'T'],
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(8),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                } => Some(DCXType::DCX_DFLT_11000_44_8),

            DCXVersionInfo {
                    compression_type: [b'D', b'F', b'L', b'T'],
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                } => Some(DCXType::DCX_DFLT_11000_44_9),

            DCXVersionInfo {
                    compression_type: [b'D', b'F', b'L', b'T'],
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0xF000000,
                    version7: 0x010100
                } => Some(DCXType::DCX_DFLT_11000_44_9_15),

            // evil variant discovered by cr1msonyokai (self proclaimed victim)
            DCXVersionInfo {
                    compression_type: [b'D', b'F', b'L', b'T'],
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0x15000000,
                    version7: 0x010100
                } => Some(DCXType::DCX_DFLT_11000_44_9_15),

            DCXVersionInfo {
                    compression_type: [b'K', b'R', b'A', b'K'],
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(6),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                } => Some(DCXType::DCX_KRAK),
            
            // added to handle how AC6 uses compression 9 instead of 6 for KRAK
            DCXVersionInfo {
                    compression_type: [b'K', b'R', b'A', b'K'],
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: Some(9),
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                } => Some(DCXType::DCX_KRAK),

            DCXVersionInfo {
                    compression_type: [b'Z', b'S', b'T', b'D'],
                    version1: 0x11000,
                    version2: 0x44,
                    version3: Some(0x4C),
                    compression_level: _,
                    version5: 0,
                    version6: 0,
                    version7: 0x010100
                } => Some(DCXType::DCX_ZSTD),
            _ => None      
        }
    }

}


#[derive(Debug)]
pub enum CompressSettings {
    ///Oodle (oo2core) compression from RAD game tools. Requires external Oodle DLL loaded.
    Oodle(OodleSettings),
    ///Zlib compression. Requires `DCXType` to distinguish variants, and compression level in the range `0u32..9u32`
    DFLT(DCXType, u32),
    ///Zstd compression. Requires compression level in the range `1i32..22i32`
    ZSTD(i32),
    ///Zlib compression.
    ZLIB,
    ///Deflate (Zlib) compression with DCP header. Requires compression level in the range `0u32..9u32`
    DCPDFLT(u32),
    ///Chunked deflate (Zlib) compression with a DCP header.
    DCPEDGE,
    ///Chunked deflate (Zlib) compression with a DCX header.
    DCXEDGE,
    ///No compression.
    Null,
    Unknown
}

impl CompressSettings {
    pub fn default(dcx_type: DCXType) -> Self {
        match dcx_type {
            DCXType::Null => Self::Null,
            DCXType::Unknown => Self::Unknown,
            DCXType::DCP_DFLT => Self::DCPDFLT(9),
            DCXType::DCP_EDGE => Self::DCPEDGE,
            DCXType::DCX_EDGE => Self::DCXEDGE,
            DCXType::DCX_ZSTD => Self::ZSTD(15),
            DCXType::DCX_DFLT_10000_24_9 => Self::DFLT(DCXType::DCX_DFLT_10000_24_9, 9),
            DCXType::DCX_DFLT_10000_44_9 => Self::DFLT(DCXType::DCX_DFLT_10000_44_9, 9),
            DCXType::DCX_DFLT_11000_44_8 => Self::DFLT(DCXType::DCX_DFLT_11000_44_8, 9),
            DCXType::DCX_DFLT_11000_44_9 => Self::DFLT(DCXType::DCX_DFLT_11000_44_9, 9),
            DCXType::DCX_DFLT_11000_44_9_15 => Self::DFLT(DCXType::DCX_DFLT_11000_44_9_15, 9),
            DCXType::DCX_KRAK => Self::Oodle(OodleSettings::KRAK),
            DCXType::Zlib => Self::ZLIB
        }
    }
    pub fn dcx_type(&self) -> DCXType {
        match self {
            Self::Unknown => DCXType::Unknown,
            Self::Null => DCXType::Null,
            Self::DCXEDGE => DCXType::DCX_EDGE,
            Self::DCPEDGE => DCXType::DCP_EDGE,
            Self::DCPDFLT(_) => DCXType::DCP_DFLT,
            Self::ZSTD(_) => DCXType::DCX_ZSTD,
            Self::Oodle(_) => DCXType::DCX_KRAK,
            Self::DFLT(d,_) => *d,
            Self::ZLIB => DCXType::Zlib
        }
    }
}


pub struct Decompress;
pub struct Compress;

impl Decompress {
    ///Decompresses raw bytes with Zlib. Expects no DCX magic or header. 
    pub fn zlib(stored: &[u8]) -> Result<Vec<u8>, BinaryReaderError> {
        let mut data = Vec::new();
        ZlibDecoder::new(stored)
            .read_to_end(&mut data)?;
        Ok(data) 
    }

    ///Special decompression handling for DCX_EDGE type.
    pub fn dcx_edge(mut reader: BinaryReader, header: DCXHeader) -> Result<Vec<u8>, FerrisoulsError> {
        let dca_start = reader.position() as u32;
        let subheader = DCXEdgeSubheader::from_reader(&mut reader)?;

        let hv3 = header
            .get_version_info().version3
            .ok_or(DCXError::invalid_data("Header has no `version3`."))?;

        if hv3 != 0x50 + subheader.chunk_count * 0x10 {
            return Err(DCXError::invalid_data(
                "DCX_EDGE header 'version3' field does not match expected value (0x50 + chunk_count * 0x10)."
            ).into());
        }

        let last_block = if subheader.last_block_decompressed_size == 0 {
            0x10000
        } else {
            subheader.last_block_decompressed_size
        };

        let expected_last_block = header.decompressed_size() % 0x10000;
        if last_block != 0x10000 && last_block != expected_last_block {
            return Err(DCXError::invalid_data(
                "DCX_EDGE subheader 'last_block_decompressed_size' does not match expected value."
            ).into());
        }

        if subheader.egdt_size != 0x24 + subheader.chunk_count * 0x10 {
            return Err(DCXError::invalid_data(
                "DCX_EDGE subheader 'egdt_size' does not match expected value."
            ).into());
        }

        let chunks_offset = dca_start
            .checked_add(subheader.dca_size)
            .ok_or(DCXError::invalid_data("DCX_EDGE chunk data offset overflowed."))?;

        let mut decompressed = Vec::with_capacity(header.decompressed_size() as usize);

        for i in 0..subheader.chunk_count {
            reader.assert::<u32>(0u32)?;

            let offset = reader.read_u32()?;
            let chunk_size = reader.read_u32()?;
            let is_compressed_int = reader.read_u32()?;

            if !matches!(is_compressed_int, 0 | 1) {
                return Err(DCXError::invalid_data("DCX_EDGE chunk 'is_compressed' field is not 0 or 1.").into());
            }

            let chunk_position = chunks_offset
                .checked_add(offset)
                .ok_or(DCXError::invalid_data("DCX_EDGE chunk offset overflowed."))?;

            let chunk = reader.get_bytes(chunk_position as u64, chunk_size as usize)?;

            let expected_decompressed_size = if i < subheader.chunk_count - 1 {
                0x10000usize
            } else {
                last_block as usize
            };

            if is_compressed_int == 0 {
                if chunk.len() != expected_decompressed_size {
                    return Err(DCXError::invalid_data(
                        "DCX_EDGE uncompressed chunk size does not match expected size."
                    ).into());
                }

                decompressed.extend_from_slice(&chunk);
                continue;
            }

            // Decompress using DEFLATE method. We use and flush a new Decompressor object for each chunk.
            // Decompressed chunks may occasionally be smaller than expected (0x10000 or final chunk size), so we pad as
            // necessary after each one. - Grimrukh
            let mut decompressed_chunk = Vec::with_capacity(expected_decompressed_size);

            DeflateDecoder::new(&chunk[..]).read_to_end(&mut decompressed_chunk)?;

            let decompressed_size = decompressed_chunk.len();

            if decompressed_size > expected_decompressed_size {
                return Err(DCXError::invalid_data(
                    "DCX_EDGE chunk decompressed to more data than expected."
                ).into());
            }

            if decompressed_size < expected_decompressed_size {
                decompressed_chunk.resize(expected_decompressed_size, 0);
            }

            decompressed.extend_from_slice(&decompressed_chunk);
        }

        if decompressed.len() != header.decompressed_size() as usize {
            return Err(DCXError::invalid_data(
                "Decompressed data length does not match expect value from header."
            ).into());
        }

        Ok(decompressed)
    }

    ///Special decompression handling for DCP_EDGE type.
    pub fn dcp_edge(mut reader: BinaryReader) -> Result<Vec<u8>, FerrisoulsError> {
        reader.assert_bytes(b"DCP\0")?;
        reader.assert_bytes(b"EDGE")?;
        reader.assert::<u32>(0x20)?;
        reader.assert::<u32>(0x9000000)?;
        reader.assert::<u32>(0x10000)?;
        reader.assert::<u32>(0)?;
        reader.assert::<u32>(0)?;
        reader.assert::<u32>(0x00100100)?;

        reader.assert_bytes(b"DCS\0")?;
        let decompressed_size = reader.read_u32()?;
        let compressed_size = reader.read_u32()?;
        reader.assert::<u32>(0)?;

        let data_start = reader.position() as u32;
        let dca_position = data_start
            .checked_add(compressed_size)
            .ok_or(DCXError::invalid_data("DCP_EDGE compressed size overflowed."))?;
        reader.set_position(dca_position as u64)?;

        reader.assert_bytes(b"DCA\0")?;
        let _dca_size = reader.read_u32()?;
        reader.assert_bytes(b"EgdT")?;
        reader.assert::<u32>(0x00010000)?;
        reader.assert::<u32>(0x20)?;
        reader.assert::<u32>(0x10)?;
        reader.assert::<u32>(0x10000)?;
        let egdt_size = reader.read_u32()?;
        let chunk_count = reader.read_u32()?;
        reader.assert::<u32>(0x100000)?;

        if egdt_size != 0x20 + chunk_count * 0x10 {
            return Err(DCXError::invalid_data(
                "DCP_EDGE EgdT size does not match expected value."
            ).into());
        }

        let mut decompressed = Vec::with_capacity(decompressed_size as usize);

        for _ in 0..chunk_count {
            reader.assert::<u32>(0u32)?;

            let offset = reader.read_u32()?;
            let chunk_size = reader.read_u32()?;
            let is_compressed_int = reader.read_u32()?;

            if !matches!(is_compressed_int, 0 | 1) {
                return Err(DCXError::invalid_data("DCP_EDGE chunk 'is_compressed' field is not 0 or 1.").into());
            }

            let chunk_position = data_start
                .checked_add(offset)
                .ok_or(DCXError::invalid_data("DCP_EDGE chunk offset overflowed."))?;

            let chunk = reader.get_bytes(chunk_position as u64, chunk_size as usize)?;

            let expected_decompressed_size = (decompressed_size as usize)
                .saturating_sub(decompressed.len())
                .min(0x10000);

            if is_compressed_int == 0 {
                if chunk.len() != expected_decompressed_size {
                    return Err(DCXError::invalid_data(
                        "DCP_EDGE uncompressed chunk size does not match expected size."
                    ).into());
                }

                decompressed.extend_from_slice(&chunk);
                continue;
            }

            let mut decompressed_chunk = Vec::with_capacity(expected_decompressed_size);

            DeflateDecoder::new(&chunk[..]).read_to_end(&mut decompressed_chunk)?;

            let chunk_decompressed_size = decompressed_chunk.len();

            if chunk_decompressed_size > expected_decompressed_size {
                return Err(DCXError::invalid_data(
                    "DCP_EDGE chunk decompressed to more data than expected."
                ).into());
            }

            if chunk_decompressed_size < expected_decompressed_size {
                decompressed_chunk.resize(expected_decompressed_size, 0);
            }

            decompressed.extend_from_slice(&decompressed_chunk);
        }

        if decompressed.len() != decompressed_size as usize {
            return Err(DCXError::invalid_data(
                "Decompressed data length does not match expect value from header."
            ).into());
        }

        Ok(decompressed)
    }

    ///Takes compressed raw bytes and returns decompressed bytes and DCXType.
    ///Returns unchanged with `DCXType::Null` if buffer doesn't begin with DCX magic.
    pub unsafe fn raw(raw_buffer: &[u8]) -> Result<(Vec<u8>, DCXType), FerrisoulsError> {
        let mut reader = BinaryReader::new(raw_buffer, true, false);

        let magic = raw_buffer.get(0..4).unwrap_or(&[]);
        let is_dcx = matches!(magic, b"DCX\0" | b"DCP\0");
        let is_zlib = raw_buffer.len() >= 2
            && raw_buffer[0] == 0x78
            && matches!(raw_buffer[1], 0x01 | 0x5E | 0x9C | 0xDA);

        if !is_dcx && !is_zlib {
            return Ok((raw_buffer.to_vec(), DCXType::Null));
        }

        let dcx_type = DCXType::detect(&mut reader)?;
        reader.set_position(0)?;

        match dcx_type {
            DCXType::Unknown => Err(DCXError::unsupported("Cannot decompress unknown DCX type.").into()),

            DCXType::Null => Ok((raw_buffer.to_vec(), dcx_type)),

            DCXType::Zlib => {
                let mut decoder = ZlibDecoder::new(raw_buffer);
                let mut decompressed = Vec::new();
                decoder.read_to_end(&mut decompressed)?;

                Ok((decompressed, dcx_type))
            }

            DCXType::DCP_EDGE => {
                let decompressed = Self::dcp_edge(reader)?;

                Ok((decompressed, dcx_type))
            }

            DCXType::DCP_DFLT => {

                let dcpheader = DCPHeader::from_reader(&mut reader)?;

                let compressed = reader.read_bytes(dcpheader.compressed_size() as usize)?;

                let mut decoder = ZlibDecoder::new(&compressed[..]);
                let mut decompressed = Vec::new();
                decoder.read_to_end(&mut decompressed)?;

                let decompressed_size = dcpheader.decompressed_size() as usize;

                if decompressed.len() != decompressed_size {
                    return Err(DCXError::invalid_data("Decompressed data length does not match expect value from header.").into());
                }

                Ok((decompressed, dcx_type))
            }

            DCXType::DCX_EDGE => {
                let dcxheader = DCXHeader::from_reader(&mut reader)?;
                let decompressed = Self::dcx_edge(reader, dcxheader)?;

                Ok((decompressed, dcx_type))
            }

            DCXType::DCX_KRAK => {
                let dcxheader = DCXHeader::from_reader(&mut reader)?;

                reader.assert_bytes(b"DCA\0")?;
                reader.assert::<u32>(8)?;

                let compressed_size = dcxheader.compressed_size() as usize;
                let decompressed_size = dcxheader.decompressed_size() as usize;

                let compressed = reader.read_bytes(compressed_size)?;

                let mut decompressed = vec![0u8; decompressed_size];

                unsafe { oodle::decompress(&compressed, &mut decompressed)?; }

                if decompressed.len() != decompressed_size {
                    return Err(DCXError::invalid_data(
                        "Decompressed data length does not match expect value from header."
                    ).into());
                }

                Ok((decompressed, dcx_type))
            }

            DCXType::DCX_ZSTD => {
                let dcxheader = DCXHeader::from_reader(&mut reader)?;

                reader.assert_bytes(b"DCA\0")?;
                reader.assert::<u32>(8)?;

                let compressed_size = dcxheader.compressed_size() as usize;
                let decompressed_size = dcxheader.decompressed_size() as usize;

                let compressed = reader.read_bytes(compressed_size)?;

                let mut decoder = ZstdDecoder::new(&compressed[..])?;
                let mut decompressed = Vec::with_capacity(decompressed_size);

                decoder.read_to_end(&mut decompressed)?;

                if decompressed.len() != decompressed_size {
                    return Err(DCXError::invalid_data(
                        "Decompressed data length does not match expect value from header."
                    ).into());
                }

                Ok((decompressed, dcx_type))
            }

            _ => { //deflate types
                let dcxheader = DCXHeader::from_reader(&mut reader)?;

                reader.assert_bytes(b"DCA\0")?;
                reader.assert::<u32>(8)?;

                let compressed = reader.read_bytes(dcxheader.compressed_size() as usize)?;
                let decompressed_size = dcxheader.decompressed_size() as usize;

                let mut decoder = ZlibDecoder::new(&compressed[..]);
                let mut decompressed = Vec::with_capacity(decompressed_size);

                decoder.read_to_end(&mut decompressed)?;

                if decompressed.len() != decompressed_size {
                    return Err(DCXError::invalid_data(
                        "Decompressed data length does not match expect value from header."
                    ).into());
                }

                Ok((decompressed, dcx_type))
            }
        }
    }

    pub unsafe fn file(path: &Path) -> Result<(Vec<u8>, DCXType), FerrisoulsError> {
        let mut file_data = Vec::new();
        File::open(path)?.read_to_end(&mut file_data)?;
        unsafe { Self::raw(&file_data) }
    }

}

impl Compress {
    ///Compresses raw bytes with Zlib. Does not include DCX magic or header. 
    pub fn zlib(raw_buffer: &[u8]) -> Result<Vec<u8>, FerrisoulsError> {
        let mut encoder = ZlibEncoder::new(Vec::new(), ZCompression::best());
        encoder.write_all(raw_buffer)?;
        Ok(encoder.finish()?)
    }

    ///Special compression handling for DCX_EDGE type.
    pub fn dcx_edge(raw_buffer: &[u8]) -> Result<Vec<u8>, FerrisoulsError> {
        let decompressed_size = raw_buffer.len();

        if decompressed_size == 0 {
            return Err(DCXError::invalid_data("Decompressed buffer is empty!").into());
        }

        let mut writer = BinaryWriter::default();

        let chunk_count = (decompressed_size + 0xFFFF) / 0x10000;
        let remainder = decompressed_size % 0x10000;
        let last_block_decompressed_size = if remainder == 0 {
            0x10000
        } else {
            remainder
        };

        let version_info = DCXType::DCX_EDGE
            .get_version_info()
            .unwrap();

        let mut header = DCXHeader::new(
            version_info.version1,
            version_info.version2,
            (0x50 + chunk_count * 0x10) as u32,
            decompressed_size as u32,
            0u32,
            version_info.compression_type,
            version_info.compression_level.unwrap(),
            version_info.version5,
            version_info.version6,
            version_info.version7,
        );

        writer.append(header.to_bytes()?);

        let dca_start = writer.position() as u32;

        let egdt_size = 0x10 * chunk_count + 0x24;
        let dca_size = egdt_size + 8;

        let mut subheader = DCXEdgeSubheader::new(
            dca_size as u32,
            remainder as u32,
            egdt_size as u32,
            chunk_count as u32,
        );

        writer.append(subheader.to_bytes()?);

        for i in 0..chunk_count {
            writer.write_u32(0)?;
            writer.reserve::<u32>(format!("offset{i}"))?;
            writer.reserve::<u32>(format!("size{i}"))?;
            writer.reserve::<u32>(format!("is_compressed{i}"))?;
        }

        let data_start = writer.position();
        let mut compressed_size = 0usize;

        for i in 0..chunk_count {
            let decompressed_chunk_size = if i < chunk_count - 1 {
                0x10000
            } else {
                last_block_decompressed_size
            };

            let raw_offset = i * 0x10000;
            let decompressed_chunk =
                &raw_buffer[raw_offset..raw_offset + decompressed_chunk_size];

            let mut encoder = DeflateEncoder::new(Vec::new(), ZCompression::best());
            encoder.write_all(decompressed_chunk)?;
            let chunk = encoder.finish()?;

            let chunk_compressed_size = chunk.len();
            let is_compressed = chunk_compressed_size < decompressed_chunk_size;
            let written_chunk_size = if is_compressed {
                chunk_compressed_size
            } else {
                decompressed_chunk_size
            };

            writer.fill(format!("offset{i}"), (writer.position() - data_start) as u32);
            writer.fill(format!("size{i}"), written_chunk_size as u32);
            writer.fill(format!("is_compressed{i}"), is_compressed as u32);

            compressed_size += written_chunk_size;

            if is_compressed {
                writer.append(chunk);
            } else {
                writer.append(decompressed_chunk.to_vec());
            }

            writer.pad_align(0x10);
        }

        writer.write_value_at(0x20, compressed_size as u32)?;

        Ok(writer.into_inner())
    }

    ///Special compression handling for DCP_EDGE type.
    pub fn dcp_edge(raw_buffer: &[u8]) -> Result<Vec<u8>, FerrisoulsError> {
        let decompressed_size = raw_buffer.len();

        if decompressed_size == 0 {
            return Err(DCXError::invalid_data("Decompressed buffer is empty!").into());
        }

        let mut writer = BinaryWriter::default();

        let chunk_count = (decompressed_size + 0xFFFF) / 0x10000;
        let remainder = decompressed_size % 0x10000;
        let last_block_decompressed_size = if remainder == 0 {
            0x10000
        } else {
            remainder
        };

        writer.write_bytes(b"DCP\0")?;
        writer.write_bytes(b"EDGE")?;
        writer.write_u32(0x20)?;
        writer.write_u32(0x9000000)?;
        writer.write_u32(0x10000)?;
        writer.write_u32(0)?;
        writer.write_u32(0)?;
        writer.write_u32(0x100100)?;

        writer.write_bytes(b"DCS\0")?;
        writer.write_u32(decompressed_size as u32)?;
        writer.reserve::<u32>("CompressedSize".to_string())?;
        writer.write_u32(0)?;

        let data_start = writer.position();
        let mut chunk_headers: Vec<(u32, u32, u32)> = Vec::with_capacity(chunk_count);

        for i in 0..chunk_count {
            let decompressed_chunk_size = if i < chunk_count - 1 {
                0x10000
            } else {
                last_block_decompressed_size
            };

            let raw_offset = i * 0x10000;
            let decompressed_chunk =
                &raw_buffer[raw_offset..raw_offset + decompressed_chunk_size];

            let mut encoder = DeflateEncoder::new(Vec::new(), ZCompression::best());
            encoder.write_all(decompressed_chunk)?;
            let mut chunk = encoder.finish()?;

            let is_compressed = chunk.len() < decompressed_chunk_size;
            if !is_compressed {
                chunk = decompressed_chunk.to_vec();
            }

            chunk_headers.push((
                (writer.position() - data_start) as u32,
                chunk.len() as u32,
                is_compressed as u32,
            ));

            writer.append(chunk);
            writer.pad_align(0x10);
        }

        writer.fill("CompressedSize".to_string(), (writer.position() - data_start) as u32);

        let dca_start = writer.position();
        writer.write_bytes(b"DCA\0")?;
        writer.reserve::<u32>("DCASize".to_string())?;

        let egdt_start = writer.position();
        writer.write_bytes(b"EgdT")?;
        writer.write_u32(0x10000)?;
        writer.write_u32(0x20)?;
        writer.write_u32(0x10)?;
        writer.write_u32(0x10000)?;
        writer.reserve::<u32>("EgdTSize".to_string())?;
        writer.write_u32(chunk_count as u32)?;
        writer.write_u32(0x100000)?;

        for (offset, size, is_compressed) in chunk_headers {
            writer.write_u32(0)?;
            writer.write_u32(offset)?;
            writer.write_u32(size)?;
            writer.write_u32(is_compressed)?;
        }

        writer.fill("EgdTSize".to_string(), (writer.position() - egdt_start) as u32);
        writer.fill("DCASize".to_string(), (writer.position() - dca_start) as u32);

        Ok(writer.into_inner())
    }

    ///Special compression handling for DCX_ZSTD type.
    pub fn dcx_zstd(raw_buffer: &[u8], compression_level: i32) -> Result<Vec<u8>, FerrisoulsError> {
        let mut encoder = ZstdEncoder::new(Vec::new(), compression_level)?;

        encoder.set_parameter(zstd::zstd_safe::CParameter::WindowLog(16))?;
        encoder.include_checksum(false)?;

        encoder.write_all(raw_buffer)?;
        let compressed = encoder.finish()?;
        Ok(compressed)
    }

    ///Compresses raw bytes and returns them
    pub unsafe fn raw(raw_buffer: &[u8], settings: &CompressSettings) -> Result<Vec<u8>, FerrisoulsError> {
        let compressed = match settings {
            CompressSettings::Unknown => return Err(DCXError::unsupported("Cannot compress unknown DCX type.").into()),

            CompressSettings::Null => {
                return Ok(raw_buffer.to_owned());
            }

            CompressSettings::ZSTD(lvl) => {
                Self::dcx_zstd(raw_buffer, *lvl)?
            }

            CompressSettings::ZLIB => {
                return Self::zlib(raw_buffer);
            }

            CompressSettings::DCXEDGE => {
                return Self::dcx_edge(raw_buffer);
            }

            CompressSettings::DCPEDGE => {
                return Self::dcp_edge(raw_buffer);
            }

            CompressSettings::Oodle(osettings) => {
                unsafe { oodle::compress(raw_buffer, *osettings)? }
            }

            CompressSettings::DFLT(_, lvl)
            | CompressSettings::DCPDFLT(lvl) => {
                let mut encoder =
                    ZlibEncoder::new(Vec::new(), ZCompression::new(*lvl));

                encoder.write_all(raw_buffer)?;
                encoder.finish()?
            }
        };

        let level_override = match settings {
            CompressSettings::ZSTD(lvl) => Some((*lvl).clamp(0, 255) as u8),
            _ => None,
        };

        match settings {
            CompressSettings::DCPDFLT(..) => {
                let mut output = DCPHeader::new(raw_buffer.len() as u32, compressed.len() as u32)
                    .to_bytes()?;

                output.extend_from_slice(&compressed);
                output.extend_from_slice(b"DCA\0\x00\x00\x00\x08");

                Ok(output)
            }

            CompressSettings::DFLT(..) | CompressSettings::Oodle(..)
            | CompressSettings::ZSTD(..) | CompressSettings::DCXEDGE
             => {
                let vinfo = settings.dcx_type()
                    .get_version_info()
                    .ok_or(DCXError::invalid_data("Compression type has no version information."))?;

                let mut output = DCXHeader::from_version_info(vinfo, compressed.len() as u32, raw_buffer.len() as u32, level_override)
                    .to_bytes()?;

                output.extend_from_slice(b"DCA\0\x00\x00\x00\x08");
                output.extend_from_slice(&compressed);

                if matches!(settings, CompressSettings::Oodle(..) | CompressSettings::ZSTD(..)) {
                    output.resize((output.len() + 0xF) & !0xF, 0);
                }

                Ok(output)
            }

            _ => Err("This should never throw.".into())
        }
    }

    ///Compresses a file to the same directory, with `.compressed` appended to the file extension
    pub unsafe fn file(path: &Path, settings: &CompressSettings) -> Result<(), FerrisoulsError> {
        let output_file = path.with_added_extension("compressed");

        let mut file_data = Vec::new();
        File::open(path)?.read_to_end(&mut file_data)?;
        let compressed = unsafe { Self::raw(&file_data, settings)? };

        let mut file = File::create_new(output_file)?;
        file.write_all(&compressed)?;

        Ok(())
    }

}



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_dcxtype_from_file() -> Result<(), FerrisoulsError> {
        let path = Path::new("tests/01_common.sblytbnd.dcx");
        let r = DCXType::detect_from_file(path)?;
        let h = DCXHeader::from_file(path)?;
        println!("{:?}\n{}", r, h);
        return Ok(());
        /*
        DCX_KRAK
        DCXHeader {
            Compressed Size: 21047,
            Uncompressed Size: 402623,
            Version Info: DCXVersionInfo {
                compression_type: KRAK,
                version1: 0x11000,
                version2: 0x44,
                version3: Some(0x4c),
                compression_level: Some(0x6),
                version5: 0x0,
                version6: 0x0,
                version7: 0x10100,
            },
        }*/
    }

    #[test]
    fn test_compress() {
        unsafe { oodle::auto_oodle(); }

        let bytes = std::fs::read("tests/01_common.sblytbnd.dcx").unwrap();
        println!("Successfully read {:?} bytes", bytes.len());

        let result = unsafe { Decompress::raw(&bytes).unwrap() };
        println!("Successfully decompressed {:?} bytes", result.0.len());

        let compsettings = CompressSettings::Oodle(OodleSettings::KRAK);

        let new_result = unsafe { Compress::raw(&result.0, &compsettings).unwrap() };
        println!("Successfully recompressed {:?} bytes", new_result.len());

        /*
        Successfully read 21123 bytes
        Successfully decompressed 402623 bytes
        Successfully recompressed 17851 bytes
        */
    }

}