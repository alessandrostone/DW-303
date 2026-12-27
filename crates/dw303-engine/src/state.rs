//! The one saved-state codec, shared by every plug-in format and the app.
//! Main thread only: it allocates.
//!
//! A parameter record (RAVET layout: product, u32 version, u32 count, then
//! ID/f32 pairs) followed, from version 2, by a u32 length and the pattern
//! memory. Version 1 and 2 hold exactly parameters 1 to 12. Version 3 may hold
//! any set of parameters: missing ones take their default and unknown ones are
//! ignored, so adding a parameter needs no new version. The Randomize settings are
//! stored among them, under IDs no parameter may use, when any is changed.
use crate::{
    link::{Memory, RandomSetting, RandomSettings},
    params,
};

const PRODUCT: [u8; 8] = *b"DJWDW303";
const HEADER: usize = 16;
/// Parameters of versions 1 and 2, the first entries of `DESCRIPTORS`.
const ORIGINAL: usize = 12;
/// Record ID of the first Randomize setting; the others follow in
/// `RandomSetting::ALL` order. Permanent, like the parameter IDs.
const RANDOM: u32 = 1001;
const SETTINGS: usize = RandomSetting::ALL.len();
/// Everything a session holds.
pub type Session = ([f32; params::COUNT], Memory, RandomSettings);
/// Largest accepted file or host chunk; a valid state is far smaller.
pub const MAXIMUM_BYTES: usize = 64 * 1024;

/// Encode a session. While every later parameter and
/// every Randomize setting is at its default this writes
/// version 2, which older DW-303 releases can open.
pub fn encode(
    values: [f32; params::COUNT],
    memory: &Memory,
    random: RandomSettings,
) -> Option<Vec<u8>> {
    params::schema().ok()?.state(values).ok()?;
    let settings = if random == RandomSettings::default() {
        0
    } else {
        SETTINGS
    };
    let extended = settings > 0
        || values[ORIGINAL..]
            .iter()
            .zip(&params::DESCRIPTORS[ORIGINAL..])
            .any(|(value, d)| *value != d.default);
    let (version, count) = if extended {
        (3u32, params::COUNT)
    } else {
        (2, ORIGINAL)
    };
    let mut bytes = Vec::with_capacity(HEADER + (count + settings) * 8 + 4 + Memory::ENCODED_SIZE);
    bytes.extend(PRODUCT);
    bytes.extend(version.to_le_bytes());
    bytes.extend(((count + settings) as u32).to_le_bytes());
    for (d, value) in params::DESCRIPTORS.iter().zip(values).take(count) {
        bytes.extend(d.id.0.to_le_bytes());
        // Negative zero is stored as zero, as RAVET's encoder does.
        bytes.extend((value + 0.0).to_le_bytes());
    }
    for (id, value) in (RANDOM..).zip(random.to_bytes()).take(settings) {
        bytes.extend(id.to_le_bytes());
        bytes.extend(f32::from(value).to_le_bytes());
    }
    bytes.extend((Memory::ENCODED_SIZE as u32).to_le_bytes());
    let start = bytes.len();
    bytes.resize(start + Memory::ENCODED_SIZE, 0);
    memory.encode(&mut bytes[start..]).ok()?;
    Some(bytes)
}

/// Decode a complete session of any version; damage of any kind is `None`.
pub fn decode(bytes: &[u8]) -> Option<Session> {
    let (header, rest) = bytes.split_at_checked(HEADER)?;
    if header[..8] != PRODUCT {
        return None;
    }
    let version = word(&header[8..12])?;
    let count = word(&header[12..])? as usize;
    if !(1..=3).contains(&version) || (version < 3 && count != ORIGINAL) {
        return None;
    }
    let (record, rest) = rest.split_at_checked(count.checked_mul(8)?)?;
    let mut values = params::DESCRIPTORS.map(|d| d.default);
    let mut random = RandomSettings::default();
    let mut seen = [false; params::COUNT + SETTINGS];
    for pair in record.as_chunks::<8>().0 {
        let id = word(&pair[..4])?;
        let value = f32::from_bits(word(&pair[4..])?);
        match params::DESCRIPTORS.iter().position(|d| d.id.0 == id) {
            Some(index) if !seen[index] && (version == 3 || index < ORIGINAL) => {
                seen[index] = true;
                values[index] = value;
            }
            None if version == 3 => {
                let index = id.wrapping_sub(RANDOM) as usize;
                if let Some(setting) = RandomSetting::ALL.get(index) {
                    if core::mem::replace(&mut seen[params::COUNT + index], true) {
                        return None;
                    }
                    // A value from a later release, such as a new scale, stays at its default.
                    if (0.0..=255.0).contains(&value) && value.fract() == 0.0 {
                        random.set(*setting, value as u8);
                    }
                }
            }
            _ => return None,
        }
    }
    let values = *params::schema().ok()?.state(values).ok()?.values();
    if version == 1 {
        return rest
            .is_empty()
            .then(|| (values, crate::factory_memory(), random));
    }
    let (length, memory) = rest.split_at_checked(4)?;
    if word(length)? as usize != Memory::ENCODED_SIZE || memory.len() != Memory::ENCODED_SIZE {
        return None;
    }
    Some((values, Memory::decode(memory).ok()?, random))
}

fn word(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ravet_foundation::{ParameterDescriptor, ParameterSchema, ParameterState};

    fn sample() -> ([f32; params::COUNT], Memory) {
        let mut values = params::DESCRIPTORS.map(|d| d.default);
        values[1] = 0.25;
        let mut memory = Memory::default();
        memory.bank.patterns[7].steps[2].pitch = 9;
        (values, memory)
    }
    /// The record as versions 1 and 2 wrote it, through RAVET's own codec.
    fn original(version: u32, values: &[f32; params::COUNT]) -> Vec<u8> {
        let descriptors: [ParameterDescriptor<'static>; ORIGINAL] =
            core::array::from_fn(|i| params::DESCRIPTORS[i]);
        let schema = ParameterSchema::new(&descriptors).unwrap();
        let mut bytes = vec![0; HEADER + ORIGINAL * 8];
        schema
            .state(core::array::from_fn(|i| values[i]))
            .unwrap()
            .encode(PRODUCT, version, &mut bytes)
            .unwrap();
        bytes
    }
    #[test]
    fn default_lfo_writes_exactly_the_version_two_older_releases_read() {
        let (values, memory) = sample();
        let mut old = original(2, &values);
        old.extend((Memory::ENCODED_SIZE as u32).to_le_bytes());
        let start = old.len();
        old.resize(start + Memory::ENCODED_SIZE, 0);
        memory.encode(&mut old[start..]).unwrap();
        assert_eq!(
            encode(values, &memory, RandomSettings::default()).unwrap(),
            old
        );
        assert_eq!(
            decode(&old).unwrap(),
            (values, memory, RandomSettings::default())
        );
        assert_eq!(
            decode(&original(1, &values)).unwrap(),
            (values, crate::factory_memory(), RandomSettings::default())
        );
    }
    #[test]
    fn version_three_keeps_the_lfo_and_tolerates_other_parameter_sets() {
        let (mut values, memory) = sample();
        values[12] = 0.75;
        values[13] = 0.4;
        let bytes = encode(values, &memory, RandomSettings::default()).unwrap();
        assert_eq!(bytes[8], 3);
        assert_eq!(
            decode(&bytes).unwrap(),
            (values, memory.clone(), RandomSettings::default())
        );
        // It is still a valid RAVET record.
        let record = HEADER + params::COUNT * 8;
        let schema = params::schema().unwrap();
        let read = ParameterState::decode(schema, PRODUCT, 3, &bytes[..record]).unwrap();
        assert_eq!(*read.values(), values);
        // A later release's extra parameter is ignored.
        let mut later = bytes.clone();
        later[12] += 1;
        let extra = [900u32.to_le_bytes(), 5f32.to_le_bytes()].concat();
        later.splice(record..record, extra);
        assert_eq!(
            decode(&later).unwrap(),
            (values, memory.clone(), RandomSettings::default())
        );
        // Missing parameters take their defaults: this is what a build with only
        // the cutoff LFO (parameters 1 to 14) saved.
        let mut fewer = bytes.clone();
        fewer[12] = 14;
        fewer.drain(HEADER + 14 * 8..record);
        assert_eq!(values[14..], params::DESCRIPTORS.map(|d| d.default)[14..]);
        assert_eq!(
            decode(&fewer).unwrap(),
            (values, memory, RandomSettings::default())
        );
    }
    #[test]
    fn randomize_settings_are_kept_and_older_releases_ignore_them() {
        let (values, memory) = sample();
        let random = RandomSettings::from_bytes([20, 9, 60, 5, 40, 30, 20, 10]);
        let bytes = encode(values, &memory, random).unwrap();
        assert_eq!(bytes[8], 3);
        assert_eq!(decode(&bytes).unwrap(), (values, memory.clone(), random));
        let at = HEADER + params::COUNT * 8;
        // IDs unknown to a release, as these are to older ones, change nothing else.
        let mut unknown = bytes.clone();
        for n in 0..SETTINGS {
            unknown[at + n * 8 + 1] = 0x7F;
        }
        assert_eq!(
            decode(&unknown).unwrap(),
            (values, memory.clone(), RandomSettings::default())
        );
        // A scale or value this release does not know falls back alone.
        for value in [200f32, 2.5, -1.0, f32::NAN] {
            let mut later = bytes.clone();
            later[at + 4..at + 8].copy_from_slice(&value.to_le_bytes());
            let (_, _, read) = decode(&later).unwrap();
            assert_eq!(read.get(RandomSetting::Scale), 0);
            assert_eq!(read.get(RandomSetting::Key), 9);
        }
        let mut twice = bytes;
        twice[at + 8] = twice[at];
        assert!(decode(&twice).is_none());
        // No parameter may ever take these IDs.
        assert!(params::DESCRIPTORS.iter().all(|d| d.id.0 < RANDOM));
    }
    #[test]
    fn damage_is_rejected() {
        let (mut values, memory) = sample();
        values[13] = 0.4;
        let bytes = encode(values, &memory, RandomSettings::default()).unwrap();
        let record = HEADER + params::COUNT * 8;
        for length in [0, 7, 15, HEADER, record - 1, record + 3, bytes.len() - 1] {
            assert!(decode(&bytes[..length]).is_none(), "{length}");
        }
        let change = |at: usize, value: &[u8]| {
            let mut bad = bytes.clone();
            bad[at..at + value.len()].copy_from_slice(value);
            decode(&bad).is_none()
        };
        assert!(change(0, b"X"), "product");
        assert!(change(8, &[0]) && change(8, &[4]), "version");
        assert!(change(8, &[2]), "version 2 has twelve parameters");
        assert!(change(12, &[255; 4]), "count");
        assert!(change(HEADER, &[2]), "duplicate parameter");
        assert!(change(HEADER + 4, &f32::NAN.to_le_bytes()), "value");
        assert!(change(HEADER + 4, &2f32.to_le_bytes()), "range");
        assert!(change(record, &[0]), "memory length");
        assert!(change(record + 4, &[0]), "memory");
        let mut long = bytes.clone();
        long.push(0);
        assert!(decode(&long).is_none());
        values[0] = f32::NAN;
        assert!(encode(values, &memory, RandomSettings::default()).is_none());
    }
}
