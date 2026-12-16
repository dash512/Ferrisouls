use crate::{binary::{BinaryReader, BinaryWriter, IO}, binders::{Binder, BinderEntry}, errors::{BinaryReaderError, BinaryWriterError}};
use crate::formats::emeld::{EMELD, EventName};
use std::collections::HashMap;


pub mod instruction {
    use super::{BinaryReader, BinaryReaderError, BinaryWriter, BinaryWriterError, EMEVDVersion, Offsets, IO, Layer, HashMap};

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub enum ArgType {
        /// Unsigned 8-bit integer.
        #[default]
        Byte = 0,
        /// Unsigned 16-bit integer.
        UInt16 = 1,
        /// Unsigned 32-bit integer.
        UInt32 = 2,
        /// Signed 8-bit integer.
        SByte = 3,
        /// Signed 16-bit integer.
        Int16 = 4,
        /// Signed 32-bit integer.
        Int32 = 5,
        /// 32-bit floating point number.
        Single = 6,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum Arg {
        Byte(u8),
        UInt16(u16),
        UInt32(u32),
        SByte(i8),
        Int16(i16),
        Int32(i32),
        Single(f32),
    }


    #[derive(Debug, Default, Clone)]
    pub struct Instruction {
        ///bank containing this instruction
        pub bank: u32,
        ///id within the bank
        pub id: u32,

        ///Arguments passed to this instruction
        pub args: Vec<u8>,
        ///An optional value that causes the instruction to only run in certain ceremonies.
        pub layer: Option<Layer>
    }

    impl Instruction {
        pub fn from_reader(reader: &mut BinaryReader, version: EMEVDVersion, offsets: Offsets) -> Result<Self, BinaryReaderError> {
            let bank = reader.read_u32()?;
            let id = reader.read_u32()?; 

            let args_length = reader.read_varint()?;
            let args_offset = reader.read_varint()? as u64;

            let layer_offset = if version < EMEVDVersion::DS3 {
                let lo = reader.read_i32()? as i64;
                reader.assert::<i32>(0)?;
                lo
            } else {
                reader.read_i64()?
            };

            let args = if args_length > 0 {
                reader.get_bytes(offsets.arguments + args_offset, args_length as usize)?
            } else {
                Vec::new()
            };

            let layer = if layer_offset != -1 {
                reader.step_in(offsets.layers + layer_offset as u64)?;
                let layer = Layer::from_reader(reader)?;
                reader.step_out()?;
                Some(layer)
            } else { None };

            Ok(Self {
                bank,
                id,
                args,
                layer
            })
        }

        pub fn to_writer(&self, writer: &mut BinaryWriter, format: EMEVDVersion, event: usize, instr: usize) -> Result<(), BinaryWriterError> {
            let args_name = format!("Event{event}Instr{instr}ArgsOffset");
            let layer_name = format!("Event{event}Instr{instr}LayerOffset");

            writer.write_u32(self.bank)?;
            writer.write_u32(self.id)?;
            writer.write_varint(self.args.len() as i64)?;

            if format < EMEVDVersion::BB_SOTFS {
                writer.reserve::<i32>(&args_name)?;
            } else if format < EMEVDVersion::SDT {
                writer.reserve::<i32>(&args_name)?;
                writer.write_i32(0)?;
            } else {
                writer.reserve::<i64>(&args_name)?;
            }

            if format < EMEVDVersion::DS3 {
                writer.reserve::<i32>(&layer_name)?;
                writer.write_i32(0)?;
            } else {
                writer.reserve::<i64>(&layer_name)?;
            }
            Ok(())
        }

        pub fn write_args(&self, writer: &mut BinaryWriter, format: EMEVDVersion, offsets: &Offsets, event: usize, instr: usize) -> Result<(), BinaryWriterError> {
            let name = format!("Event{event}Instr{instr}ArgsOffset");
            let args_offset: i64 = if self.args.is_empty() {
                -1
            } else {
                (writer.position() - offsets.arguments) as i64
            };

            if format < EMEVDVersion::SDT {
                writer.fill::<i32>(&name, args_offset as i32)?;
            } else {
                writer.fill::<i64>(&name, args_offset)?;
            }

            writer.write_bytes(&self.args)?;
            writer.pad(4)
        }

        pub fn fill_layer_offsets(&self, writer: &mut BinaryWriter, format: EMEVDVersion, event: usize, instr: usize, layer_offsets: &HashMap<u32, i64>) -> Result<(), BinaryWriterError> {
            let name = format!("Event{event}Instr{instr}LayerOffset");
            let layer_offset = match self.layer {
                Some(layer) => *layer_offsets
                    .get(&layer)
                    .ok_or_else(|| format!("Layer {layer} not found in layer offsets"))?,
                None => -1,
            };

            if format < EMEVDVersion::DS3 {
                writer.fill::<i32>(&name, layer_offset as i32)
            } else {
                writer.fill::<i64>(&name, layer_offset)
            }
        }

        pub fn pack_args(&mut self, args: &[Arg], big_endian: bool) {
            let pad_to = |buf: &mut Vec<u8>, align: usize| {
                while buf.len() % align != 0 {
                    buf.push(0);
                }
            };

            let mut buf: Vec<u8> = Vec::new();

            macro_rules! put {
                ($v:expr, $align:expr) => {{
                    pad_to(&mut buf, $align);
                    if big_endian {
                        buf.extend_from_slice(&$v.to_be_bytes());
                    } else {
                        buf.extend_from_slice(&$v.to_le_bytes());
                    }
                }};
            }

            for arg in args {
                match *arg {
                    Arg::Byte(v) => buf.push(v),
                    Arg::SByte(v) => buf.push(v as u8),
                    Arg::UInt16(v) => put!(v, 2),
                    Arg::Int16(v) => put!(v, 2),
                    Arg::UInt32(v) => put!(v, 4),
                    Arg::Int32(v) => put!(v, 4),
                    Arg::Single(v) => put!(v, 4),
                }
            }

            pad_to(&mut buf, 4);
            self.args = buf;
        }

        pub fn unpack_args(&self, arg_struct: &[ArgType], big_endian: bool) -> Result<Vec<Arg>, BinaryReaderError> {
            let data = &self.args;
            let mut pos = 0usize;
            let mut result = Vec::with_capacity(arg_struct.len());

            macro_rules! take {
                ($ty:ty, $align:expr) => {{
                    while pos % $align != 0 {
                        pos += 1;
                    }
                    const N: usize = std::mem::size_of::<$ty>();
                    let bytes: [u8; N] = data
                        .get(pos..pos + N)
                        .ok_or_else(|| format!("Arg data too short: need {} bytes at offset {}, have {}", N, pos, data.len()))?
                        .try_into()
                        .unwrap();
                    pos += N;
                    if big_endian { <$ty>::from_be_bytes(bytes) } else { <$ty>::from_le_bytes(bytes) }
                }};
            }

            for arg in arg_struct {
                result.push(match arg {
                    ArgType::Byte => Arg::Byte(take!(u8, 1)),
                    ArgType::SByte => Arg::SByte(take!(i8, 1)),
                    ArgType::UInt16 => Arg::UInt16(take!(u16, 2)),
                    ArgType::Int16 => Arg::Int16(take!(i16, 2)),
                    ArgType::UInt32 => Arg::UInt32(take!(u32, 4)),
                    ArgType::Int32 => Arg::Int32(take!(i32, 4)),
                    ArgType::Single => Arg::Single(take!(f32, 4)),
                });
            }

            Ok(result)
        }

    }
}

pub mod parameter {
    use super::{BinaryReader, BinaryReaderError, BinaryWriter, BinaryWriterError};

    ///An instruction given to the game which tells it to substitute arg bytes in a particular instruction with ones defined here.
    #[derive(Debug, Default, Clone, PartialEq, Eq)]
    pub struct Parameter {
        ///The index into the event's instruction list for which to apply the parameter substitution.
        pub instruction_index: i64,
        ///Index of the starting byte in the instruction's arguments.
        pub target_start_byte: i64,
        ///Index of the starting byte in the event's parameters.
        pub source_start_byte: i64,
        ///Amount of bytes to copy to the target instruction's arguments.
        pub byte_count: i32,
        ///Unknown; always 0 before Sekiro, generally counts up from 1 for each parameter
        /// in an event. Does not seem to have any effect in-game.
        pub unk_id: i32,
    }

    impl Parameter {
        pub fn new(instruction_index: i64, target_start_byte: i64, source_start_byte: i64, byte_count: i32) -> Self {
            Self { instruction_index, target_start_byte, source_start_byte, byte_count, unk_id: 0 }
        }

        pub fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> {
            Ok(Self {
                instruction_index: reader.read_varint()?,
                target_start_byte: reader.read_varint()?,
                source_start_byte: reader.read_varint()?,
                byte_count: reader.read_i32()?,
                unk_id: reader.read_i32()?,
            })
        }

        pub fn to_writer(&self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
            writer.write_varint(self.instruction_index)?;
            writer.write_varint(self.target_start_byte)?;
            writer.write_varint(self.source_start_byte)?;
            writer.write_i32(self.byte_count)?;
            writer.write_i32(self.unk_id)
        }
    }
}

use instruction::Instruction;
use parameter::Parameter;


type Layer = u32;

impl IO for Layer {
    fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> where Self: Sized {
        reader.assert::<i32>(2)?;
        let layer = reader.read_u32()?;
        reader.assert_varint(0)?;
        reader.assert_varint(-1)?;
        reader.assert_varint(1)?;
        Ok(layer)
    }

    fn to_writer(&mut self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
        writer.write_i32(2)?;
        writer.write_u32(*self)?;
        writer.write_varint(0)?;
        writer.write_varint(-1)?;
        writer.write_varint(1)?;
        Ok(())
    }
}


#[derive(Debug, PartialEq, Eq, Default, PartialOrd, Ord, Clone, Copy)]
pub enum EMEVDVersion {
    ///Dark Souls 1/2 on PC
    DS,
    ///Dark Souls 1/2 on PS3/Xbox360
    #[allow(non_camel_case_types)]
    DS_BE,
    ///Bloodborne/SOTFS; all platforms
    #[allow(non_camel_case_types)]
    BB_SOTFS,
    ///DS3; all platforms
    DS3,
    ///Sekiro; all platforms
    #[default]
    SDT
}

#[derive(Debug, PartialEq, Eq, Default, PartialOrd, Ord, Clone, Copy)]
pub enum RestBehaviourType {
    ///No effect.
    #[default]
    Default = 0,
    ///Restarts event on rest.
    Restart = 1,
    ///Event is terminated on rest.
    End = 2
}

impl RestBehaviourType {
    pub fn from_u32(int: u32) -> Result<Self, BinaryReaderError> {
        match int {
            0 => Ok(Self::Default),
            1 => Ok(Self::Restart),
            2 => Ok(Self::End),
            i=> Err(format!("Invalid RestBehaviourType: {i}").into())
        }
    }

    pub fn to_u32(&self) -> u32 {
        match self {
            Self::Default => 0,
            Self::Restart => 1,
            Self::End => 2
        }
    }
}


#[derive(Debug, Default, Clone, Copy)]
pub struct Offsets {
    pub events: u64,
    pub instructions: u64,
    pub layers: u64,
    pub parameters: u64,
    pub linked_files: u64,
    pub arguments: u64,
    pub strings: u64
}

#[derive(Debug, Default, Clone)]
pub struct Event {
    id: usize,
    name: Option<String>,

    rest_behaviour: RestBehaviourType,

    parameters: Vec<Parameter>,
    instructions: Vec<Instruction>
}

impl Event {
    pub fn from_reader(reader: &mut BinaryReader, version: EMEVDVersion, offsets: Offsets) -> Result<Self, BinaryReaderError> {
        let id = reader.read_varint()? as usize;

        let instruction_count = reader.read_varint()? as usize;
        let instructions_offset = reader.read_varint()? as u64;

        let param_count = reader.read_varint()? as usize;
        let params_offset = reader.read_varint()? as u64;

        let rest_behaviour = RestBehaviourType::from_u32(reader.read_u32()?)?;
        reader.assert::<u32>(0)?;

        let mut instructions = Vec::with_capacity(instruction_count);
        if instruction_count > 0 {
            reader.step_in(offsets.instructions + instructions_offset)?;
            for _ in 0..instruction_count {
                instructions.push(
                    Instruction::from_reader(reader, version, offsets.clone())?
                );
            }
        }

        let mut parameters = Vec::with_capacity(param_count);
        if param_count > 0 {
            reader.step_in(offsets.parameters + params_offset)?;
            for _ in 0..instruction_count {
                parameters.push(
                    Parameter::from_reader(reader)?
                );
            }
        }
        
        Ok(Self {
            id,
            name: None,
            rest_behaviour,
            parameters,
            instructions
        })
    }

    pub fn to_writer(&mut self, writer: &mut BinaryWriter, version: EMEVDVersion, index: usize) -> Result<(), BinaryWriterError> {
        writer.write_varint(self.id as i64)?;
        writer.write_varint(self.instructions.len() as i64)?;
        writer.reserve_varint(format!("Event{index}InstrsOffset"))?;
        writer.write_varint(self.parameters.len() as i64)?;

        if version < EMEVDVersion::BB_SOTFS {
            writer.reserve::<i32>(format!("Event{index}ParamsOffset"))?;
        } else if version < EMEVDVersion::DS3 {
            writer.reserve::<i32>(format!("Event{index}ParamsOffset"))?;
            writer.write_i32(0)?;
        } else {
            writer.reserve::<i64>(format!("Event{index}ParamsOffset"))?;
        }

        writer.write_u32(self.rest_behaviour.to_u32())?;
        writer.write_i32(0)?;

        Ok(())
    }

    pub fn write_instructions(&mut self, writer: &mut BinaryWriter, version: EMEVDVersion, offsets: Offsets, event_index: usize) -> Result<(), BinaryWriterError> {
        let instruction_count = self.instructions.len();
        let instructions_offset = if instruction_count > 0 {
            (writer.position() - offsets.instructions) as i64
        } else {
            -1i64
        };

        writer.fill_varint(format!("Event{event_index}InstrsOffset"), instructions_offset)?;

        for i in 0..instruction_count {
            match self.instructions.get_mut(i) {
                Some(mut inst) => { inst.to_writer(writer, version, event_index, i)?; },
                None => unreachable!()
            }
        }

        Ok(())
    }

    pub fn write_parameters(&mut self, writer: &mut BinaryWriter, version: EMEVDVersion, offsets: Offsets, event_index: usize) -> Result<(), BinaryWriterError> {
        let param_count = self.parameters.len();
        let params_offset = if param_count > 0 {
            (writer.position() - offsets.parameters) as i64
        } else {
            -1i64
        };

        if version < EMEVDVersion::DS3 {
            writer.fill::<i32>(format!("Event{event_index}ParamsOffset"), params_offset as i32)?;
        } else {
            writer.fill::<i64>(format!("Event{event_index}ParamsOffset"), params_offset)?;
        }

        for i in 0..param_count {
            match self.parameters.get_mut(i) {
                Some(mut param) => { param.to_writer(writer)?; },
                None => unreachable!()
            }
        }

        Ok(())
    }

}

impl BinderEntry for Event {
    type Identifier = bool;
    fn identity(&self) -> &Self::Identifier { &false }
}


#[derive(Debug, Default, Clone)]
pub struct EMEVD {
    pub version: EMEVDVersion,

    pub linked_file_offsets: Vec<u64>,
    pub string_data: Vec<u8>,

    pub events: Vec<Event>,

}

impl EMEVD {
    pub fn is(reader: &mut BinaryReader) -> Result<bool, BinaryReaderError> {
        if reader.length() < 4 {
            return Ok(false);
        }
        let magic = reader.with_position(0, |r| r.read_ascii_fixed(4))?;
        Ok(magic.as_str() == "EVD\0")
    }

    pub fn import_emeld(&mut self, eld: EMELD, overwrite: bool) {
        for evt in self.iter_mut() {
            if ( overwrite || evt.name.is_none() ) {
                evt.name = eld.find(evt.id).and_then(|f| Some(f.name.clone()));
            }
        }
    }

    pub fn export_emeld(&self) -> EMELD {
        let mut eld = EMELD::new(self.version);
        for evt in self.iter() {
            if evt.name.is_some() {
                let name = evt.name.clone().unwrap();
                eld.push(
                    EventName::new(evt.id, name)
                );
            }
        }
        eld
    }
}

impl IO for EMEVD {
    fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> {
        reader.assert_bytes(b"EVD\0")?;
        let big_endian = reader.read_boolean()?;
        let bit_64 = reader.matches(|r| r.read_i8(), &[-1, 0])? == -1;
        let unk06 = reader.read_boolean()?;
        let unk07 = reader.matches(|r| r.read_i8(), &[-1, 0])? == -1;
        reader.big_endian = big_endian;
        reader.varint_long = bit_64;

        let ver_int = reader.matches(|r| r.read_i32(), &[0xCC, 0xCD])?;
        reader.read_i32()?;//file size

        let version = match (big_endian, bit_64, unk06, unk07, ver_int) {
            (false, false, false, false, 0xCC) => EMEVDVersion::DS,
            (true, false, false, false, 0xCC) => EMEVDVersion::DS_BE,
            (false, true, false, false, 0xCC) => EMEVDVersion::BB_SOTFS,
            (false, true, true, false, 0xCD) => EMEVDVersion::DS3,
            (false, true, true, true, 0xCD) => EMEVDVersion::SDT,
            _c=> { return Err(format!("Unknown EMEVD format config: {:?}", _c).into()); }
        };

        let mut offsets = Offsets::default();

        let event_count = reader.read_varint()? as usize;
        offsets.events = reader.read_varint()? as u64;

        reader.read_varint()?;//instruction count
        offsets.instructions = reader.read_varint()? as u64;

        reader.assert_varint(0)?;//unknown struct count
        reader.read_varint()?;// '' offset

        reader.read_varint()?;//layer count
        offsets.layers = reader.read_varint()? as u64;

        reader.read_varint()?;//param count
        offsets.parameters = reader.read_varint()? as u64;

        let linked_file_count = reader.read_varint()? as u64;
        offsets.linked_files = reader.read_varint()? as u64;

        reader.read_varint()?;//arg data length
        offsets.arguments = reader.read_varint()? as u64;

        let string_length = reader.read_varint()? as usize;
        offsets.strings = reader.read_varint()? as u64;

        if !bit_64 {
            reader.assert::<i32>(0)?;
        }

        reader.set_position(offsets.events)?;
        let mut events = Vec::with_capacity(event_count);
        for _ in 0..event_count {
            events.push(
                Event::from_reader(reader, version, offsets)?
            )
        }

        reader.set_position(offsets.linked_files)?;
        let linked_file_offsets = reader.multi(
            |r| r.read_varint().and_then(|i| Ok(i as u64)), 
            linked_file_count
        )?;

        reader.set_position(offsets.strings)?;
        let string_data = reader.read_bytes(string_length)?;

        Ok(Self {
            version,
            linked_file_offsets,
            string_data,
            events
        })
    }

    fn to_writer(&mut self, writer: &mut crate::binary::BinaryWriter) -> Result<(), BinaryWriterError> {
        let big_endian = self.version == EMEVDVersion::DS_BE;
        let bit_64 = self.version >= EMEVDVersion::BB_SOTFS;
        let unk06 = self.version >= EMEVDVersion::DS3;
        let unk07 = self.version >= EMEVDVersion::SDT;
        let version = if self.version < EMEVDVersion::DS3 { 0xCC } else { 0xCD };

        let mut layers: Vec<u32> = Vec::new(); 
        for evt in &self.events {
            for inst in &evt.instructions {
                if let Some(v) = inst.layer && !layers.contains(&v) {
                    layers.push(v);
                }
            }
        }  

        writer.write_bytes(b"EVD\0")?;
        writer.write_boolean(big_endian)?;
        writer.write_i8(
            if bit_64 { -1 } else { 0 } 
        )?;
        writer.write_boolean(unk06)?;
        writer.write_i8(
            if unk07 { -1 } else { 0 } 
        )?;

        writer.big_endian = big_endian;
        writer.varint_long = bit_64;

        writer.write_i32(version)?;
        writer.reserve::<u32>("FileSize")?;

        let mut offsets = Offsets::default();

        writer.write_varint(self.events.len() as i64)?;
        writer.reserve_varint("EventsOffset")?;

        writer.write_varint(
            self.events.iter()
                .map(|e| e.instructions.len())
                .sum::<usize>() as i64
        )?;
        writer.reserve_varint("InstructionsOffset")?;

        writer.write_varint(0)?;
        writer.reserve_varint("Offset3")?;

        writer.write_varint(layers.len() as i64)?;
        writer.reserve_varint("LayersOffset")?;

        writer.write_varint(
            self.events.iter()
                .map(|e| e.parameters.len())
                .sum::<usize>() as i64
        )?;
        writer.reserve_varint("ParametersOffset")?;

        writer.write_varint(self.linked_file_offsets.len() as i64)?;
        writer.reserve_varint("LinkedFilesOffset")?;

        writer.reserve_varint("ArgumentsLength")?;
        writer.reserve_varint("ArgumentsOffset")?;

        writer.write_varint(self.string_data.len() as i64)?;
        writer.reserve_varint("StringsOffset")?;
        
        if !bit_64 {
            writer.write_i32(0)?;
        }

        offsets.events = writer.position();
        writer.fill_varint("EventsOffset", offsets.events as i64)?;
        for (idx, evt) in self.events.iter_mut().enumerate() {
            evt.to_writer(writer, self.version, idx)?;
        }

        offsets.instructions = writer.position();
        writer.fill_varint("InstructionsOffset", offsets.instructions as i64)?;
        for (idx, evt) in &mut self.events.iter_mut().enumerate() {
            evt.write_instructions(writer, self.version, offsets, idx)?;
        }

        writer.fill_varint("Offset3", writer.position() as i64)?;

        offsets.layers = writer.position();
        writer.fill_varint("LayersOffset", offsets.layers as i64)?;
        let mut layer_offsets: HashMap<u32, i64> = HashMap::new();
        for layer in layers {
            layer_offsets.insert(
                layer,
                (writer.position() - offsets.layers) as i64
            );
        }
        for (e_idx, evt) in self.events.iter_mut().enumerate() {
            for (i_idx, inst) in evt.instructions.iter_mut().enumerate() {
                inst.fill_layer_offsets(writer, self.version, e_idx, i_idx, &layer_offsets)?;
            }
        }

        offsets.arguments = writer.position();
        writer.fill_varint("ArgumentsOffset", offsets.arguments as i64)?;
        for (e_idx, evt) in self.events.iter_mut().enumerate() {
            for (i_idx, inst) in evt.instructions.iter_mut().enumerate() {
                inst.write_args(writer, self.version, &offsets, e_idx, i_idx)?;
            }
        }

        let arg_length = (writer.position() - offsets.arguments) as usize;
        let align = arg_length % 0x10;
        if align != 0 {
            writer.write_pattern(
                0x00,
                0x10 - align
            )?;
        }
        writer.fill_varint("ArgumentsLength", arg_length as i64)?;

        offsets.parameters = writer.position();
        writer.fill_varint("ParametersOffset", offsets.parameters as i64)?;
        for (idx, evt) in self.events.iter_mut().enumerate() {
            evt.write_parameters(writer, self.version, offsets, idx)?;
        }   

        offsets.linked_files = writer.position();
        writer.fill_varint("LinkedFilesOffset", offsets.linked_files as i64)?;
        for o in self.linked_file_offsets.iter() {
            writer.write_varint(*o as i64)?;
        }

        offsets.strings = writer.position();
        writer.fill_varint("StringsOffset", writer.position() as i64)?;
        writer.write_bytes(&self.string_data)?;

        writer.fill::<u32>("FileSize", writer.position() as u32)?;
        
        Ok(())
    }
}

impl Binder for EMEVD {
    type Entry = Event;
    fn entries(&self) -> &Vec<Self::Entry> { &self.events }
    fn entries_mut(&mut self) -> &mut Vec<Self::Entry> { &mut self.events }
}
