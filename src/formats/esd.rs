//! A state machine used for gameplay, menus, and dialog.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use crate::binary::IO;
use crate::errors::FerrisoulsError;
use crate::{binary::{BinaryReader, BinaryWriter}, errors::{BinaryReaderError, BinaryWriterError}};

pub type ConditionRef = Rc<RefCell<Condition>>;


mod helpers {
    use super::*;

    pub(super) fn read_varint(reader: &mut BinaryReader, long: bool) -> Result<i64, BinaryReaderError> {
        Ok(if long { reader.read_i64()? } else { reader.read_i32()? as i64 })
    }

    pub(super) fn read_varints(r: &mut BinaryReader, long: bool, count: usize) -> Result<Vec<i64>, BinaryReaderError> {
        (0..count).map(|_| read_varint(r, long)).collect()
    }

    pub(super) fn assert_varint(r: &mut BinaryReader, long: bool, expected: i64) -> Result<(), BinaryReaderError> {
        let v = read_varint(r, long)?;
        if v != expected {
            return Err(format!("Expected varint {expected}, got {v}").into());
        }
        Ok(())
    }

    pub(super) fn write_varint(w: &mut BinaryWriter, long: bool, v: i64) -> Result<(), BinaryWriterError> {
        if long { w.write_i64(v) } else { w.write_i32(v as i32) }
    }

    pub(super) fn reserve_varint(w: &mut BinaryWriter, long: bool, name: &str) -> Result<(), BinaryWriterError> {
        if long { w.reserve::<i64>(name)?; } else { w.reserve::<i32>(name)?; }
        Ok(())
    }

    pub(super) fn fill_varint(w: &mut BinaryWriter, long: bool, name: &str, v: i64) -> Result<(), BinaryWriterError> {
        if long { w.fill::<i64>(name, v) } else { w.fill::<i32>(name, v as i32) }
    }

    pub(super) fn cond_key(c: &ConditionRef) -> usize {
        Rc::as_ptr(c) as usize
    }
}
use helpers::*;

#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ESDVersion {
    ///DS1/DSR
    DS1,
    ///DS2/SOTFS/BB
    #[allow(non_camel_case_types)]
    DS2_BB,
    #[default]
    ///DS3 (and above?)
    DS3
}

impl ESDVersion {
    pub fn from_u32(int: u32) -> Result<Self, FerrisoulsError> {
        match int {
            1 => Ok(Self::DS1),
            2 => Ok(Self::DS2_BB),
            3 => Ok(Self::DS3),
            i_=> Err(format!("Invalid ESDVersion: {}", i_).into())
        }
    }

    pub fn to_u32(&self) -> u32 {
        match self {
            Self::DS1 => 1,
            Self::DS2_BB => 2,
            Self::DS3 => 3
        }
    }
}

///A function to be called when certain conditions are met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandCall {
    ///Unknown; Should be 1, 5, 6, or 7.
    pub command_bank: i32,
    ///ID of the command to be executed.
    pub command_id: i32,
    ///Bytecode expressions to evaluate and pass as arguments to the command.
    pub arguments: Vec<Vec<u8>>,
}

impl Default for CommandCall {
    fn default() -> Self {
        Self { command_bank: 1, command_id: 0, arguments: Vec::new() }
    }
}

impl CommandCall {
    pub fn new(command_bank: i32, command_id: i32, arguments: Vec<Vec<u8>>) -> Self {
        Self { command_bank, command_id, arguments }
    }

    fn from_reader(reader: &mut BinaryReader, long: bool, data_start: u64) -> Result<Self, BinaryReaderError> {
        let command_bank = reader.matches(|r| r.read_i32(), &[1, 5, 6, 7])?;
        let command_id = reader.read_i32()?;
        let args_offset = read_varint(reader, long)? as u64;
        let args_count = read_varint(reader, long)? as usize;

        let mut arguments = Vec::with_capacity(args_count);
        if args_count > 0 {
            let inner_offset = data_start + args_offset;
            reader.step_in(inner_offset)?;
            for _ in 0..args_count {
                let arg_offset = read_varint(reader, long)?;
                let arg_size = read_varint(reader, long)? as usize;
                arguments.push(reader.get_bytes(inner_offset, arg_size)?);
            }
            reader.step_out()?;
        }

        Ok(Self { command_bank, command_id, arguments })
    }

    fn write_header(&self, writer: &mut BinaryWriter, long: bool, index: usize) -> Result<(), BinaryWriterError> {
        writer.write_i32(self.command_bank)?;
        writer.write_i32(self.command_id)?;
        reserve_varint(writer, long, &format!("Command{index}:ArgsOffset"))?;
        write_varint(writer, long, self.arguments.len() as i64)
    }

    fn write_args(&self, writer: &mut BinaryWriter, long: bool, index: usize, data_start: i64) -> Result<(), BinaryWriterError> {
        fill_varint(writer, long, &format!("Command{index}:ArgsOffset"), writer.position() as i64 - data_start)?;
        for (i, arg) in self.arguments.iter().enumerate() {
            reserve_varint(writer, long, &format!("Command{index}-{i}:BytecodeOffset"))?;
            write_varint(writer, long, arg.len() as i64)?;
        }
        Ok(())
    }

    fn write_bytecode(&self, writer: &mut BinaryWriter, long: bool, index: usize, data_start: i64) -> Result<(), BinaryWriterError> {
        for (i, arg) in self.arguments.iter().enumerate() {
            fill_varint(writer, long, &format!("Command{index}-{i}:BytecodeOffset"), writer.position() as i64 - data_start)?;
            writer.write_bytes(arg)?;
        }
        Ok(())
    }
}

/// Writes one command list: fills the offset field (or -1 if empty), then the command headers.
fn write_command_list(
    writer: &mut BinaryWriter,
    long: bool,
    offset_name: &str,
    list: &[CommandCall],
    data_start: i64,
    commands: &mut Vec<CommandCall>,
) -> Result<(), BinaryWriterError> {
    if list.is_empty() {
        return fill_varint(writer, long, offset_name, -1);
    }
    fill_varint(writer, long, offset_name, writer.position() as i64 - data_start)?;
    for command in list {
        command.write_header(writer, long, commands.len())?;
        commands.push(command.clone());
    }
    Ok(())
}


///Represents a transition between states when certain conditions are met.
#[derive(Debug, Clone)]
pub struct Condition {
    ///The ID of the state to enter if the condition passes, or None if subconditions are present.
    pub target_state: Option<i64>,
    ///Commands to be executed if the condition passes.
    pub pass_commands: Vec<CommandCall>,
    ///If present and this condition passes, evaluation will continue to these conditions.
    pub subconditions: Vec<ConditionRef>,
    ///Bytecode which determines whether the condition passes.
    pub evaluator: Vec<u8>,

    //Read-time scratch: -2 means "resolved".
    state_offset: i64,
    condition_offsets: Vec<i64>,
}

impl Default for Condition {
    fn default() -> Self {
        Self {
            target_state: None,
            pass_commands: Vec::new(),
            subconditions: Vec::new(),
            evaluator: Vec::new(),
            state_offset: 0,
            condition_offsets: Vec::new(),
        }
    }
}

impl Condition {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_target(target_state: i64, evaluator: Vec<u8>) -> Self {
        Self { target_state: Some(target_state), evaluator, ..Default::default() }
    }

    ///Wraps a condition for sharing between states and parent conditions.
    pub fn into_ref(self) -> ConditionRef {
        Rc::new(RefCell::new(self))
    }

    fn from_reader(reader: &mut BinaryReader, long: bool, data_start: u64) -> Result<Self, BinaryReaderError> {
        let state_offset = read_varint(reader, long)?;
        let pass_commands_offset = read_varint(reader, long)? as u64;
        let pass_command_count = read_varint(reader, long)? as usize;
        let condition_offsets_offset = read_varint(reader, long)? as u64;
        let condition_offset_count = read_varint(reader, long)? as usize;
        let evaluator_offset = read_varint(reader, long)? as u64;
        let evaluator_length = read_varint(reader, long)? as usize;

        let mut pass_commands = Vec::with_capacity(pass_command_count);
        let mut condition_offsets = Vec::new();

        reader.step_in(0)?;
        if pass_command_count > 0 {
            reader.set_position(data_start + pass_commands_offset)?;
            for _ in 0..pass_command_count {
                pass_commands.push(CommandCall::from_reader(reader, long, data_start)?);
            }
        }
        if condition_offset_count > 0 {
            reader.set_position(data_start+ condition_offsets_offset)?;
            condition_offsets = read_varints(reader, long, condition_offset_count)?;
        }
        let evaluator = reader.get_bytes(data_start+evaluator_offset, evaluator_length)?;
        reader.step_out()?;

        Ok(Self {
            target_state: None,
            pass_commands,
            subconditions: Vec::new(),
            evaluator,
            state_offset,
            condition_offsets,
        })
    }

    ///Resolves the target state and subconditions from file offsets. Safe on shared and repeated conditions.
    fn resolve(
        this: &ConditionRef,
        state_ids: &HashMap<i64, i64>,
        conditions: &HashMap<i64, ConditionRef>,
    ) -> Result<(), BinaryReaderError> {
        //Borrow is released before recursing, so shared or cyclic references can't double-borrow.
        let subs = {
            let mut c = this.borrow_mut();
            if c.state_offset == -2 {
                return Ok(()); //already processed
            }

            c.target_state = if c.state_offset == -1 {
                None
            } else {
                Some(*state_ids.get(&c.state_offset).ok_or_else(|| BinaryReaderError::from("Condition target state not found.".to_string()))?)
            };
            c.state_offset = -2;

            let offsets = std::mem::take(&mut c.condition_offsets);
            let mut subs = Vec::with_capacity(offsets.len());
            for o in offsets {
                subs.push(
                    conditions
                        .get(&o)
                        .cloned()
                        .ok_or_else(|| BinaryReaderError::from(format!("Subcondition not found at offset {o}")))?,
                );
            }
            c.subconditions = subs.clone();
            subs
        };

        for sub in &subs {
            Self::resolve(sub, state_ids, conditions)?;
        }
        Ok(())
    }

    fn write_header(&self, writer: &mut BinaryWriter, long: bool, group_id: i64, index: usize, state_offsets: &HashMap<i64, i64>) -> Result<(), BinaryWriterError> {
        match self.target_state {
            Some(id) => {
                let off = state_offsets
                    .get(&id)
                    .ok_or_else(|| BinaryWriterError::from(format!("Condition targets state {id}, which isn't in group {group_id}")))?;
                write_varint(writer, long, *off)?;
            }
            None => write_varint(writer, long, -1)?,
        }

        reserve_varint(writer, long, &format!("Condition{group_id}-{index}:PassCommandsOffset"))?;
        write_varint(writer, long, self.pass_commands.len() as i64)?;
        reserve_varint(writer, long, &format!("Condition{group_id}-{index}:ConditionsOffset"))?;
        write_varint(writer, long, self.subconditions.len() as i64)?;
        reserve_varint(writer, long, &format!("Condition{group_id}-{index}:EvaluatorOffset"))?;
        write_varint(writer, long, self.evaluator.len() as i64)
    }

    fn write_command_calls(&self, writer: &mut BinaryWriter, long: bool, group_id: i64, index: usize, data_start: i64, commands: &mut Vec<CommandCall>) -> Result<(), BinaryWriterError> {
        write_command_list(writer, long, &format!("Condition{group_id}-{index}:PassCommandsOffset"), &self.pass_commands, data_start, commands)
    }

    fn write_condition_offsets(&self, writer: &mut BinaryWriter, long: bool, group_id: i64, index: usize, data_start: i64, condition_offsets: &HashMap<usize, i64>) -> Result<usize, BinaryWriterError> {
        let name = format!("Condition{group_id}-{index}:ConditionsOffset");
        if self.subconditions.is_empty() {
            fill_varint(writer, long, &name, -1)?;
        } else {
            fill_varint(writer, long, &name, writer.position() as i64 - data_start)?;
            for sub in &self.subconditions {
                let off = condition_offsets
                    .get(&cond_key(sub))
                    .ok_or_else(|| BinaryWriterError::from("Subcondition has no written offset.".to_string()))?;
                write_varint(writer, long, *off)?;
            }
        }
        Ok(self.subconditions.len())
    }

    fn write_evaluator(&self, writer: &mut BinaryWriter, long: bool, group_id: i64, index: usize, data_start: i64) -> Result<(), BinaryWriterError> {
        fill_varint(writer, long, &format!("Condition{group_id}-{index}:EvaluatorOffset"), writer.position() as i64 - data_start)?;
        writer.write_bytes(&self.evaluator)
    }
}


///A node in the state graph.
#[derive(Debug, Default, Clone)]
pub struct State {
    ///Possible transitions to other states.
    pub conditions: Vec<ConditionRef>,
    ///Commands to be executed when the state is entered.
    pub entry_commands: Vec<CommandCall>,
    ///Commands to be executed when the state is exited.
    pub exit_commands: Vec<CommandCall>,
    ///Unknown. Speculation: commands to be executed constantly while in the state.
    pub while_commands: Vec<CommandCall>,

    //Read-time scratch.
    id: i64,
    condition_offsets: Vec<i64>,
}

impl State {
    pub fn new() -> Self {
        Self::default()
    }

    fn from_reader(reader: &mut BinaryReader, long: bool, data_start: u64) -> Result<Self, BinaryReaderError> {
        let id = read_varint(reader, long)?;
        let condition_offsets_offset = read_varint(reader, long)? as u64;
        let condition_offset_count = read_varint(reader, long)? as usize;
        let entry_offset = read_varint(reader, long)? as u64;
        let entry_count = read_varint(reader, long)? as usize;
        let exit_offset = read_varint(reader, long)? as u64;
        let exit_count = read_varint(reader, long)? as usize;
        let while_offset = read_varint(reader, long)? as u64;
        let while_count = read_varint(reader, long)? as usize;

        let mut condition_offsets = Vec::new();
        let mut read_commands = |reader: &mut BinaryReader, offset: u64, count: usize| -> Result<Vec<CommandCall>, BinaryReaderError> {
            let mut list = Vec::with_capacity(count);
            if count > 0 {
                reader.set_position(data_start+offset)?;
                for _ in 0..count {
                    list.push(CommandCall::from_reader(reader, long, data_start)?);
                }
            }
            Ok(list)
        };

        reader.step_in(0)?;
        if condition_offset_count > 0 {
            reader.set_position(data_start + condition_offsets_offset)?;
            condition_offsets = read_varints(reader, long, condition_offset_count)?;
        }
        let entry_commands = read_commands(reader, entry_offset, entry_count)?;
        let exit_commands = read_commands(reader, exit_offset, exit_count)?;
        let while_commands = read_commands(reader, while_offset, while_count)?;
        reader.step_out()?;

        Ok(Self { conditions: Vec::new(), entry_commands, exit_commands, while_commands, id, condition_offsets })
    }

    fn get_conditions(&mut self, conditions: &HashMap<i64, ConditionRef>) -> Result<(), BinaryReaderError> {
        let offsets = std::mem::take(&mut self.condition_offsets);
        self.conditions = Vec::with_capacity(offsets.len());
        for o in offsets {
            self.conditions.push(
                conditions
                    .get(&o)
                    .cloned()
                    .ok_or_else(|| BinaryReaderError::from(format!("Condition not found at offset {o}")))?,
            );
        }
        Ok(())
    }

    fn write_header(&self, writer: &mut BinaryWriter, long: bool, group_id: i64, state_id: i64) -> Result<(), BinaryWriterError> {
        let p = format!("State{group_id}-{state_id}");
        write_varint(writer, long, state_id)?;
        reserve_varint(writer, long, &format!("{p}:ConditionsOffset"))?;
        write_varint(writer, long, self.conditions.len() as i64)?;
        reserve_varint(writer, long, &format!("{p}:EntryCommandsOffset"))?;
        write_varint(writer, long, self.entry_commands.len() as i64)?;
        reserve_varint(writer, long, &format!("{p}:ExitCommandsOffset"))?;
        write_varint(writer, long, self.exit_commands.len() as i64)?;
        reserve_varint(writer, long, &format!("{p}:WhileCommandsOffset"))?;
        write_varint(writer, long, self.while_commands.len() as i64)
    }

    fn write_command_calls(&self, writer: &mut BinaryWriter, long: bool, group_id: i64, state_id: i64, data_start: i64, commands: &mut Vec<CommandCall>) -> Result<(), BinaryWriterError> {
        let p = format!("State{group_id}-{state_id}");
        write_command_list(writer, long, &format!("{p}:EntryCommandsOffset"), &self.entry_commands, data_start, commands)?;
        write_command_list(writer, long, &format!("{p}:ExitCommandsOffset"), &self.exit_commands, data_start, commands)?;
        write_command_list(writer, long, &format!("{p}:WhileCommandsOffset"), &self.while_commands, data_start, commands)
    }

    fn write_condition_offsets(&self, writer: &mut BinaryWriter, long: bool, group_id: i64, state_id: i64, data_start: i64, condition_offsets: &HashMap<usize, i64>) -> Result<usize, BinaryWriterError> {
        fill_varint(writer, long, &format!("State{group_id}-{state_id}:ConditionsOffset"), writer.position() as i64 - data_start)?;
        for cond in &self.conditions {
            let off = condition_offsets
                .get(&cond_key(cond))
                .ok_or_else(|| BinaryWriterError::from("State condition has no written offset.".to_string()))?;
            write_varint(writer, long, *off)?;
        }
        Ok(self.conditions.len())
    }
}


#[derive(Debug, Clone)]
pub struct ESD {
    pub name: Option<String>,
    pub version: ESDVersion,
    pub long_format: bool,

    //Unknown; not bytecode, not floats, not text.
    pub unk70: i32,
    pub unk74: i32,
    pub unk78: i32,
    pub unk7c: i32,

    ///State groups indexed by ID, containing states indexed by ID. Sorted by ID, as the writer requires.
    pub state_groups: BTreeMap<i64, BTreeMap<i64, State>>,
}

impl Default for ESD {
    fn default() -> Self {
        Self::new(false, ESDVersion::DS1)
    }
}

impl ESD {
    pub fn new(long_format: bool, version: ESDVersion) -> Self {
        Self {
            long_format,
            version,
            name: None,
            unk70: 0,
            unk74: 0,
            unk78: 0,
            unk7c: 0,
            state_groups: BTreeMap::new(),
        }
    }

    pub fn is(reader: &mut BinaryReader) -> Result<bool, BinaryReaderError> {
        if reader.length() < 4 {
            return Ok(false);
        }
        let magic = reader.with_position(0, |r| r.read_ascii_fixed(4))?;
        Ok(magic == "fSSL" || magic == "fsSL")
    }

    fn read_state_group(reader: &mut BinaryReader, long: bool, data_start: u64, state_size: i64) -> Result<Vec<i64>, BinaryReaderError> {
        let states_offset = read_varint(reader, long)?;
        let state_count = read_varint(reader, long)?;
        assert_varint(reader, long, states_offset)?;

        let offsets: Vec<i64> = (0..state_count).map(|i| states_offset + i * state_size).collect();

        //Every state group with more than one state has a dummy state after the end
        // that's identical to the first state, for some reason.
        if state_count > 1 {
            let state0 = reader.get_bytes(data_start + states_offset as u64, state_size as usize)?;
            reader.step_in(data_start + (states_offset + state_size * state_count) as u64)?;
            let dummy = reader.read_bytes(state_size as usize)?;
            reader.step_out()?;
            if dummy != state0 {
                return Err("Dummy state doesn't match the first state.".to_string().into());
            }
        }

        Ok(offsets)
    }

    ///Moves a group's states out of `states`. Returns the group and a map of state offset -> state ID.
    fn take_states(state_size: i64, offsets: &[i64], states: &mut HashMap<i64, State>) -> Result<(BTreeMap<i64, State>, HashMap<i64, i64>), BinaryReaderError> {
        if offsets.len() > 1 {
            let weird = offsets[0] + state_size * offsets.len() as i64;
            if states.remove(&weird).is_none() {
                return Err("Weird state not found.".to_string().into());
            }
        }

        let mut group = BTreeMap::new();
        let mut state_ids = HashMap::with_capacity(offsets.len() + 1);
        for &offset in offsets {
            let state = states
                .remove(&offset)
                .ok_or_else(|| BinaryReaderError::from(format!("State not found at offset {offset:#X}")))?;
            if group.contains_key(&state.id) {
                return Err("Duplicate state ID.".to_string().into());
            }
            state_ids.insert(offset, state.id);
            group.insert(state.id, state);
        }
        Ok((group, state_ids))
    }
  
}

impl IO for ESD {
    fn from_reader(reader: &mut BinaryReader) -> Result<Self, BinaryReaderError> {
        reader.big_endian = false;

        let magic = reader.read_ascii_fixed(4)?;
        if magic != "fSSL" && magic != "fsSL" {
            return Err(format!("Bad ESD magic: {magic:?}").into());
        }
        let long = magic == "fsSL";

        reader.assert::<i32>(1)?;
        let int_vers = reader.matches(|r| r.read_u32(), &[1, 2, 3])?;
        reader.assert::<u32>(int_vers)?;
        let version = ESDVersion::from_u32(int_vers)?;

        reader.assert::<i32>(0x54)?;
        let _data_size = reader.read_i32()?;
        reader.assert::<i32>(6)?;

        reader.assert::<i32>(if long { 0x48 } else { 0x2C })?;
        reader.assert::<i32>(1)?;

        reader.assert::<i32>(if long { 0x20 } else { 0x10 })?; // state group size
        let state_group_count = reader.read_i32()? as usize;
        let state_size = reader.read_i32()?;
        if state_size != if long { 0x48 } else { 0x24 } {
            return Err(format!("Unexpected state size: {state_size:#X}").into());
        }
        let state_count = reader.read_i32()? as usize;

        reader.assert::<i32>(if long { 0x38 } else { 0x1C })?;
        let condition_count = reader.read_i32()? as usize;

        reader.assert::<i32>(if long { 0x18 } else { 0x10 })?;
        let _command_call_count = reader.read_i32()?;

        reader.assert::<i32>(if long { 0x10 } else { 0x8 })?;

        let _command_arg_count = reader.read_i32()?;
        let _condition_offsets_offset = reader.read_i32()?;
        let _condition_offsets_count = reader.read_i32()?;
        let _name_block_offset = reader.read_i32()?;
        let name_length = reader.read_i32()?;
        let _unk_offset1 = reader.read_i32()?;
        reader.assert::<i32>(0)?;
        let _unk_offset2 = reader.read_i32()?;
        reader.assert::<i32>(0)?;

        let data_start = reader.position();
        reader.assert::<i32>(1)?;
        let unk70 = reader.read_i32()?;
        let unk74 = reader.read_i32()?;
        let unk78 = reader.read_i32()?;
        let unk7c = reader.read_i32()?;
        if long {
            reader.assert::<i32>(0)?;
        }

        let _state_groups_offset = read_varint(reader, long)?;
        assert_varint(reader, long, state_group_count as i64)?;
        let name_offset = read_varint(reader, long)? as u64;
        assert_varint(reader, long, name_length as i64)?;
        let unk_null = if int_vers == 1 { 0 } else { -1 };
        assert_varint(reader, long, unk_null)?;
        assert_varint(reader, long, unk_null)?;

        let name = if name_length > 0 {
            Some(reader.get_utf16(data_start + name_offset)?)
        } else {
            None
        };

        //State group headers
        let mut group_state_offsets: Vec<(i64, Vec<i64>)> = Vec::with_capacity(state_group_count);
        for _ in 0..state_group_count {
            let id = read_varint(reader, long)?;
            let offsets = Self::read_state_group(reader, long, data_start, state_size as i64)?;
            if group_state_offsets.iter().any(|(g, _)| *g == id) {
                return Err("Duplicate state group ID.".to_string().into());
            }
            group_state_offsets.push((id, offsets));
        }

        let mut states: HashMap<i64, State> = HashMap::with_capacity(state_count);
        for _ in 0..state_count {
            let key = (reader.position() - data_start) as i64;
            states.insert(key, State::from_reader(reader, long, data_start)?);
        }

        let mut conditions: HashMap<i64, ConditionRef> = HashMap::with_capacity(condition_count);
        for _ in 0..condition_count {
            let key = (reader.position() - data_start) as i64;
            conditions.insert(key, Condition::from_reader(reader, long, data_start)?.into_ref());
        }

        for state in states.values_mut() {
            state.get_conditions(&conditions)?;
        }

        let mut state_groups = BTreeMap::new();
        for (group_id, offsets) in &group_state_offsets {
            let (group, state_ids) = Self::take_states(state_size as i64, offsets, &mut states)?;
            for state in group.values() {
                for cond in &state.conditions {
                    Condition::resolve(cond, &state_ids, &conditions)?;
                }
            }
            state_groups.insert(*group_id, group);
        }

        if !states.is_empty() {
            return Err("Orphaned states found.".to_string().into());
        }

        Ok(Self { long_format: long, version, name, unk70, unk74, unk78, unk7c, state_groups })
    }

    fn to_writer(&mut self, writer: &mut BinaryWriter) -> Result<(), BinaryWriterError> {
        writer.big_endian = false;
        let long = self.long_format;
        let state_size: usize = if long { 0x48 } else { 0x24 };

        writer.write_bytes(if long { b"fsSL" } else { b"fSSL" })?;
        writer.write_i32(1)?;
        let int_vers = self.version.to_u32();
        writer.write_u32(int_vers)?;
        writer.write_u32(int_vers)?;

        writer.write_i32(0x54)?;
        writer.reserve::<i32>("DataSize")?;
        writer.write_i32(6)?;

        writer.write_i32(if long { 0x48 } else { 0x2C })?;
        writer.write_i32(1)?;
        writer.write_i32(if long { 0x20 } else { 0x10 })?;

        writer.write_i32(self.state_groups.len() as i32)?;
        writer.write_i32(state_size as i32)?;
        let state_total: usize = self.state_groups.values()
            .map(|g| if g.len() == 1 { g.len() } else { g.len() + 1 })
            .sum();

        writer.write_i32(state_total as i32)?;
        writer.write_i32(if long { 0x38 } else { 0x1C })?;

        writer.reserve::<i32>("ConditionCount")?;
        writer.write_i32(if long { 0x18 } else { 0x10 })?;

        writer.reserve::<i32>("CommandCallCount")?;
        writer.write_i32(if long { 0x10 } else { 0x8 })?;

        writer.reserve::<i32>("CommandArgCount")?;
        writer.reserve::<i32>("ConditionOffsetsOffset")?;
        writer.reserve::<i32>("ConditionOffsetsCount")?;
        writer.reserve::<i32>("NameBlockOffset")?;

        let name_len = self.name.as_ref()
            .map_or(0, |n| n.encode_utf16().count() + 1);

        writer.write_i32(name_len as i32)?;
        writer.reserve::<i32>("UnkOffset1")?;
        writer.write_i32(0)?;
        writer.reserve::<i32>("UnkOffset2")?;
        writer.write_i32(0)?;

        let data_start = writer.position() as i64;
        writer.write_i32(1)?;
        writer.write_i32(self.unk70)?;
        writer.write_i32(self.unk74)?;
        writer.write_i32(self.unk78)?;
        writer.write_i32(self.unk7c)?;
        if long {
            writer.write_i32(0)?;
        }

        reserve_varint(writer, long, "StateGroupsOffset")?;
        write_varint(writer, long, self.state_groups.len() as i64)?;
        reserve_varint(writer, long, "NameOffset")?;
        write_varint(writer, long, name_len as i64)?;
        let unk_null = if int_vers == 1 { 0 } else { -1 };
        write_varint(writer, long, unk_null)?;
        write_varint(writer, long, unk_null)?;

        let group_ids: Vec<i64> = self.state_groups.keys().copied().collect();
        let state_ids: HashMap<i64, Vec<i64>> = self
            .state_groups
            .iter()
            .map(|(g, states)| (*g, states.keys().copied().collect()))
            .collect();

        if self.state_groups.is_empty() {
            fill_varint(writer, long, "StateGroupsOffset", -1)?;
        } else {
            fill_varint(writer, long, "StateGroupsOffset", writer.position() as i64 - data_start)?;
            for &g in &group_ids {
                write_varint(writer, long, g)?;
                reserve_varint(writer, long, &format!("StateGroup{g}:StatesOffset1"))?;
                write_varint(writer, long, self.state_groups[&g].len() as i64)?;
                reserve_varint(writer, long, &format!("StateGroup{g}:StatesOffset2"))?;
            }
        }

        let mut state_offsets: HashMap<i64, HashMap<i64, i64>> = HashMap::new();
        let mut weird_state_offsets: Vec<(u64, u64)> = Vec::new();
        for &g in &group_ids {
            let mut offsets = HashMap::new();
            let here = writer.position() as i64 - data_start;
            fill_varint(writer, long, &format!("StateGroup{g}:StatesOffset1"), here)?;
            fill_varint(writer, long, &format!("StateGroup{g}:StatesOffset2"), here)?;

            let first_state_offset = writer.position();
            for &s in &state_ids[&g] {
                offsets.insert(s, writer.position() as i64 - data_start);
                self.state_groups[&g][&s].write_header(writer, long, g, s)?;
            }
            if self.state_groups[&g].len() > 1 {
                weird_state_offsets.push((first_state_offset, writer.position()));
                writer.write_bytes(&vec![0u8; state_size])?; // placeholder, overwritten at the end
            }
            state_offsets.insert(g, offsets);
        }

        fn add_condition(list: &mut Vec<ConditionRef>, cond: &ConditionRef) {
            if list.iter().any(|c| Rc::ptr_eq(c, cond)) {
                return;
            }
            list.push(cond.clone());
            let subs = cond.borrow().subconditions.clone();
            for sub in &subs {
                add_condition(list, sub);
            }
        }

        let mut conditions: HashMap<i64, Vec<ConditionRef>> = HashMap::new();
        for &g in &group_ids {
            let mut list = Vec::new();
            for state in self.state_groups[&g].values() {
                for cond in &state.conditions {
                    add_condition(&mut list, cond);
                }
            }
            conditions.insert(g, list);
        }
        let condition_total: usize = conditions.values().map(|l| l.len()).sum();
        writer.fill::<i32>("ConditionCount", condition_total as i32)?;

        let mut condition_offsets: HashMap<usize, i64> = HashMap::new();
        for &g in &group_ids {
            for (i, cond) in conditions[&g].iter().enumerate() {
                condition_offsets.insert(cond_key(cond), writer.position() as i64 - data_start);
                cond.borrow().write_header(writer, long, g, i, &state_offsets[&g])?;
            }
        }

        let mut commands: Vec<CommandCall> = Vec::new();
        for &g in &group_ids {
            for &s in &state_ids[&g] {
                self.state_groups[&g][&s].write_command_calls(writer, long, g, s, data_start, &mut commands)?;
            }
            for (i, cond) in conditions[&g].iter().enumerate() {
                cond.borrow().write_command_calls(writer, long, g, i, data_start, &mut commands)?;
            }
        }
        writer.fill::<i32>("CommandCallCount", commands.len() as i32)?;
        let arg_total: usize = commands.iter().map(|c| c.arguments.len()).sum();
        writer.fill::<i32>("CommandArgCount", arg_total as i32)?;

        for (i, command) in commands.iter().enumerate() {
            command.write_args(writer, long, i, data_start)?;
        }

        writer.fill::<i32>("ConditionOffsetsOffset", (writer.position() as i64 - data_start) as i32)?;
        let mut condition_offsets_count = 0usize;
        for &g in &group_ids {
            for &s in &state_ids[&g] {
                condition_offsets_count += self.state_groups[&g][&s].write_condition_offsets(writer, long, g, s, data_start, &condition_offsets)?;
            }
            for (i, cond) in conditions[&g].iter().enumerate() {
                condition_offsets_count += cond.borrow().write_condition_offsets(writer, long, g, i, data_start, &condition_offsets)?;
            }
        }
        writer.fill::<i32>("ConditionOffsetsCount", condition_offsets_count as i32)?;

        for &g in &group_ids {
            for (i, cond) in conditions[&g].iter().enumerate() {
                cond.borrow().write_evaluator(writer, long, g, i, data_start)?;
            }
        }
        for (i, command) in commands.iter().enumerate() {
            command.write_bytecode(writer, long, i, data_start)?;
        }

        writer.fill::<i32>("NameBlockOffset", (writer.position() as i64 - data_start) as i32)?;
        match &self.name {
            None => fill_varint(writer, long, "NameOffset", -1)?,
            Some(name) => {
                writer.pad(2)?;
                fill_varint(writer, long, "NameOffset", writer.position() as i64 - data_start)?;
                for unit in name.encode_utf16() {
                    writer.write_u16(unit)?;
                }
                writer.write_u16(0)?;
            }
        }
        let end = (writer.position() as i64 - data_start) as i32;
        writer.fill::<i32>("UnkOffset1", end)?;
        writer.fill::<i32>("UnkOffset2", end)?;
        writer.fill::<i32>("DataSize", end)?;

        if int_vers == 1 {
            writer.pad(4)?;
        } else if int_vers == 2 {
            writer.pad(0x10)?;
        }

        //Dummy states are copies of each group's first state, made after all offsets are filled.
        for (src, dst) in weird_state_offsets {
            let src = src as usize;
            let bytes = writer.take_slice(src..src+state_size);
            writer.with_position(dst, |w| w.write_bytes(&bytes))?;
        }

        Ok(())
    }

}
