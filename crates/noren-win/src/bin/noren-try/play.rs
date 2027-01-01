//! Runs a script against Noren. One request on a line, and names are those the script
//! gave its windows:
//!
//!     app NAME [at=X,Y,W,H] [least=W,H] [most=W,H] [topmost] [fixed] [bare] [maximized]
//!              [minimized] [active] [stubborn] [pushy] [asks] [slow=MS] [level=HEX]
//!     run NAME PROGRAM [WORDS]       any other program, in the same job
//!     tell NAME WORDS                what `app.rs` understands: hang MS, flip, quit...
//!     adopt NAME AS                  names the dialog that NAME has opened
//!     kill NAME                      ends the program without asking it
//!     workspace WS | focus NAME | go left | send NAME WS | close NAME | float NAME on
//!     fullscreen NAME | leave NAME | gaps BETWEEN EDGE | keep WS on
//!     follow on                      the window under the mouse has the focus
//!     apart WS                       windows float there, at the size they came with
//!     monitors whole|split|left|none makes believe that the monitor is two, or two of which
//!                                    one has gone, or gone, and waits for `screen`
//!     screen [MS] | screen seen      until Noren has a set of monitors it did not have at
//!                                    the last `screen`, and what the profile says of it
//!     settle [MS]                    until the last request is carried out
//!     rest [MS]                      until nothing has happened for that long
//!     expect [shown=A,B] [hidden=C] [front=A|backdrop] [ontop=E] [loose=D] [pixels]
//!     until MS and what expect takes
//!     watch A,B | watched            how often and how long these were over a backdrop or
//!                                    beside all of them, or with `bare` how long there was
//!                                    only backdrop to see
//!     heard WHAT                     what the programs reported since the last time
//!     lines                          what the profile said since the last time
//!     view | stats | mark TEXT | wait MS | quit
//!     alttab N | click NAME | drag NAME X,Y
//!
//! `expect`, `until` and `watch` read Windows by themselves and do not ask Noren's desk.
//! They ask every window there is, so they are for the Sandbox only, as are those that
//! use the keyboard and the mouse.

use crate::{input, witness};
use noren_core::{
    Ask, Direction, Gaps, Millis, Mind, MonitorSeen, Press, Rect, Sink, Span, Style, WinId,
    WindowState, WindowView,
};
use noren_win::{Handle, Hwnd, Job, Look, Options, Shown, Whose, micros, millis};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::AsHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

type Answer = Result<String, String>;

#[derive(Default)]
struct Settings {
    script: Option<PathBuf>,
    profile: Option<PathBuf>,
    elevated: Option<String>,
}

impl Settings {
    fn read(words: &[String]) -> Result<Self, String> {
        let mut all = Self::default();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            let mut value = || words.next().ok_or(format!("{word} what?"));
            match word.as_str() {
                "--script" => all.script = Some(value()?.into()),
                "--profile" => all.profile = Some(value()?.into()),
                "--elevated" => all.elevated = Some(value()?.clone()),
                _ => return Err(format!("what is {word}?")),
            }
        }
        Ok(all)
    }
}

/// One line of the profile.
struct Line {
    at: u64,
    press: Option<u64>,
    text: String,
    settled: bool,
}

#[derive(Default)]
struct Heard {
    lines: Vec<Line>,
    /// How many of them `lines` has shown.
    shown: usize,
    /// Who said it, and what.
    reports: Vec<(String, String)>,
}

#[derive(Default)]
struct Ear {
    heard: Mutex<Heard>,
    news: Condvar,
}

impl Ear {
    fn open(&self) -> MutexGuard<'_, Heard> {
        self.heard
            .lock()
            .unwrap_or_else(|broken| broken.into_inner())
    }

    fn line(&self, press: Option<u64>, text: String, settled: bool) {
        let at = micros();
        self.open().lines.push(Line {
            at,
            press,
            text,
            settled,
        });
        self.news.notify_all();
    }

    /// Waits for something to be heard.
    fn wait<T>(&self, time: u64, mut find: impl FnMut(&mut Heard) -> Option<T>) -> Option<T> {
        let until = Instant::now() + Duration::from_millis(time);
        let mut heard = self.open();
        loop {
            if let Some(found) = find(&mut heard) {
                return Some(found);
            }
            let left = until.checked_duration_since(Instant::now())?;
            let woken = self.news.wait_timeout(heard, left);
            heard = woken.unwrap_or_else(|broken| broken.into_inner()).0;
        }
    }
}

struct Lines(Arc<Ear>);

impl Sink for Lines {
    fn micros(&mut self) -> u64 {
        micros()
    }

    fn line(&mut self, _: Millis, press: Option<Press>, span: &Span) {
        let settled = matches!(span, Span::Settled { .. });
        self.0
            .line(press.map(|press| press.0), span.to_string(), settled);
    }
}

struct Program {
    child: Child,
    input: ChildStdin,
}

struct Play {
    job: Arc<Job>,
    noren: Handle,
    ear: Arc<Ear>,
    programs: BTreeMap<String, Program>,
    windows: BTreeMap<String, Hwnd>,
    colours: BTreeMap<String, u32>,
    monitors: Arc<AtomicU8>,
    press: u64,
    /// How far `screen` has read the profile.
    screens: usize,
    watch: Option<Watch>,
}

/// The stand-in's part, for one that has no rules: whatever is new gets its place at once.
/// Until Noren has ended.
fn let_in(mind: &Mind, line: &noren_win::Line, news: &Receiver<()>) {
    loop {
        for window in mind.view().windows.iter().filter(|w| !w.placed) {
            // It may have closed meanwhile.
            let _ = mind.ask(millis(), None, None, Ask::Admit(window.win));
            line.step();
        }
        if news.recv().is_err() {
            return;
        }
    }
}

/// Looks at the real stacking order about four times a millisecond, so that a hidden
/// window which shows itself is seen whether or not Noren sees it.
struct Watch {
    stop: Arc<AtomicBool>,
    /// For each window: the name, the times it came up, the longest and the total, in
    /// microseconds.
    thread: JoinHandle<Vec<(String, usize, u64, u64)>>,
}

/// Watched under this name: nothing but the backdrop is in the middle of the right half
/// of the screen.
const BARE: &str = "bare";

fn watch(windows: Vec<(String, Hwnd)>) -> Watch {
    let stop = Arc::new(AtomicBool::new(false));
    let told = stop.clone();
    let thread = std::thread::spawn(move || {
        let mut seen: Vec<_> = windows
            .iter()
            .map(|(name, _)| (name.clone(), 0, 0, 0))
            .collect();
        let mut since: Vec<Option<u64>> = vec![None; windows.len()];
        let mut stopping = false;
        while !stopping {
            stopping = told.load(SeqCst);
            let order = witness::order();
            let backdrops = witness::ours("backdrop", &order);
            let backdrop = backdrops.first().copied();
            let backdrop = order.iter().position(|hwnd| Some(*hwnd) == backdrop);
            let now = micros();
            for (at, (_, hwnd)) in windows.iter().enumerate() {
                let height = order.iter().position(|other| other == hwnd);
                let up = if *hwnd == 0 {
                    witness::is_bare()
                } else {
                    let over = height.zip(backdrop);
                    over.is_some_and(|(window, ours)| window < ours)
                        || witness::sticks_out(*hwnd, &backdrops)
                };
                let up = up && !stopping;
                match (up, since[at]) {
                    (true, None) => since[at] = Some(now),
                    (false, Some(from)) => {
                        let (_, times, longest, total) = &mut seen[at];
                        *times += 1;
                        *longest = (now - from).max(*longest);
                        *total += now - from;
                        since[at] = None;
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        seen
    });
    Watch { stop, thread }
}

const WHOLE: u8 = 0;
const SPLIT: u8 = 1;
const NONE: u8 = 2;
const LEFT: u8 = 3;

pub fn run(words: &[String]) -> ExitCode {
    let settings = match Settings::read(words) {
        Ok(settings) => settings,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(2);
        }
    };
    let ear = Arc::new(Ear::default());
    let job = Arc::new(Job::new().expect("a job"));
    let mut programs = BTreeMap::new();
    let mut first = None;
    if let Some(name) = &settings.elevated {
        // It keeps the rights we have now, and we give up ours before we have a window.
        let colour = colour(0);
        let program = start(&job, &ear, name, &app_words(name, &[], colour));
        programs.insert(name.clone(), program.expect("a program"));
        crate::input::lower_ourselves();
        first = Some((name.clone(), colour));
    }
    // SAFETY: a constant.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let monitors = Arc::new(AtomicU8::new(WHOLE));
    let mode = monitors.clone();
    let options = Options {
        whose: Whose::Job(job.clone()),
        look: Look {
            backdrop: [26, 27, 38],
            dim: 128,
        },
        monitors: Box::new(move |all| choose(all, mode.load(SeqCst))),
        sink: Some(Box::new(Lines(ear.clone()))),
        cold: None,
        room: None,
        home: None,
        stop: None,
    };
    let (tell, news) = channel();
    let pulse = Box::new(move || {
        // Nobody listens any more on the way out.
        let _ = tell.send(());
    });
    let noren = Handle::start(options, pulse).expect("Noren");
    // Nobody else says what it is to look like, and it waits for that.
    let look = noren.ask(None, None, Ask::Style(Style::default()));
    look.expect("a look");
    let (mind, line) = (noren.mind().clone(), noren.line().clone());
    std::thread::spawn(move || let_in(&mind, &line, &news));
    let mut play = Play {
        job,
        noren,
        ear,
        programs,
        windows: BTreeMap::new(),
        colours: BTreeMap::new(),
        monitors,
        press: 0,
        screens: 0,
        watch: None,
    };
    let mut well = true;
    if let Some((name, colour)) = first {
        play.colours.insert(name.clone(), colour);
        println!("{}", say(&play.meet(&name)));
    }

    let input: Box<dyn BufRead> = match &settings.script {
        Some(path) => Box::new(BufReader::new(
            std::fs::File::open(path).expect("the script"),
        )),
        None => Box::new(std::io::stdin().lock()),
    };
    for line in input.lines() {
        let Ok(line) = line else { break };
        // Windows PowerShell can begin with a byte order mark.
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "quit" {
            break;
        }
        if settings.script.is_some() {
            println!("> {line}");
        }
        let answer = play.request(line);
        well &= answer.is_ok();
        println!("{}", say(&answer));
        // It fails when nobody listens any more, and then the input ends too.
        let _ = std::io::stdout().flush();
    }

    let Play {
        noren, ear, job, ..
    } = play;
    let outcome = noren.stop();
    // The programs end with the job.
    drop(job);
    let text: String = ear.open().lines.iter().map(line_text).collect();
    if let Some(path) = settings.profile {
        std::fs::write(&path, text).expect("somewhere to write");
    }
    println!("ended {:?}", outcome.counts);
    let opened = outcome.opened.iter();
    let opened: Vec<_> = opened
        .map(|(name, count)| format!("{count} {name}"))
        .collect();
    println!("opened {}", opened.join(", "));
    if well {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn say(answer: &Answer) -> String {
    match answer {
        Ok(text) if text.is_empty() => "ok".into(),
        Ok(text) => format!("ok {text}"),
        Err(why) => format!("no {why}"),
    }
}

/// Microseconds on the clock all pieces share, the keypress it follows from, and the
/// event with its fields.
fn line_text(line: &Line) -> String {
    let press = line.press.map_or("-".into(), |press| press.to_string());
    format!("{} {press} {}\n", line.at, line.text)
}

fn choose(mut all: Vec<MonitorSeen>, mode: u8) -> Vec<MonitorSeen> {
    all.sort_by_key(|monitor| monitor.rect.x);
    match mode {
        WHOLE => all,
        NONE => Vec::new(),
        LEFT => all.iter().flat_map(halves).step_by(2).collect(),
        _ => all.iter().flat_map(halves).collect(),
    }
}

/// Two monitors where there is one.
fn halves(monitor: &MonitorSeen) -> [MonitorSeen; 2] {
    let half = |rect: &Rect, right: bool| {
        let middle = monitor.rect.x + monitor.rect.w / 2;
        let (from, to) = if right {
            (rect.x.max(middle), rect.right())
        } else {
            (rect.x, rect.right().min(middle))
        };
        Rect::new(from, rect.y, to - from, rect.h)
    };
    [false, true].map(|right| MonitorSeen {
        model: format!("{} half {right}", monitor.model),
        rect: half(&monitor.rect, right),
        work: half(&monitor.work, right),
        ..monitor.clone()
    })
}

/// A colour of its own for each window, as Windows writes them: blue, green, red.
fn colour(number: usize) -> u32 {
    let hue = number as f64 * 0.618_034 % 1.0 * 6.0;
    let part = |shift: f64| {
        let distance = ((hue + shift) % 6.0 - 3.0).abs() - 1.0;
        (70.0 + 140.0 * distance.clamp(0.0, 1.0)) as u32
    };
    part(0.0) | part(4.0) << 8 | part(2.0) << 16
}

fn app_words(name: &str, words: &[&str], colour: u32) -> Vec<String> {
    let given = words.iter().map(|word| (*word).to_owned());
    let first = ["app".to_owned(), name.to_owned()];
    first
        .into_iter()
        .chain(given)
        .chain([format!("colour={colour:06x}")])
        .collect()
}

/// Starts ourselves in another role. The child does nothing until it is in the job.
fn start(job: &Job, ear: &Arc<Ear>, name: &str, words: &[String]) -> std::io::Result<Program> {
    let mut child = Command::new(std::env::current_exe()?)
        .args(words)
        // Not where we run from, or nobody could replace that folder meanwhile.
        .current_dir(r"C:\Windows")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    job.add(child.as_handle())?;
    let mut input = child.stdin.take().expect("piped");
    let output = child.stdout.take().expect("piped");
    let (ear, name) = (ear.clone(), name.to_owned());
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            ear.open().reports.push((name.clone(), line));
            ear.news.notify_all();
        }
    });
    writeln!(input, "go")?;
    Ok(Program { child, input })
}

impl Play {
    fn request(&mut self, line: &str) -> Answer {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |text: &str| text.parse().map_err(|_| format!("{text} is no number"));
        match words[..] {
            ["app", name, ..] => {
                let colour = colour(self.colours.len());
                self.colours.insert(name.into(), colour);
                let words = app_words(name, &words[2..], colour);
                self.start(name, &words)?;
                self.meet(name)
            }
            ["run", name, program, ..] => {
                let mut all = vec!["launch".to_owned()];
                all.extend(words[2..].iter().map(|word| (*word).to_owned()));
                self.start(name, &all)?;
                let stem = program.rsplit('\\').next().unwrap_or(program);
                let stem = stem.trim_end_matches(".exe");
                let known: Vec<Hwnd> = self.windows.values().copied().collect();
                let find = |shown: &Shown| {
                    let mut all = shown.view.windows.iter();
                    let new = all.find(|w| {
                        w.class.eq_ignore_ascii_case(stem)
                            && w.placed
                            && !known.contains(&shown.handles[&w.win])
                    });
                    new.map(|w| shown.handles[&w.win])
                };
                let hwnd = self.look_for(10_000, find);
                let hwnd = hwnd.ok_or(format!("{program} shows no window"))?;
                self.windows.insert(name.into(), hwnd);
                Ok(hwnd.to_string())
            }
            ["tell", name, what, ..] => {
                let words = words[2..].join(" ");
                let program = self.programs.get_mut(name).ok_or("no such program")?;
                writeln!(program.input, "{words}").map_err(|e| e.to_string())?;
                // It says so when it has done it. One that hangs says so when it begins.
                let done = if what == "hang" { "HANGING" } else { "DONE" };
                let done = self.report(name, done, 3000).ok_or("it did not do it")?;
                Ok(done)
            }
            ["adopt", name, new] => {
                let hwnd = self.report(name, "DIALOG", 3000).ok_or("no dialog")?;
                let hwnd: Hwnd = hwnd.parse().map_err(|_| "no handle")?;
                self.windows.insert(new.into(), hwnd);
                self.placed(hwnd)
            }
            ["kill", name] => {
                let program = self.programs.get_mut(name).ok_or("no such program")?;
                program.child.kill().map_err(|e| e.to_string())?;
                Ok(String::new())
            }
            ["workspace", name] => self.ask(Ask::FocusWorkspace(name.into())),
            ["focus", name] => self.ask(Ask::FocusWindow(self.win(name)?)),
            ["go", to] => {
                let to = match to {
                    "left" => Direction::Left,
                    "right" => Direction::Right,
                    "up" => Direction::Up,
                    _ => Direction::Down,
                };
                self.ask(Ask::FocusDirection(to))
            }
            ["send", name, workspace] => {
                let window = self.win(name)?;
                let workspace = workspace.into();
                self.ask(Ask::MoveToWorkspace { window, workspace })
            }
            ["close", name] => self.ask(Ask::Close(self.win(name)?)),
            // As a key for it does: whichever has the focus as far as Noren knows.
            ["close"] => {
                self.noren.notice();
                let front = self.noren.shown().view.focused_window;
                self.ask(Ask::Close(front.ok_or("none has the focus")?))
            }
            ["front"] => {
                let shown = self.noren.shown();
                let front = shown.view.focused_window;
                let hwnd = front.and_then(|win| shown.handles.get(&win).copied());
                Ok(hwnd.unwrap_or(0).to_string())
            }
            ["float", name, on] => {
                let (window, on) = (self.win(name)?, on == "on");
                self.ask(Ask::Float { window, on })
            }
            ["fullscreen", name] => {
                let window = self.win(name)?;
                let maximized = false;
                self.ask(Ask::Fullscreen { window, maximized })
            }
            ["leave", name] => self.ask(Ask::LeaveFullscreen(self.win(name)?)),
            ["gaps", between, edge] => {
                let (between, edge) = (number(between)?, number(edge)?);
                let gaps = Gaps {
                    between: between as i32,
                    edges: [edge as i32; 4],
                };
                let follow_mouse = false;
                self.ask(Ask::Style(Style {
                    gaps,
                    follow_mouse,
                    ..Style::default()
                }))
            }
            ["follow", on] => self.ask(Ask::Style(Style {
                follow_mouse: on == "on",
                ..Style::default()
            })),
            ["apart", workspace] => self.ask(Ask::Style(Style {
                floating: vec![workspace.into()],
                ..Style::default()
            })),
            ["keep", workspace, on] => self.ask(Ask::KeepPainting {
                workspace: workspace.into(),
                on: on == "on",
            }),
            ["monitors", how] => {
                let mode = match how {
                    "split" => SPLIT,
                    "none" => NONE,
                    "left" => LEFT,
                    _ => WHOLE,
                };
                self.screens = self.ear.open().lines.len();
                self.monitors.store(mode, SeqCst);
                self.noren.read_monitors();
                self.screen(8000)
            }
            ["screen", "seen"] => {
                self.screens = self.ear.open().lines.len();
                Ok(String::new())
            }
            ["screen"] => self.screen(8000),
            ["screen", time] => self.screen(number(time)?),
            ["settle"] => self.settle(5000),
            ["settle", time] => self.settle(number(time)?),
            ["rest"] => self.rest(300),
            ["rest", time] => self.rest(number(time)?),
            ["expect", ..] => self.expect(&words[1..]).map(|()| String::new()),
            ["until", time, ..] => {
                let start = micros();
                let end = start + 1000 * number(time)?;
                loop {
                    let answer = self.expect(&words[2..]);
                    let now = micros();
                    if answer.is_ok() {
                        return Ok(format!("{:.1}", (now - start) as f64 / 1000.0));
                    }
                    if now > end {
                        return answer.map(|()| String::new());
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            ["watch", names] => {
                let names = names.split(',');
                let window = |name| {
                    if name == BARE {
                        Ok(0)
                    } else {
                        self.window(name)
                    }
                };
                let windows = names.map(|name| Ok((name.to_owned(), window(name)?)));
                self.watch = Some(watch(windows.collect::<Result<_, String>>()?));
                Ok(String::new())
            }
            ["watched"] => {
                let watch = self.watch.take().ok_or("nothing is watched")?;
                watch.stop.store(true, SeqCst);
                let seen = watch.thread.join().map_err(|_| "the watch broke")?;
                let seen = seen.into_iter().map(|(name, times, longest, total)| {
                    let ms = |time: u64| time as f64 / 1000.0;
                    let (longest, total) = (ms(longest), ms(total));
                    format!("{name} times={times} longest_ms={longest:.1} total_ms={total:.1}")
                });
                Ok(seen.collect::<Vec<_>>().join("; "))
            }
            ["heard", what] => {
                let mut heard = self.ear.open();
                let mut found = Vec::new();
                heard.reports.retain(|(name, text)| {
                    let told = text.split(' ').next() == Some(what);
                    if told {
                        found.push(format!("{name} {text}"));
                    }
                    !told
                });
                Ok(format!("{} {}", found.len(), found.join("; ")))
            }
            ["lines"] => {
                let mut heard = self.ear.open();
                let new: String = heard.lines[heard.shown..].iter().map(line_text).collect();
                let count = heard.lines.len() - heard.shown;
                heard.shown = heard.lines.len();
                Ok(format!("{count}\n{new}").trim_end().to_owned())
            }
            ["view"] => Ok(self.view()),
            ["stats"] => Ok(format!("{:?}", self.noren.counts())),
            ["mark", ..] => {
                self.ear.line(None, words.join(" "), false);
                Ok(String::new())
            }
            ["wait", time] => {
                std::thread::sleep(Duration::from_millis(number(time)?));
                Ok(String::new())
            }
            ["alttab", times] => {
                input::key(input::ALT, true);
                for _ in 0..number(times)? {
                    std::thread::sleep(Duration::from_millis(60));
                    input::key(input::TAB, true);
                    input::key(input::TAB, false);
                }
                std::thread::sleep(Duration::from_millis(400));
                self.ear.line(None, "mark alt-up".into(), false);
                input::key(input::ALT, false);
                Ok(String::new())
            }
            ["click", name] => {
                let (x, y) = witness::place(self.window(name)?).center();
                self.ear.line(None, "mark click".into(), false);
                input::click(x, y);
                Ok(String::new())
            }
            ["drag", name, by] => {
                let hwnd = self.window(name)?;
                let at = witness::place(hwnd);
                let (x, y) = by.split_once(',').ok_or("drag by how much?")?;
                let by = (number(x)? as i32, number(y)? as i32);
                let mut seen = Rect::default();
                input::drag((at.x + at.w / 2, at.y + 12), by, || {
                    seen = witness::place(hwnd)
                });
                Ok(format!("{},{} halfway", seen.x - at.x, seen.y - at.y))
            }
            _ => Err("what?".into()),
        }
    }

    fn start(&mut self, name: &str, words: &[String]) -> Result<(), String> {
        let program = start(&self.job, &self.ear, name, words);
        let program = program.map_err(|e| e.to_string())?;
        self.programs.insert(name.into(), program);
        Ok(())
    }

    /// Waits until a program has its window and Noren has placed it.
    fn meet(&mut self, name: &str) -> Answer {
        let hwnd = self
            .report(name, "HELLO", 10_000)
            .ok_or("it did not start")?;
        let hwnd: Hwnd = hwnd.parse().map_err(|_| "no handle")?;
        self.windows.insert(name.into(), hwnd);
        self.placed(hwnd)
    }

    fn placed(&self, hwnd: Hwnd) -> Answer {
        let placed = |shown: &Shown| listed(shown, hwnd).filter(|w| w.placed).map(|_| ());
        let done = self.look_for(3000, placed).ok_or("Noren does not list it");
        done.map(|()| hwnd.to_string()).map_err(str::to_owned)
    }

    /// The first report of this kind from a program, which is then used up.
    fn report(&self, name: &str, what: &str, time: u64) -> Option<String> {
        self.ear.wait(time, |heard| {
            let is = |(from, text): &(String, String)| from == name && text.starts_with(what);
            let at = heard.reports.iter().position(is)?;
            let (_, text) = heard.reports.remove(at);
            text.split(' ').nth(1).map(str::to_owned)
        })
    }

    fn look_for<T>(&self, time: u64, find: impl Fn(&Shown) -> Option<T>) -> Option<T> {
        let until = Instant::now() + Duration::from_millis(time);
        loop {
            let found = find(&self.noren.shown());
            if found.is_some() || Instant::now() > until {
                return found;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn window(&self, name: &str) -> Result<Hwnd, String> {
        let hwnd = self.windows.get(name).copied();
        hwnd.ok_or(format!("no window is called {name}"))
    }

    fn win(&self, name: &str) -> Result<WinId, String> {
        let hwnd = self.window(name)?;
        let shown = self.noren.shown();
        let window = listed(&shown, hwnd);
        window
            .map(|w| w.win)
            .ok_or(format!("Noren does not list {name}"))
    }

    fn ask(&mut self, ask: Ask) -> Answer {
        self.press += 1;
        let done = self.noren.ask(Some(Press(self.press)), None, ask);
        done.map(|()| self.press.to_string())
            .map_err(|why| why.to_string())
    }

    fn settle(&self, time: u64) -> Answer {
        let press = Some(self.press);
        let settled = self.ear.wait(time, |heard| {
            let mut lines = heard.lines.iter().rev();
            let line = lines.find(|line| line.settled && line.press == press);
            line.map(|line| line.text.clone())
        });
        settled.ok_or_else(|| format!("request {} has not settled", self.press))
    }

    /// Waits for monitors to settle that `screen` has not told of yet.
    fn screen(&mut self, time: u64) -> Answer {
        let from = self.screens;
        let found = self.ear.wait(time, |heard| {
            let mut new = heard.lines.iter().enumerate().skip(from);
            let (at, line) = new.find(|(_, line)| line.text.starts_with("monitors "))?;
            Some((at + 1, line.text.clone()))
        });
        let (next, text) = found.ok_or("no new set of monitors")?;
        self.screens = next;
        Ok(text)
    }

    /// Waits until the profile has had nothing to say for this long.
    fn rest(&self, time: u64) -> Answer {
        let start = micros();
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let last = self.ear.open().lines.last().map_or(0, |line| line.at);
            let last = last.max(start);
            let quiet = micros().saturating_sub(last) / 1000;
            if quiet >= time {
                return Ok(String::new());
            }
            if Instant::now() > end {
                return Err("it does not come to rest".into());
            }
            std::thread::sleep(Duration::from_millis(time - quiet));
        }
    }

    /// Compares the real desktop with what is to be seen.
    fn expect(&self, words: &[&str]) -> Result<(), String> {
        let list = |key: &str| -> Vec<&str> {
            let mut all = words.iter().filter_map(|word| word.split_once('='));
            let found = all.find(|(name, _)| *name == key);
            found.map_or(Vec::new(), |(_, names)| names.split(',').collect())
        };
        let mut wrong = Vec::new();
        let order = witness::order();
        let at = |hwnd: Hwnd| order.iter().position(|other| *other == hwnd);
        let span = |kind: &str| {
            let all = witness::ours(kind, &order);
            let first = all.first().and_then(|hwnd| at(*hwnd));
            first.zip(all.last().and_then(|hwnd| at(*hwnd)))
        };
        let Some((first, _)) = span("backdrop") else {
            return Err("there is no backdrop".into());
        };
        let kinds = ["anchor", "dimmer", "backdrop", "sheet"].map(span);
        let ordered = kinds.windows(2).all(|pair| match (pair[0], pair[1]) {
            (Some((_, above)), Some((below, _))) => above < below,
            _ => false,
        });
        if !ordered {
            wrong.push(format!("our windows are out of order: {kinds:?}"));
        }
        let bottom = kinds[3].map_or(0, |(_, last)| last);

        let view = self.noren.shown();
        let (shown, hidden, loose) = (list("shown"), list("hidden"), list("loose"));
        for name in shown.iter().chain(&hidden).copied() {
            let hwnd = self.window(name)?;
            let Some(at) = at(hwnd) else {
                wrong.push(format!("{name} is gone"));
                continue;
            };
            if shown.contains(&name) {
                if !witness::is_up(hwnd) {
                    wrong.push(format!("{name} is not visible"));
                }
                if at > first {
                    wrong.push(format!("{name} is under a backdrop"));
                }
            } else if at < bottom {
                wrong.push(format!("{name} is over a sheet"));
            }
            let place = witness::place(hwnd);
            match listed(&view, hwnd) {
                None => wrong.push(format!("{name} is not listed")),
                Some(w) if w.rect != place && !loose.contains(&name) => {
                    wrong.push(format!("{name} is at {place:?} and not at {:?}", w.rect));
                }
                Some(_) => {}
            }
        }
        for name in list("front") {
            let front = witness::front();
            let right = match name {
                "backdrop" => witness::ours("backdrop", &[front]).len() == 1,
                _ => self.window(name)? == front,
            };
            if !right {
                let (process, class) = witness::whose(front);
                let name = self.name(front);
                wrong.push(format!("{name} is in front, a {class} of {process}"));
            }
        }
        for name in list("ontop") {
            if !witness::is_on_top(self.window(name)?) {
                wrong.push(format!("{name} is not always on top any more"));
            }
        }
        if words.contains(&"pixels") {
            for name in &shown {
                let (x, y) = witness::place(self.window(name)?).center();
                let colour = witness::pixel(x, y);
                // The shadow of the window beside it falls on it.
                let near = |own: &u32| {
                    let parts = [0, 8, 16].map(|at| ((own >> at) & 255, (colour >> at) & 255));
                    parts.iter().all(|(own, seen)| own.abs_diff(*seen) <= 40)
                };
                if self.colours.get(*name).is_some_and(|own| !near(own)) {
                    wrong.push(format!("the middle of {name} shows {colour:06x}"));
                }
            }
        }
        if wrong.is_empty() {
            Ok(())
        } else {
            Err(wrong.join("; "))
        }
    }

    fn name(&self, hwnd: Hwnd) -> String {
        let mut all = self.windows.iter();
        let found = all.find(|(_, other)| **other == hwnd);
        found.map_or(format!("window {hwnd}"), |(name, _)| name.clone())
    }

    fn view(&self) -> String {
        let shown = self.noren.shown();
        let windows = shown.view.windows.iter().map(|w| {
            let hwnd = shown.handles.get(&w.win).copied().unwrap_or(0);
            let Rect { x, y, w: wide, h } = w.rect;
            let state = match w.state {
                WindowState::Tiled => "tiled",
                WindowState::Floating => "floating",
                WindowState::Maximized => "maximized",
                WindowState::Fullscreen => "fullscreen",
                WindowState::Minimized => "minimized",
            };
            let left = w.unmanaged.map_or(String::new(), |why| format!(" {why:?}"));
            let name = self.name(hwnd);
            let class = &w.class;
            format!(
                "{name}#{hwnd} {class} on {} {state} {x},{y},{wide},{h}{left}",
                w.workspace
            )
        });
        let monitors = shown.view.monitors.iter().map(|m| {
            let Rect { x, y, w, h } = m.work;
            let special = m.special.as_deref().unwrap_or("");
            format!(
                "monitor {} {x},{y},{w},{h} shows {} {special}",
                m.device, m.displayed
            )
        });
        monitors.chain(windows).collect::<Vec<_>>().join("; ")
    }
}

fn listed(shown: &Shown, hwnd: Hwnd) -> Option<&WindowView> {
    let mut windows = shown.view.windows.iter();
    windows.find(|w| shown.handles.get(&w.win) == Some(&hwnd))
}
