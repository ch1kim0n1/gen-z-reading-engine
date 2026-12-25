//! The parser's sandbox on Windows (ADR 0027), for what `sandbox-exec` does on
//! a Mac. The child runs in an app container without any capability: no network,
//! and only files that Windows shows to every app container, plus the program
//! and the PDF library. A job object ends it with the app, caps its memory and
//! lets it start no other program.

use std::ffi::{OsStr, OsString, c_void};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::sync::{Mutex, PoisonError};

use windows::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, HLOCAL, LocalFree, SetHandleInformation, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows::Win32::Security::Authorization::{
    EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, SE_FILE_OBJECT, SetEntriesInAclW,
    SetNamedSecurityInfoW, TRUSTEE_IS_SID, TRUSTEE_W,
};
use windows::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};
use windows::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, FreeSid, NO_INHERITANCE, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_CAPABILITIES,
};
use windows::Win32::Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const NAME: &str = "gen-z-reading-engine.parser";

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

/// The app container's identity, freed on drop.
struct Sid(PSID);

impl Sid {
    fn new() -> io::Result<Self> {
        let name = HSTRING::from(NAME);
        // Windows wants to know a container before it starts anything in it, and
        // remembers it. Asked twice at once, it takes the container away for a
        // moment and a child starting then fails, so this asks once, one at a time.
        static KNOWN: Mutex<bool> = Mutex::new(false);
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: the names live through the calls; `drop` frees the answer.
        let sid = Self(unsafe {
            if *known {
                DeriveAppContainerSidFromAppContainerName(&name)?
            } else {
                CreateAppContainerProfile(&name, &name, &name, None)
                    .or_else(|_| DeriveAppContainerSidFromAppContainerName(&name))?
            }
        });
        *known = true;
        Ok(sid)
    }
}

impl Drop for Sid {
    fn drop(&mut self) {
        // SAFETY: made by the call in `new`, freed once.
        unsafe { FreeSid(self.0) };
    }
}

/// Lets the container read one file. It adds one entry to the file's list and
/// leaves the others alone.
fn show(file: &Path, sid: &Sid) -> io::Result<()> {
    let name = HSTRING::from(file);
    let (mut old, mut new) = (std::ptr::null_mut::<ACL>(), std::ptr::null_mut::<ACL>());
    let mut about = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the out pointers are locals. `old` points into `about`, which is
    // freed after its last use; `new` is freed once.
    unsafe {
        GetNamedSecurityInfoW(
            &name,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut old),
            None,
            &mut about,
        )
        .ok()?;
        let entry = EXPLICIT_ACCESS_W {
            grfAccessPermissions: (FILE_GENERIC_READ | FILE_GENERIC_EXECUTE).0,
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: NO_INHERITANCE,
            Trustee: TRUSTEE_W {
                TrusteeForm: TRUSTEE_IS_SID,
                ptstrName: PWSTR(sid.0.0.cast()),
                ..Default::default()
            },
        };
        let done = SetEntriesInAclW(Some(&[entry]), Some(old), &mut new)
            .ok()
            .and_then(|()| {
                SetNamedSecurityInfoW(
                    &name,
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION,
                    None,
                    None,
                    Some(new),
                    None,
                )
                .ok()
            });
        if !new.is_null() {
            LocalFree(Some(HLOCAL(new.cast())));
        }
        LocalFree(Some(HLOCAL(about.0)));
        Ok(done?)
    }
}

/// `"program" "argument" ...`, quoted the way programs split it again.
fn line(command: &Command) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    for part in std::iter::once(command.get_program()).chain(command.get_args()) {
        if !out.is_empty() {
            out.push(b' '.into());
        }
        out.push(b'"'.into());
        let mut slashes = 0;
        for c in part.encode_wide() {
            if c == u16::from(b'\\') {
                slashes += 1;
            } else {
                if c == u16::from(b'"') {
                    out.extend(std::iter::repeat_n(u16::from(b'\\'), slashes + 1));
                }
                slashes = 0;
            }
            out.push(c);
        }
        out.extend(std::iter::repeat_n(u16::from(b'\\'), slashes));
        out.push(b'"'.into());
    }
    out.push(0);
    out
}

/// Only what Windows itself needs, and where the PDF library is. The list has
/// to be in alphabetical order.
fn environment() -> Vec<u16> {
    let mut block = Vec::new();
    for name in [
        "GZRE_PDFIUM_PATH",
        "LOCALAPPDATA",
        "SystemRoot",
        "TEMP",
        "TMP",
    ] {
        if let Some(value) = std::env::var_os(name) {
            let mut pair = OsString::from(name);
            pair.push("=");
            pair.push(value);
            block.extend(wide(&pair));
        }
    }
    block.push(0);
    block
}

fn handle(of: &impl AsRawHandle) -> HANDLE {
    HANDLE(of.as_raw_handle())
}

fn job(memory: u64) -> io::Result<OwnedHandle> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.ProcessMemoryLimit = usize::try_from(memory).unwrap_or(usize::MAX);
    // SAFETY: a new handle with one owner; `limits` lives through its call and
    // the size is its own.
    unsafe {
        let job = OwnedHandle::from_raw_handle(CreateJobObjectW(None, PCWSTR::null())?.0);
        SetInformationJobObject(
            handle(&job),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )?;
        Ok(job)
    }
}

/// The settings of a new process that have no field of their own.
struct Attributes {
    list: LPPROC_THREAD_ATTRIBUTE_LIST,
    /// Holds the list. `usize` for its alignment.
    _room: Vec<usize>,
}

impl Attributes {
    fn new(count: u32) -> io::Result<Self> {
        let mut size = 0;
        // SAFETY: the first call only asks for the size, and says so with an
        // error; the second gets that much room.
        unsafe {
            let _ = InitializeProcThreadAttributeList(None, count, None, &mut size);
            let mut room = vec![0usize; size.div_ceil(size_of::<usize>())];
            let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr().cast());
            InitializeProcThreadAttributeList(Some(list), count, None, &mut size)?;
            Ok(Self { list, _room: room })
        }
    }

    /// # Safety
    /// `value` has to be what `which` asks for, and outlive the list.
    unsafe fn set<T>(&mut self, which: u32, value: &[T]) -> io::Result<()> {
        // SAFETY: the caller's promise.
        unsafe {
            UpdateProcThreadAttribute(
                self.list,
                0,
                which as usize,
                Some(value.as_ptr().cast::<c_void>()),
                size_of_val(value),
                None,
                None,
            )?;
        }
        Ok(())
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: made by `new`, ended once.
        unsafe { DeleteProcThreadAttributeList(self.list) }
    }
}

/// The running child. Dropping it ends the process.
pub(crate) struct Child {
    pub(crate) stdin: Option<io::PipeWriter>,
    pub(crate) stdout: Option<io::PipeReader>,
    process: OwnedHandle,
    id: u32,
    job: OwnedHandle,
}

impl Child {
    pub(crate) fn id(&self) -> u32 {
        self.id
    }

    pub(crate) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.ended(0)
    }

    pub(crate) fn wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.ended(INFINITE)
    }

    pub(crate) fn kill(&mut self) -> io::Result<()> {
        // SAFETY: the job is open as long as `self`.
        unsafe { TerminateJobObject(handle(&self.job), 1)? };
        Ok(())
    }

    fn ended(&self, wait: u32) -> io::Result<Option<ExitStatus>> {
        let mut code = 0;
        // SAFETY: the process handle is open as long as `self`.
        unsafe {
            match WaitForSingleObject(handle(&self.process), wait) {
                WAIT_OBJECT_0 => GetExitCodeProcess(handle(&self.process), &mut code)?,
                WAIT_TIMEOUT => return Ok(None),
                _ => return Err(io::Error::last_os_error()),
            }
        }
        Ok(Some(ExitStatus::from_raw(code)))
    }
}

/// Start `command` in the sandbox. Only its program and arguments count.
pub(crate) fn start(command: &Command, memory: u64) -> io::Result<Child> {
    let sid = Sid::new()?;
    let program = Path::new(command.get_program());
    // In a folder that belongs to an administrator this fails and is not
    // needed: Windows shows Program Files to app containers. If the child can't
    // read the program after all, it does not start: never without the sandbox.
    let _ = show(program, &sid);
    let _ = show(&crate::pdf::default_library_path(), &sid);

    let (child_in, stdin) = io::pipe()?;
    let (stdout, child_out) = io::pipe()?;
    let nowhere: File = OpenOptions::new().write(true).open("NUL")?;
    let theirs = [handle(&child_in), handle(&child_out), handle(&nowhere)];
    let job = job(memory)?;
    let jobs = [handle(&job)];
    let rights = [SECURITY_CAPABILITIES {
        AppContainerSid: sid.0,
        ..Default::default()
    }];
    let (mut line, environment, exe) = (line(command), environment(), wide(program.as_os_str()));
    let mut made = PROCESS_INFORMATION::default();
    // SAFETY: everything the attributes and the call point to is a local that
    // lives until the call is over, and both new handles get one owner.
    let process = unsafe {
        let mut attributes = Attributes::new(3)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &rights)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &theirs)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
        // shortcut: a program that another thread starts in this instant could get
        // these too, and hold a pipe open. They close when this function ends.
        for h in theirs {
            SetHandleInformation(h, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT)?;
        }
        let mut start = STARTUPINFOEXW::default();
        start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        start.StartupInfo.hStdInput = theirs[0];
        start.StartupInfo.hStdOutput = theirs[1];
        start.StartupInfo.hStdError = theirs[2];
        start.lpAttributeList = attributes.list;
        CreateProcessW(
            PCWSTR(exe.as_ptr()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            true,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | DETACHED_PROCESS,
            Some(environment.as_ptr().cast()),
            PCWSTR::null(),
            &start.StartupInfo,
            &mut made,
        )?;
        drop(OwnedHandle::from_raw_handle(made.hThread.0));
        OwnedHandle::from_raw_handle(made.hProcess.0)
    };
    Ok(Child {
        stdin: Some(stdin),
        stdout: Some(stdout),
        process,
        id: made.dwProcessId,
        job,
    })
}
