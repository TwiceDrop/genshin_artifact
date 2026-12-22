//! Only the short-lived stop helper runs elevated. The original app writes the
//! scheduler group and launches BetterGI after that helper has exited.
use super::discover::{image_path, same_session, wide};
use std::{
    ffi::OsStr,
    io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
};
use windows_sys::Win32::{
    Foundation::{ERROR_CANCELLED, ERROR_INVALID_PARAMETER, HWND, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{
        GetExitCodeProcess, OpenProcess, TerminateProcess, WaitForSingleObject, INFINITE,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    },
    UI::{
        Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
        WindowsAndMessaging::{
            MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO,
        },
    },
};

const STOP: &str = "--kuutar-stop-bettergi";

pub(super) fn confirm(owner: HWND) -> bool {
    let title = wide(OsStr::new("霜月工坊 · 换装队列"));
    let message = wide(OsStr::new("BetterGI 正在运行。是否请求管理员权限结束 BetterGI 并重新启动换装？正在执行的任务会中断，未保存的内容可能丢失。"));
    // The IPC worker has no active window. Explicitly own the dialog and focus No.
    unsafe {
        MessageBoxW(
            owner,
            message.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND | MB_DEFBUTTON2,
        ) == IDYES
    }
}

pub(super) fn stop_elevated(owner: HWND, pid: u32, exe: &Path) -> io::Result<bool> {
    let app = wide(std::env::current_exe()?.as_os_str());
    let verb = wide(OsStr::new("runas"));
    let mut args = std::ffi::OsString::from(format!("{STOP} {pid} \""));
    args.push(exe.canonicalize()?);
    args.push("\"");
    let parameters = wide(&args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        hwnd: owner,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpFile: app.as_ptr(),
        lpVerb: verb.as_ptr(),
        lpParameters: parameters.as_ptr(),
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_CANCELLED as i32) {
                return Ok(false);
            }
            return Err(error);
        }
        if info.hProcess.is_null() {
            return Err(io::Error::other("BetterGI restart: missing helper handle"));
        }
        let helper = OwnedHandle::from_raw_handle(info.hProcess);
        let mut code = 0;
        if WaitForSingleObject(helper.as_raw_handle(), INFINITE) != WAIT_OBJECT_0
            || GetExitCodeProcess(helper.as_raw_handle(), &mut code) == 0
        {
            return Err(io::Error::last_os_error());
        }
        if code != 0 {
            return Err(io::Error::other(format!(
                "BetterGI [stop PID {pid}] {}",
                io::Error::from_raw_os_error(code as i32)
            )));
        }
    }
    Ok(true)
}

pub(crate) fn handle_restart_request() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new(STOP)) {
        return;
    }
    let pid = args.next().and_then(|s| s.to_str()?.parse::<u32>().ok());
    let (Some(pid), Some(path), None) = (pid, args.next(), args.next()) else {
        std::process::exit(ERROR_INVALID_PARAMETER as i32);
    };
    match stop_selected(pid, Path::new(&path)) {
        Ok(()) => std::process::exit(0),
        Err(error) => std::process::exit(error.raw_os_error().unwrap_or(1)),
    }
}

fn stop_selected(pid: u32, expected: &Path) -> io::Result<()> {
    if !same_session(pid) {
        return Err(io::Error::from_raw_os_error(ERROR_INVALID_PARAMETER as i32));
    }
    unsafe {
        let raw = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE,
            0,
            pid,
        );
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // Check and stop through the same handle, never by image name alone.
        let process = OwnedHandle::from_raw_handle(raw);
        let actual = image_path(process.as_raw_handle())?;
        if !actual
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("BetterGI.exe"))
            || actual.canonicalize()? != expected
        {
            return Err(io::Error::from_raw_os_error(ERROR_INVALID_PARAMETER as i32));
        }
        if TerminateProcess(process.as_raw_handle(), 1) == 0 {
            return Err(io::Error::last_os_error());
        }
        match WaitForSingleObject(process.as_raw_handle(), 10000) {
            WAIT_OBJECT_0 => Ok(()),
            WAIT_TIMEOUT => Err(io::Error::from_raw_os_error(WAIT_TIMEOUT as i32)),
            _ => Err(io::Error::last_os_error()),
        }
    }
}
