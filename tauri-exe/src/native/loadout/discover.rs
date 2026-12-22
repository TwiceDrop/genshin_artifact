use std::{
    ffi::{OsStr, OsString},
    fs, io,
    mem::size_of,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_REG_SZ},
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub(super) fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

// The official Windows package is a .NET single-file publish. Read the EXE version resource.
fn file_version(exe: &Path) -> io::Result<(u32, u32, u32)> {
    let path = wide(exe.as_os_str());
    let root = wide(OsStr::new("\\"));
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), ptr::null_mut());
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut info = ptr::null_mut();
        let mut len = 0;
        if VerQueryValueW(buf.as_ptr().cast(), root.as_ptr(), &mut info, &mut len) == 0
            || info.is_null()
            || (len as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return Err(io::Error::other("无法读取 BetterGI.exe 版本"));
        }
        let version = info.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        Ok((
            version.dwFileVersionMS >> 16,
            version.dwFileVersionMS & 0xffff,
            version.dwFileVersionLS >> 16,
        ))
    }
}

pub(super) fn same_session(pid: u32) -> bool {
    let (mut current, mut other) = (0, 0);
    unsafe {
        ProcessIdToSessionId(std::process::id(), &mut current) != 0
            && ProcessIdToSessionId(pid, &mut other) != 0
            && current == other
    }
}

pub(super) fn image_path(process: HANDLE) -> io::Result<PathBuf> {
    let mut path = vec![0u16; 32768];
    let mut size = path.len() as u32;
    if unsafe {
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut size)
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(PathBuf::from(OsString::from_wide(&path[..size as usize])))
}

fn processes() -> io::Result<Vec<(u32, Option<PathBuf>)>> {
    let mut found = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let snapshot = OwnedHandle::from_raw_handle(snapshot);
        let mut entry = PROCESSENTRY32W::default();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot.as_raw_handle(), &mut entry);
        while more != 0 {
            let name = String::from_utf16_lossy(&entry.szExeFile);
            let pid = entry.th32ProcessID;
            if name
                .trim_end_matches('\0')
                .eq_ignore_ascii_case("BetterGI.exe")
                && same_session(pid)
            {
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                let path = if process.is_null() {
                    None
                } else {
                    let process = OwnedHandle::from_raw_handle(process);
                    Some(image_path(process.as_raw_handle())?)
                };
                found.push((pid, path));
            }
            more = Process32NextW(snapshot.as_raw_handle(), &mut entry);
        }
    }
    Ok(found)
}

pub(super) fn selected_process(exe: &Path) -> io::Result<Option<u32>> {
    let selected = exe.canonicalize()?;
    let mut inaccessible = None;
    for (pid, path) in processes()? {
        match path {
            Some(path) if path.canonicalize()? == selected => return Ok(Some(pid)),
            // A higher-integrity instance can deny queries. The elevated helper
            // must verify its exact executable path before ending anything.
            None => inaccessible = Some(pid),
            _ => {}
        }
    }
    Ok(inaccessible)
}
fn registered() -> Option<PathBuf> {
    let key = wide(OsStr::new(r"BetterGI\shell\open\command"));
    let mut buf = vec![0u16; 32768];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            key.as_ptr(),
            ptr::null(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let command = String::from_utf16_lossy(&buf[..size as usize / 2]);
    let path = command.strip_prefix('"')?.split_once('"')?.0;
    Some(PathBuf::from(path))
}

pub(super) fn locate(file: &Path, choose: bool) -> io::Result<Option<PathBuf>> {
    let saved = if file.try_exists()? {
        Some(PathBuf::from(fs::read_to_string(file)?))
    } else {
        None
    };
    let candidate = if choose {
        rfd::FileDialog::new()
            .set_title("选择 BetterGI.exe")
            .add_filter("BetterGI", &["exe"])
            .pick_file()
    } else {
        saved
            .filter(|p| p.is_file())
            .or_else(|| processes().ok()?.into_iter().find_map(|(_, path)| path))
            .or_else(registered)
            .filter(|p| p.is_file())
    };
    let Some(exe) = candidate else {
        return Ok(None);
    };
    if !exe.is_absolute()
        || !exe
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("BetterGI.exe"))
    {
        return Err(io::Error::other("请选择 BetterGI.exe"));
    }
    if file_version(&exe)? < (0, 68, 0) {
        return Err(io::Error::other(
            "游戏内穿戴需要 BetterGI 0.68.0，请选择 BetterGI.exe。",
        ));
    }
    if choose {
        fs::write(file, exe.to_string_lossy().as_bytes())?;
    }
    Ok(Some(exe))
}

pub(super) fn launch(exe: &Path, arguments: &str) -> io::Result<()> {
    let program = wide(exe.as_os_str());
    let args = wide(OsStr::new(arguments));
    let dir = wide(exe.parent().unwrap().as_os_str());
    let code = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            program.as_ptr(),
            args.as_ptr(),
            dir.as_ptr(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if code <= 32 {
        return Err(io::Error::other(format!(
            "启动 BetterGI 失败，ShellExecuteW {code}"
        )));
    }
    Ok(())
}
