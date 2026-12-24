//! A minimal ExtendScript ExternalObject. Keep rendering, file parsers, and
//! their thread pools in a child process that cannot outlive the library.
use std::{
    ffi::{CStr, CString, c_char, c_void},
    io::{self, Write},
    path::PathBuf,
    process::{Command, Stdio},
};

const STRING: i32 = 4;

#[repr(C)]
pub struct TaggedData {
    // The ExtendScript double/pointer union is eight bytes on both targets.
    value: *mut c_char,
    tag: i32,
    reserved: i32,
}

#[unsafe(no_mangle)]
pub extern "C" fn ESInitialize(_: *const TaggedData, _: i32) -> *mut c_char {
    std::ptr::null_mut()
}

#[unsafe(no_mangle)]
pub extern "C" fn ESGetVersion() -> i32 {
    100
}

#[unsafe(no_mangle)]
pub extern "C" fn ESTerminate() {}

/// # Safety
/// The host passes each non-null string returned by pcRun exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ESFreeMem(p: *mut c_char) {
    if !p.is_null() {
        drop(unsafe { CString::from_raw(p) });
    }
}

#[cfg(target_os = "macos")]
fn executable() -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn dladdr(symbol: *const c_void, info: *mut [*const c_char; 4]) -> i32;
    }
    let mut info = [std::ptr::null(); 4];
    if unsafe { dladdr(pcRun as *const c_void, &mut info) } == 0 || info[0].is_null() {
        return Err(io::Error::other("dladdr"));
    }
    let path = unsafe { CStr::from_ptr(info[0]) }.to_bytes();
    Ok(PathBuf::from(std::ffi::OsStr::from_bytes(path))
        .with_file_name("importexport-photocraft-engine"))
}

#[cfg(windows)]
fn executable() -> io::Result<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleExW(flags: u32, addr: *const c_void, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, data: *mut u16, size: u32) -> u32;
    }
    let mut module = std::ptr::null_mut();
    let mut buf = vec![0u16; 32768];
    if unsafe { GetModuleHandleExW(6, pcRun as *const c_void, &mut module) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]))
        .with_file_name("importexport-photocraft-engine.exe"))
}

fn run(input: &[u8]) -> io::Result<String> {
    let mut cmd = Command::new(executable()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let sent = child.stdin.take().unwrap().write_all(input);
    let output = child.wait_with_output()?;
    sent?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(512)
                .collect::<String>(),
        ));
    }
    Ok(format!("OK\n{}", String::from_utf8_lossy(&output.stdout)))
}

/// # Safety
/// Photoshop owns the argument and output buffers for the duration of the call.
/// Only a single UTF-8 string is accepted. Never return an executable script tag.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pcRun(arg: *const TaggedData, count: i32, out: *mut TaggedData) -> i32 {
    if arg.is_null() || out.is_null() || count != 1 {
        return 1;
    }
    let arg = unsafe { &*arg };
    if arg.tag != STRING || arg.value.is_null() {
        return 1;
    }
    let input = unsafe { CStr::from_ptr(arg.value) }.to_bytes();
    let result = std::panic::catch_unwind(|| run(input));
    let text = match result {
        Ok(Ok(text)) => text,
        Ok(Err(err)) => format!("ERROR\n{err}"),
        Err(_) => "ERROR\nBridge".into(),
    };
    let Ok(value) = CString::new(text) else {
        return 1;
    };
    unsafe {
        out.write(TaggedData {
            value: value.into_raw(),
            tag: STRING,
            reserved: 0,
        });
    }
    0
}
