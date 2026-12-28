//! A task in Windows' scheduler that begins when this user signs in. Everybody may have one for
//! themselves, with no administrator and no question.

use std::path::Path;

use windows::Win32::Foundation::{E_UNEXPECTED, ERROR_FILE_NOT_FOUND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::TaskScheduler::{
    ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Result as Said};

use crate::rights;

/// Each user of this PC has another, as only its owner may change a task.
pub fn name() -> Result<String, String> {
    let me = rights::me().map_err(|error| error.to_string())?;
    Ok(format!("Winmakase {me}"))
}

fn folder() -> Said<ITaskFolder> {
    let none = VARIANT::default();
    // SAFETY: `ask` has started COM on this thread.
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        service.Connect(&none, &none, &none, &none)?;
        service.GetFolder(&BSTR::from("\\"))
    }
}

/// On a thread of its own: the keeper's has windows, and COM would have a say in those.
fn ask<T: Send>(what: impl FnOnce(&ITaskFolder) -> Said<T> + Send) -> Said<T> {
    let asked = move || {
        // SAFETY: it is ended after the last of what came from it is gone.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let done = folder().and_then(|folder| what(&folder));
            CoUninitialize();
            done
        }
    };
    let done = std::thread::scope(|scope| scope.spawn(asked).join());
    done.unwrap_or_else(|_| Err(E_UNEXPECTED.into()))
}

/// Whether it is turned on, and nothing when there is none.
pub fn state() -> Option<bool> {
    let name = name().ok()?;
    // SAFETY: the name is one of Windows' own texts.
    let on = ask(|folder| unsafe { folder.GetTask(&BSTR::from(name))?.Enabled() });
    on.ok().map(|on| on.as_bool())
}

fn text(sid: &str, program: &Path, on: bool) -> String {
    let program = program.display().to_string();
    let program = program.replace('&', "&amp;").replace('<', "&lt;");
    // A task ends after three days and with the mains unless it says otherwise, and its program
    // gets less of the processors, the disk and the memory than one that a user starts.
    format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Starts Winmakase when you sign in. To turn it off: winmakase autostart off</Description></RegistrationInfo>
<Triggers><LogonTrigger><UserId>{sid}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="user"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings>
<Enabled>{on}</Enabled>
<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
<Priority>4</Priority>
</Settings>
<Actions Context="user"><Exec><Command>{program}</Command><Arguments>sign-in</Arguments></Exec></Actions>
</Task>"#
    )
}

/// One that is there already gets this program.
pub fn put(program: &Path, on: bool) -> Result<(), String> {
    let me = rights::me().map_err(|error| error.to_string())?;
    let (name, text) = (name()?, text(&me, program, on));
    // Said, as one that an administrator's terminal makes is an administrator's otherwise.
    let rights = format!("D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;{me})");
    let put = ask(|folder| {
        let (name, text) = (BSTR::from(name), BSTR::from(text));
        let (none, rights) = (VARIANT::default(), VARIANT::from(BSTR::from(rights)));
        let (how, who) = (TASK_CREATE_OR_UPDATE.0, TASK_LOGON_INTERACTIVE_TOKEN);
        // SAFETY: the texts are Windows' own.
        unsafe { folder.RegisterTask(&name, &text, how, &none, &none, who, &rights) }.map(drop)
    });
    put.map_err(|error| error.message())
}

pub fn take_away() -> Result<(), String> {
    let name = name()?;
    // SAFETY: as above.
    let gone = ask(|folder| unsafe { folder.DeleteTask(&BSTR::from(name), 0) });
    match gone {
        Err(error) if error.code() != ERROR_FILE_NOT_FOUND.to_hresult() => Err(error.message()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows refuses the whole task otherwise. What is told apart is the folder of a user
    /// called Tom & Jerry.
    #[test]
    fn a_folder_of_any_name_can_stand_in_it() {
        let program = Path::new(r"C:\Users\Tom & Jerry\winmakase-session.exe");
        let text = text("S-1-5-21-1", program, true);
        assert!(
            text.contains(r"<Command>C:\Users\Tom &amp; Jerry\winmakase-session.exe</Command>")
        );
    }
}
