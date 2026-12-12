// Include the source WAVs verbatim in the Windows image. Tests also validate them on Linux.
macro_rules! wav {
    ($file:literal) => {{
        const BYTES: &[u8] = include_bytes!(concat!("../assets/voice/", $file));
        static CLIP: Aligned<{ BYTES.len() }> =
            Aligned(*include_bytes!(concat!("../assets/voice/", $file)));
        &CLIP.0
    }};
}

// PlaySoundW uses a wide pointer in its signature, even when it receives raw WAV bytes.
#[repr(align(4))]
struct Aligned<const N: usize>([u8; N]);

pub fn clip(cue: &str) -> Option<&'static [u8]> {
    let phrase = cue
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .to_ascii_lowercase();
    Some(match phrase.as_str() {
        "jab" => wav!("jab.wav"),
        "cross" => wav!("cross.wav"),
        "lead hook" => wav!("lead_hook.wav"),
        "rear hook" => wav!("rear_hook.wav"),
        "lead uppercut" => wav!("lead_uppercut.wav"),
        "rear uppercut" => wav!("rear_uppercut.wav"),
        "counter now" => wav!("counter_now.wav"),
        "slip left" => wav!("slip_left.wav"),
        "slip right" => wav!("slip_right.wav"),
        "bob" => wav!("bob.wav"),
        "weave" => wav!("weave.wav"),
        "block" => wav!("block.wav"),
        "high guard" | "guard" => wav!("high_guard.wav"),
        "back to guard" => wav!("back_to_guard.wav"),
        "step forward" => wav!("step_forward.wav"),
        "step back" => wav!("step_back.wav"),
        "step left" => wav!("step_left.wav"),
        "step right" => wav!("step_right.wav"),
        "pivot" => wav!("pivot.wav"),
        "ready" => wav!("ready.wav"),
        "begin" => wav!("begin.wav"),
        "rest" => wav!("rest.wav"),
        "round complete" => wav!("round_complete.wav"),
        "too early" => wav!("too_early.wav"),
        "too late" => wav!("too_late.wav"),
        "out of range" => wav!("out_of_range.wav"),
        _ if phrase.starts_with("round complete.") => wav!("round_complete.wav"),
        _ if phrase.starts_with("early ") => wav!("too_early.wav"),
        _ if phrase.starts_with("late ") => wav!("too_late.wav"),
        _ if phrase.starts_with("you were outside the punch")
            || phrase.starts_with("the counter fell short")
            || phrase.starts_with("you stepped out of reach") =>
        {
            wav!("out_of_range.wav")
        }
        _ => return None,
    })
}

#[cfg(target_os = "windows")]
#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u16, module: *mut core::ffi::c_void, flags: u32) -> i32;
}

#[cfg(target_os = "windows")]
pub fn play(bytes: &'static [u8]) -> bool {
    const ASYNC: u32 = 0x0001;
    const NO_DEFAULT: u32 = 0x0002;
    const MEMORY: u32 = 0x0004;
    // Async playback can outlive the call. Embedded bytes live for the process lifetime.
    unsafe {
        PlaySoundW(
            bytes.as_ptr().cast(),
            core::ptr::null_mut(),
            ASYNC | NO_DEFAULT | MEMORY,
        ) != 0
    }
}

#[cfg(target_os = "windows")]
pub fn stop() {
    // Passing NULL stops this process's previous PlaySound playback.
    unsafe { PlaySoundW(core::ptr::null(), core::ptr::null_mut(), 0) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_manifest_maps_each_phrase_to_the_exact_pcm_bytes() {
        let manifest = include_str!("../assets/voice/cues.csv");
        let mut count = 0;
        for line in manifest.lines().skip(1) {
            let mut fields = line.split(',');
            let name = fields.next().unwrap();
            let phrase = fields.next().unwrap();
            let bytes = clip(phrase).unwrap_or_else(|| panic!("Missing embedded cue {name}"));
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/voice")
                .join(name);
            assert_eq!(bytes, std::fs::read(path).unwrap());
            assert_eq!(&bytes[..4], b"RIFF");
            assert_eq!(&bytes[8..12], b"WAVE");
            assert_eq!(bytes.as_ptr().align_offset(4), 0);
            assert_eq!(
                u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize + 8,
                bytes.len()
            );
            count += 1;
        }
        assert_eq!(count, 26);
        assert_eq!(clip("Guard."), clip("High guard."));
        assert!(clip("Start in stance and watch for the incoming punch.").is_none());
    }
}
