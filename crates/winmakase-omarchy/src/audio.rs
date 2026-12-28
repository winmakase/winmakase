//! The volume and microphone keys.

use std::fs;
use std::time::Duration;

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    eCapture, eCommunications, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    STGM_READ,
};
use windows::core::{BSTR, GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR};

use crate::{Outcome, i18n, session, shell_commands};

fn devices() -> windows::core::Result<IMMDeviceEnumerator> {
    // SAFETY: COM is set up on this thread first. It is left set up, because the
    // process ends right after.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

/// The volume control of the default speakers or microphone.
fn endpoint(flow: EDataFlow) -> windows::core::Result<IAudioEndpointVolume> {
    let devices = devices()?;
    // SAFETY: plain calls on a live interface.
    unsafe {
        devices
            .GetDefaultAudioEndpoint(flow, eConsole)?
            .Activate(CLSCTX_ALL, None)
    }
}

/// What Windows' own page of sounds sets the default device with. Windows doesn't document it.
/// The shell's audio panel uses it too. Only the last is called; the others give it its place.
#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn get_mix_format(&self) -> HRESULT;
    fn get_device_format(&self) -> HRESULT;
    fn reset_device_format(&self) -> HRESULT;
    fn set_device_format(&self) -> HRESULT;
    fn get_processing_period(&self) -> HRESULT;
    fn set_processing_period(&self) -> HRESULT;
    fn get_share_mode(&self) -> HRESULT;
    fn set_share_mode(&self) -> HRESULT;
    fn get_property_value(&self) -> HRESULT;
    fn set_property_value(&self) -> HRESULT;
    fn set_default_endpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
}

/// CPolicyConfigClient
const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn id_of(device: &IMMDevice) -> windows::core::Result<HSTRING> {
    // SAFETY: the name ends in a NUL, and is ours to free.
    unsafe {
        let id = device.GetId()?;
        let copy = HSTRING::from_wide(id.as_wide());
        CoTaskMemFree(Some(id.0.cast()));
        Ok(copy)
    }
}

/// As Windows' own page has it, such as "Speakers (Realtek Audio)".
fn name_of(device: &IMMDevice) -> windows::core::Result<String> {
    // PKEY_Device_FriendlyName
    const KEY: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };
    // SAFETY: a plain call on a live interface; the value is freed when dropped.
    let value = unsafe { device.OpenPropertyStore(STGM_READ)?.GetValue(&KEY)? };
    Ok(BSTR::try_from(&value)?.to_string())
}

/// The one after `current`, and after the last comes the first. The first too when the one in
/// use is not among them.
fn after(current: Option<&HSTRING>, all: &[HSTRING]) -> Option<usize> {
    let at = all.iter().position(|id| Some(id) == current);
    (!all.is_empty()).then(|| at.map_or(0, |at| (at + 1) % all.len()))
}

/// Has the sound go to the next output, and says its name, its volume and whether it is muted.
/// None when there is no output.
fn take_next_output() -> windows::core::Result<Option<(String, i32, bool)>> {
    let devices = devices()?;
    // SAFETY: plain calls on live interfaces, and the id outlives the call it is for.
    unsafe {
        let found = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut outputs = Vec::new();
        for index in 0..found.GetCount()? {
            let device = found.Item(index)?;
            outputs.push((id_of(&device)?, device));
        }
        // Windows doesn't say in which order it gives them.
        outputs.sort_by(|one, other| one.0.cmp(&other.0));
        let ids: Vec<HSTRING> = outputs.iter().map(|(id, _)| id.clone()).collect();
        let in_use = |role| devices.GetDefaultAudioEndpoint(eRender, role);
        let current = in_use(eConsole).and_then(|device| id_of(&device)).ok();
        let Some(next) = after(current.as_ref(), &ids) else {
            return Ok(None);
        };
        let (id, device) = &outputs[next];
        if current.as_ref() != Some(id) {
            let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
            for role in [eConsole, eMultimedia, eCommunications] {
                policy
                    .set_default_endpoint(PCWSTR(id.as_ptr()), role)
                    .ok()?;
            }
        }
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let percent = moved(volume.GetMasterVolumeLevelScalar()?, 0);
        Ok(Some((
            name_of(device)?,
            percent,
            volume.GetMute()?.as_bool(),
        )))
    }
}

/// `omarchy-audio-output-switch`
pub fn switch_output(_: &[String]) -> Outcome {
    let next = take_next_output()
        .map_err(|error| format!("could not change the sound's output: {}", error.message()))?;
    let Some((name, percent, muted)) = next else {
        let none = i18n::text("audio.noDevices", &[]);
        shell_commands::show_osd("", &none, "", "", "");
        return Err(none);
    };
    let icon = match percent {
        _ if muted => "volume-muted",
        0 => "volume-muted",
        1..=33 => "volume-low",
        34..=66 => "volume-medium",
        _ => "volume-high",
    };
    shell_commands::show_osd(icon, &name, "", "", "");
    Ok(0)
}

enum Change {
    Mute,
    By(i32),
}

fn parse(action: &str) -> Option<Change> {
    match action {
        "raise" => Some(Change::By(5)),
        "lower" => Some(Change::By(-5)),
        "mute-toggle" => Some(Change::Mute),
        _ => action
            .starts_with(['+', '-'])
            .then(|| action.parse().ok().map(Change::By))?,
    }
}

/// The percentage to go to from `level`, which is between 0 and 1.
fn moved(level: f32, by: i32) -> i32 {
    ((level * 100.0).round() as i32 + by).clamp(0, 100)
}

fn change(volume: &IAudioEndpointVolume, change: &Change) -> windows::core::Result<(i32, bool)> {
    // SAFETY: plain calls on a live interface; the null context names no caller.
    unsafe {
        let level = volume.GetMasterVolumeLevelScalar()?;
        match change {
            Change::Mute => {
                let muted = !volume.GetMute()?.as_bool();
                volume.SetMute(muted, std::ptr::null())?;
                Ok((moved(level, 0), muted))
            }
            Change::By(by) => {
                let percent = moved(level, *by);
                volume.SetMasterVolumeLevelScalar(percent as f32 / 100.0, std::ptr::null())?;
                volume.SetMute(false, std::ptr::null())?;
                Ok((percent, false))
            }
        }
    }
}

/// Some keyboards send mute twice for one press.
fn bounced() -> bool {
    let Some(dir) = session::runtime_dir() else {
        return false;
    };
    let file = session::to_windows(&dir).join("omarchy-audio-output-volume-mute-toggle.last");
    let recent = fs::metadata(&file)
        .and_then(|file| file.modified())
        .is_ok_and(|at| {
            at.elapsed()
                .is_ok_and(|ago| ago < Duration::from_millis(250))
        });
    if !recent {
        let _ = fs::write(&file, "");
    }
    recent
}

/// `omarchy-audio-output-volume <raise|lower|mute-toggle|+N|-N>`
pub fn output(args: &[String]) -> Outcome {
    const USAGE: &str = "Usage: omarchy-audio-output-volume <raise|lower|mute-toggle|+N|-N>";
    let action = args.first().and_then(|action| parse(action)).ok_or(USAGE)?;
    if matches!(action, Change::Mute) && bounced() {
        return Ok(0);
    }
    let (percent, muted) = endpoint(eRender)
        .and_then(|volume| change(&volume, &action))
        .map_err(|error| format!("could not change the volume: {}", error.message()))?;
    let icon = if muted || percent == 0 {
        "volume-muted"
    } else {
        "volume-high"
    };
    shell_commands::show_osd(icon, "", &percent.to_string(), "", "");
    Ok(0)
}

/// `omarchy-audio-input-mute`
pub fn input(_: &[String]) -> Outcome {
    let muted = endpoint(eCapture).and_then(|volume| change(&volume, &Change::Mute));
    let (icon, key) = match muted {
        Ok((_, true)) => ("microphone-muted", "audio.micMuted"),
        Ok((_, false)) => ("microphone", "audio.micOn"),
        Err(_) => ("microphone-off", "audio.noMicrophone"),
    };
    shell_commands::show_osd(icon, &i18n::text(key, &[]), "", "", "");
    if muted.is_ok() {
        Ok(0)
    } else {
        Err("No microphone found.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_never_leaves_the_scale() {
        assert_eq!(moved(0.98, 5), 100);
        assert_eq!(moved(0.02, -5), 0);
        // 0.29 is stored a hair low; it is still 29.
        assert_eq!(moved(0.29, 1), 30);
    }

    #[test]
    fn after_the_last_output_comes_the_first() {
        let all = ["a", "b", "c"].map(HSTRING::from);
        let next = |current: &str| after(Some(&HSTRING::from(current)), &all);
        assert_eq!(
            [next("a"), next("c"), next("gone")],
            [Some(1), Some(0), Some(0)]
        );
        assert_eq!(after(None, &all), Some(0), "nothing is in use");
        assert_eq!(after(Some(&all[0]), &all[..1]), Some(0), "the only one");
        assert_eq!(after(None, &[]), None);
    }

    #[test]
    fn only_the_documented_actions_are_taken() {
        assert!(matches!(parse("+1"), Some(Change::By(1))));
        assert!(matches!(parse("lower"), Some(Change::By(-5))));
        for wrong in ["5", "+", "louder", ""] {
            assert!(parse(wrong).is_none(), "{wrong}");
        }
    }
}
