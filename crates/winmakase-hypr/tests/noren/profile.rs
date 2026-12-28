//! What asked for something is known on the desk's thread, too.

use crate::rig::{Rig, app, handle};
use noren_core::fake::FakeDesk;
use winmakase_hypr::backend::noren::{Causes, Listener, Noren};
use winmakase_hypr::backend::{Action, Backend};
use winmakase_profile::{Cause, Kind, set_cause};

#[test]
fn a_chords_number_goes_along_to_the_desk_and_no_title_does() {
    let folder = std::env::temp_dir().join(format!("winmakase-noren-{}", std::process::id()));
    winmakase_profile::start_in(&folder, "hypr", winmakase_profile::build!()).unwrap();

    let causes = Causes::default();
    let mut rig = Rig::new();
    let mut desk = noren_core::Noren::new(FakeDesk::new());
    desk.profile_to(causes.sink());
    let keeper = crate::rig::Told(rig.clock.clone(), desk.mind().clone());
    rig.noren = Noren::new(desk.mind().clone(), keeper, causes, Listener::default());
    rig.desk = desk;
    rig.desk
        .monitors(1000, 1000, vec![crate::rig::monitor(1, 96)]);
    rig.open(app("one", 1));
    rig.open(app("two", 2));

    let chord = Cause::next(Kind::Key).unwrap();
    set_cause(Some(chord));
    rig.noren.run(&Action::FocusWindow(handle(1))).unwrap();
    set_cause(None);
    let mut desk = rig.desk;
    std::thread::spawn(move || {
        for now in 0..5 {
            desk.step(100_000 + now);
        }
        assert_eq!(winmakase_profile::cause(), None, "as it was");
    })
    .join()
    .unwrap();
    winmakase_profile::finish();

    let files = std::fs::read_dir(&folder).unwrap();
    let text = |file: std::io::Result<std::fs::DirEntry>| std::fs::read(file.unwrap().path());
    let all: Vec<u8> = files.flat_map(|file| text(file).unwrap()).collect();
    let all = String::from_utf8(all).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let number = format!("{chord}");
    for event in ["noren-ask", "noren-focus", "noren-settled"] {
        let of_the_chord = |line: &&str| line.contains(event) && line.contains(&number);
        assert!(
            all.lines().any(|line| of_the_chord(&line)),
            "{event} of {number} in {all}"
        );
    }
    assert!(
        all.lines().any(|line| line.contains("noren-focus")
            && line.contains(&number)
            && line.contains("trigger=FocusWindow")),
        "{all}"
    );
    assert!(!all.contains("title"), "{all}");
}
