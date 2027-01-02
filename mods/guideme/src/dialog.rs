//! The box of the computer itself in which somebody picks a file, asked for like `tinyfiledialogs` does (by Guillaume
//! Vareille). The game stands still until it's closed.
use std::path::Path;

const TYPES: [&str; 2] = ["*.snbt", "*.nbt"];
const TYPES_NAME: &str = "Structure NBT Files (*.snbt, *.nbt)";

/// The folder and the name in it: the box starts there.
fn parts(path: &str) -> (&str, &str) {
    match path.rfind('/').or_else(|| path.rfind('\\')) {
        Some(at) => (&path[..at], &path[at + 1..]),
        None => ("", path),
    }
}

/// The file that is opened. None when the box was closed without one.
pub fn open(from: &str) -> Option<String> {
    let picked = ask("Load Structure", known(from), false)?;
    std::fs::File::open(&picked).is_ok().then_some(picked)
}

/// Where to save.
pub fn save(from: &str) -> Option<String> {
    let picked = ask("Save Structure", known(from), true)?;
    let (folder, name) = parts(&picked);
    let fits = !name.is_empty() && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']);
    (fits && (folder.is_empty() || Path::new(folder).is_dir())).then_some(picked)
}

/// `tinyfiledialogs` refuses these signs, because it writes a command line.
fn known(from: &str) -> &str {
    match !cfg!(windows) && from.contains(['\'', '"', '`']) {
        true => "INVALID DEFAULT_PATH WITH QUOTES",
        false => from,
    }
}

#[cfg(windows)]
fn ask(title: &str, from: &str, save: bool) -> Option<String> {
    use std::ffi::c_void;
    use std::ptr::{NonNull, null};

    /// `OPENFILENAMEW`. A place that Windows writes to is `Option<NonNull>`, which is the same as a pointer there.
    #[repr(C)]
    struct Asked {
        size: u32,
        owner: *const c_void,
        instance: *const c_void,
        types: *const u16,
        own_types: Option<NonNull<u16>>,
        own_types_length: u32,
        chosen_type: u32,
        file: Option<NonNull<u16>>,
        file_length: u32,
        name: Option<NonNull<u16>>,
        name_length: u32,
        folder: *const u16,
        title: *const u16,
        flags: u32,
        name_at: u16,
        ending_at: u16,
        usual_ending: *const u16,
        data: isize,
        hook: *const c_void,
        template: *const u16,
        reserved: *const c_void,
        reserved_too: u32,
        more_flags: u32,
    }
    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(asked: *mut Asked) -> i32;
        fn GetSaveFileNameW(asked: *mut Asked) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *const c_void;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const c_void, kind: u32) -> i32;
        fn CoUninitialize();
    }
    const OVERWRITE_PROMPT: u32 = 0x2;
    const NO_CHANGE_DIR: u32 = 0x8;
    const PATH_MUST_EXIST: u32 = 0x800;
    const FILE_MUST_EXIST: u32 = 0x1000;
    const EXPLORER: u32 = 0x8_0000;

    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (folder, name) = parts(from);
    let types = wide(&format!(
        "{TYPES_NAME}\0{}\0All Files\0*.*\0",
        TYPES.join(";")
    ));
    let (folder_there, folder, title) = (!folder.is_empty(), wide(folder), wide(title));
    let usual_ending = wide(TYPES[0]);
    let mut file = wide(name);
    file.resize(file.len().max(1024) + 1, 0);
    let mut asked = Asked {
        size: size_of::<Asked>() as u32,
        owner: null(),
        instance: null(),
        types: types.as_ptr(),
        own_types: None,
        own_types_length: 0,
        chosen_type: 1,
        file: NonNull::new(file.as_mut_ptr()),
        file_length: file.len() as u32,
        name: None,
        name_length: 0,
        folder: if folder_there {
            folder.as_ptr()
        } else {
            null()
        },
        title: title.as_ptr(),
        flags: match save {
            true => OVERWRITE_PROMPT | NO_CHANGE_DIR | PATH_MUST_EXIST,
            false => EXPLORER | NO_CHANGE_DIR | PATH_MUST_EXIST | FILE_MUST_EXIST,
        },
        name_at: 0,
        ending_at: 0,
        usual_ending: if save { usual_ending.as_ptr() } else { null() },
        data: 0,
        hook: null(),
        template: null(),
        reserved: null(),
        reserved_too: 0,
        more_flags: 0,
    };
    // SAFETY: every text ends with a zero and lives until after the call, and the place for the answer is as long as the
    // call is told. What was started for the box is ended on the same thread.
    let picked = unsafe {
        let started = CoInitializeEx(null(), 0) >= 0;
        asked.owner = GetForegroundWindow();
        let picked = match save {
            true => GetSaveFileNameW(&mut asked),
            false => GetOpenFileNameW(&mut asked),
        };
        if started {
            CoUninitialize();
        }
        picked != 0
    };
    let length = file
        .iter()
        .position(|sign| *sign == 0)
        .unwrap_or(file.len());
    (picked && length > 0).then(|| String::from_utf16_lossy(&file[..length]))
}

/// What a program wrote, without the end of its line.
#[cfg(not(windows))]
fn said(program: &str, words: &[String]) -> Option<String> {
    let done = std::process::Command::new(program).args(words).output();
    let done = done
        .map_err(|error| say!("[guideme] {program} didn't start: {error}"))
        .ok()?;
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    let said = said.strip_suffix('\n').unwrap_or(&said);
    (!said.is_empty()).then(|| said.to_owned())
}

#[cfg(target_os = "macos")]
fn ask(title: &str, from: &str, save: bool) -> Option<String> {
    let (folder, name) = parts(from);
    let mut line = format!(
        "POSIX path of ( choose file {}with prompt \"{title}\" ",
        if save { "name " } else { "" }
    );
    if !folder.is_empty() {
        line += &format!("default location \"{folder}\" ");
    }
    if save && !name.is_empty() {
        line += &format!("default name \"{name}\" ");
    }
    if !save {
        line += &format!(
            "of type {{{}}} ",
            TYPES.map(|kind| format!("\"{}\"", &kind[2..])).join(",")
        );
    }
    line += ")";
    let words = [
        "-e",
        "try",
        "-e",
        &line,
        "-e",
        "on error number -128",
        "-e",
        "end try",
    ];
    said("osascript", &words.map(str::to_owned))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn ask(title: &str, from: &str, save: bool) -> Option<String> {
    use std::env::{split_paths, var, var_os};
    let there = |program: &str| {
        let folders = var_os("PATH").unwrap_or_default();
        split_paths(&folders).any(|folder| folder.join(program).is_file())
    };
    let kde = var("XDG_SESSION_DESKTOP").is_ok_and(|desktop| desktop == "KDE" || desktop == "lxqt");
    let others = [
        "zenity",
        "kdialog",
        "matedialog",
        "shellementary",
        "qarma",
        "yad",
    ];
    let mut programs: Vec<&str> = if kde { vec!["kdialog"] } else { Vec::new() };
    programs.extend(others);
    let Some(program) = programs.into_iter().find(|program| there(program)) else {
        say!(
            "[guideme] No program was found that lets you pick a file, such as zenity or kdialog"
        );
        return None;
    };
    // The box stays in front of the game's window.
    let window = (!["matedialog", "shellementary", "yad"].contains(&program)
        && there("xprop")
        && var_os("SSH_TTY").is_none())
    .then(|| {
        said(
            "sh",
            &[
                "-c".into(),
                "xprop -root 32x '\\t$0' _NET_ACTIVE_WINDOW | cut -f 2".into(),
            ],
        )
    })
    .flatten();
    let mut words: Vec<String> = window
        .map(|window| format!("--attach={window}"))
        .into_iter()
        .collect();
    let types = TYPES.join(" ");
    if program == "kdialog" {
        words.push(
            if save {
                "--getsavefilename"
            } else {
                "--getopenfilename"
            }
            .into(),
        );
        let here = || {
            std::env::current_dir()
                .unwrap_or_default()
                .display()
                .to_string()
        };
        words.push(if from.starts_with('/') {
            from.into()
        } else {
            format!("{}/{from}", here())
        });
        words.push(format!("{types} | {TYPES_NAME}"));
        words.extend(["--title".into(), title.into()]);
        return said(program, &words);
    }
    words.push(
        if program == "yad" {
            "--file"
        } else {
            "--file-selection"
        }
        .into(),
    );
    if save {
        words.extend(["--save".into(), "--confirm-overwrite".into()]);
    }
    words.push(format!("--title={title}"));
    if !from.is_empty() {
        words.push(format!("--filename={from}"));
    }
    words.push(format!("--file-filter={TYPES_NAME} | {types}"));
    words.push("--file-filter=All files | *".into());
    said(program, &words)
}
