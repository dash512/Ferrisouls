//! A companion file/format to EMEVD that assigns names to different events.

use crate::{binary::{BinaryReader, BinaryWriter, IO}, binders::{Binder, BinderEntry}, errors::{BinaryReaderError, BinaryWriterError}};

use crate::formats::emevd::EMEVDVersion;

#[derive(Debug, Default, Clone)]
pub struct EMELD {
    pub version: EMEVDVersion,
    pub events: Vec<EventName>
}

impl EMELD {
    pub fn new(version: EMEVDVersion) -> Self {
        Self { version, events: Vec::new() }
    }

    pub fn is(reader: &mut BinaryReader) -> Result<bool, BinaryReaderError> {
        if reader.length() < 4 {
            return Ok(false);
        }
        let magic = reader.with_position(0, |r| r.read_ascii_fixed(4))?;
        Ok(magic.as_str() == "ELD\0")
    }
}

impl IO for EMELD {
    fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> where Self: Sized {
        reader.assert_bytes(b"ELD\0")?;

        let big_endian = reader.read_boolean()?;
        let bit_64 = reader.matches(|r| r.read_i8(), &[-1, 0])? == -1;

        reader.assert::<u16>(0)?; //2x u8

        reader.big_endian = big_endian;
        reader.varint_long = bit_64;

        reader.assert::<i16>(0x65)?;
        reader.assert::<i16>(0xCC)?;
        let file_size = reader.read_u32()?;

        let version = match 
        (big_endian, bit_64) {
            (false, false) => EMEVDVersion::DS,
            (true, false) => EMEVDVersion::DS_BE,
            (false, true) => EMEVDVersion::BB_SOTFS,
            (true, true) => { return Err(format!("Unknown EMELD version: BE: {big_endian}, Bit64: {bit_64}").into()) }
        };

        let event_count = reader.read_varint()?;
        let events_offset = reader.read_varint()?;

        reader.assert_varint(0)?;//unused count 2
        reader.read_varint()?;//unused offset 2
        reader.assert_varint(0)?;//unused count 3
        reader.read_varint()?;//unused offset 3
        reader.read_varint()?;//strings length
        let str_offset = reader.read_varint()? as u64;
        if !bit_64 {
            reader.assert::<i32>(0)?;
            reader.assert::<i32>(0)?;
        }

        reader.set_position(events_offset as u64)?;
        let mut events = Vec::new();
        for _ in 0..event_count {
            events.push(
                EventName::from_reader(reader, version, str_offset)?
            );
        }

        Ok(Self {
            version,
            events
        })
    }

    fn to_writer(&mut self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
        let big_endian = self.version == EMEVDVersion::DS_BE;
        let bit_64 = self.version >= EMEVDVersion::BB_SOTFS;

        writer.write_ascii("ELD\0", false)?;
        writer.write_boolean(big_endian)?;
        writer.write_i8(if bit_64 { -1 } else { 0 })?;
        writer.write_u8(0)?;
        writer.write_u8(0)?;

        writer.big_endian = big_endian;
        writer.varint_long = bit_64;

        writer.write_i16(0x65)?;
        writer.write_i16(0xCC)?;
        writer.reserve::<u32>("FileSize")?;

        writer.write_varint(self.events.len() as i64)?;
        writer.reserve_varint("EventsOffset")?;
        writer.write_varint(0)?;
        writer.reserve_varint("Offset2")?;
        writer.write_varint(0)?;
        writer.reserve_varint("Offset3")?;
        writer.reserve_varint("StringsLength")?;
        writer.reserve_varint("StringsOffset")?;

        if !bit_64 {
            writer.write_i32(0)?;
            writer.write_i32(0)?;
        }

        writer.fill_varint("EventsOffset", writer.position() as i64)?;

        for (index, event) in self.events.iter().enumerate() {
            event.to_writer(writer, self.version, index as u64)?;
        }

        writer.fill_varint("Offset2", writer.position() as i64)?;
        writer.fill_varint("Offset3", writer.position() as i64)?;

        let strings_offset = writer.position();

        writer.fill_varint("StringsOffset", strings_offset as i64)?;

        for (index, event) in self.events.iter().enumerate() {
            event.write_name(writer, index as u64, strings_offset)?;
        }

        let string_length = writer.position() - strings_offset;
        let padding = (0x10 - (string_length % 0x10)) % 0x10;

        if padding > 0 {
            writer.write_pattern(0x00, padding as usize)?;
        }

        writer.fill_varint("StringsLength", (writer.position() - strings_offset) as i64,)?;
        writer.fill::<u32>("FileSize", writer.position() as u32)?;

        Ok(())
    }
}

impl Binder for EMELD {
    type Entry = EventName;
    fn entries(&self) -> &Vec<Self::Entry> { &self.events }
    fn entries_mut(&mut self) -> &mut Vec<Self::Entry> { &mut self.events }
}


#[derive(Debug, Default, Clone)]
pub struct EventName {
    pub id: usize,
    pub name: String
}

impl EventName {
    pub fn new(id: usize, name: String) -> Self {
        Self { id, name }
    }

    pub fn from_reader(reader: &mut BinaryReader, version: EMEVDVersion, str_offset: u64) -> Result<Self, BinaryReaderError> {
        let id = reader.read_varint()? as usize;
        let name_offset = reader.read_varint()? as u64;

        if version < EMEVDVersion::BB_SOTFS {
            reader.assert::<i32>(0)?;
        }

        let name = reader.get_utf16(str_offset + name_offset)?;

        Ok(Self {
            id,
            name
        })
    }

    pub fn to_writer(&self, writer: &mut BinaryWriter, version: EMEVDVersion, index: u64) -> Result<(), BinaryWriterError> {
        writer.write_varint(self.id as i64)?;
        writer.reserve_varint(format!("Event{index}NameOffset"))?;
        if version < EMEVDVersion::BB_SOTFS {
            writer.write_i32(0)?;
        }
        Ok(())
    }

    pub fn write_name(&self, writer: &mut BinaryWriter, index: u64, str_offset: u64) -> Result<(), BinaryWriterError> {
        writer.fill_varint(format!("Event{index}NameOffset"), (writer.position() - str_offset) as i64)?;
        writer.write_utf16(&self.name, true)?;
        Ok(())
    }
}

impl BinderEntry for EventName {
    type Identifier = usize;
    fn identity(&self) -> &Self::Identifier { &self.id }
}
