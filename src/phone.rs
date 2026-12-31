//! What differs on a phone (Android, iOS). On a computer every function here does what the
//! code did without it.

use std::path::PathBuf;

pub const PHONE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// Phones work on at most half of their processor cores, at least one, so that a long
/// generation does not overheat the device or empty its battery. Every thread count goes
/// through `cap` (or `half_of_cores`); no setting, argument or variable raises it.
pub fn half_of_cores() -> usize {
    static HALF: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *HALF.get_or_init(|| {
        let available = std::thread::available_parallelism().map_or(1, |n| n.get());
        // All cores of the device: `available` is already halved after `limit_cpus`.
        #[cfg(unix)]
        // SAFETY: sysconf only reads.
        let total = usize::try_from(unsafe { libc::sysconf(libc::_SC_NPROCESSORS_CONF) })
            .unwrap_or(available);
        #[cfg(not(unix))]
        let total = available;
        half(total).min(available)
    })
}

fn half(cores: usize) -> usize {
    (cores / 2).max(1)
}

/// A thread count as this device may use it: unchanged on a computer.
pub fn cap(threads: usize) -> usize {
    if PHONE {
        threads.min(half_of_cores())
    } else {
        threads
    }
}

/// Android: binds this thread, and every thread and program it starts from now on, to every
/// other core up to `half_of_cores`. This also holds where several pools work at once.
/// iOS has no such call: there only the thread counts limit.
#[cfg(target_os = "android")]
pub fn limit_cpus() {
    let keep = half_of_cores();
    // SAFETY: the sets are plain bit arrays of the size passed; 0 is the calling thread.
    unsafe {
        let size = std::mem::size_of::<libc::cpu_set_t>();
        let mut have: libc::cpu_set_t = std::mem::zeroed();
        if libc::sched_getaffinity(0, size, &mut have) != 0 {
            return;
        }
        let allowed: Vec<usize> = (0..libc::CPU_SETSIZE as usize)
            .filter(|&cpu| libc::CPU_ISSET(cpu, &have))
            .collect();
        if allowed.len() <= keep {
            return;
        }
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for &cpu in allowed.iter().step_by(allowed.len() / keep).take(keep) {
            libc::CPU_SET(cpu, &mut set);
        }
        libc::sched_setaffinity(0, size, &set);
    }
}

/// Where worlds are written on a phone, so that the Files app can open them in Minecraft;
/// `None` on a computer. Android: Download/Arnis, else the app's own folder. iOS: the app's
/// Documents (shown in Files through Info.ios.plist).
pub fn world_dir() -> Option<PathBuf> {
    if !PHONE {
        return None;
    }
    let own = dirs::home_dir()?.join(if cfg!(target_os = "ios") {
        "Documents"
    } else {
        "worlds"
    });
    if cfg!(target_os = "android") {
        let shared = PathBuf::from("/storage/emulated/0/Download/Arnis");
        let _ = std::fs::create_dir_all(&shared);
        if crate::world_utils::is_writable_dir(&shared) {
            return Some(shared);
        }
    }
    let _ = std::fs::create_dir_all(&own);
    Some(own)
}

/// Android gives a process no HOME or TMPDIR it may write to: point both into the app's own
/// data folder, before anything reads them.
#[cfg(all(feature = "gui", any(target_os = "android", target_os = "ios")))]
pub fn set_dirs() {
    #[cfg(target_os = "android")]
    {
        let cmdline = std::fs::read_to_string("/proc/self/cmdline").unwrap_or_default();
        let package = cmdline.split(['\0', ':']).next().unwrap_or_default();
        // SAFETY: getuid cannot fail; no other thread of ours runs yet.
        let user = unsafe { libc::getuid() } / 100_000;
        let base = PathBuf::from(format!("/data/user/{user}/{package}"));
        for (name, dir) in [
            ("HOME", "files"),
            ("XDG_CACHE_HOME", "cache"),
            ("TMPDIR", "cache/tmp"),
        ] {
            let dir = base.join(dir);
            let _ = std::fs::create_dir_all(&dir);
            unsafe { std::env::set_var(name, dir) };
        }
    }
}

/// The program the window starts for Mini and Infinite runs. A computer: this one. Android: the
/// command line build packed beside the app's library (see the mobile workflow), found through
/// this process's map of loaded files. iOS lets no app start a program.
#[cfg(feature = "gui")]
pub fn engine_exe() -> Result<PathBuf, String> {
    if cfg!(target_os = "ios") {
        return Err("This mode does not work on iPhone and iPad yet.".to_string());
    }
    if cfg!(target_os = "android") {
        let maps = std::fs::read_to_string("/proc/self/maps").map_err(|e| e.to_string())?;
        return maps
            .lines()
            .find_map(|line| {
                line.find('/')
                    .map(|at| &line[at..])
                    .filter(|path| path.ends_with("/libarnis_lib.so"))
            })
            .map(|path| PathBuf::from(path).with_file_name("libarnis_engine.so"))
            .filter(|path| path.is_file())
            .ok_or_else(|| "This mode is missing from this build.".to_string());
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

/// Every HTTP client starts here. Android trusts the certificates built into the app: its own
/// verifier would need Java code and a start call.
pub fn http() -> reqwest::blocking::ClientBuilder {
    let builder = reqwest::blocking::Client::builder();
    #[cfg(target_os = "android")]
    let builder = builder.tls_certs_only(
        webpki_root_certs::TLS_SERVER_ROOT_CERTS
            .iter()
            .filter_map(|der| reqwest::Certificate::from_der(der).ok()),
    );
    builder
}

/// As `Client::new()`, which panics the same way when TLS cannot be set up.
pub fn client() -> reqwest::blocking::Client {
    http().build().expect("HTTP client")
}

/// Phones have no file dialogs here: every pick is a cancel.
#[cfg(all(feature = "gui", any(target_os = "android", target_os = "ios")))]
pub struct FileDialog;

#[cfg(all(feature = "gui", any(target_os = "android", target_os = "ios")))]
impl FileDialog {
    pub fn new() -> Self {
        Self
    }
    pub fn set_directory(self, _: impl AsRef<std::path::Path>) -> Self {
        self
    }
    pub fn add_filter(self, _: &str, _: &[&str]) -> Self {
        self
    }
    pub fn set_file_name(self, _: &str) -> Self {
        self
    }
    pub fn pick_folder(self) -> Option<PathBuf> {
        None
    }
    pub fn pick_file(self) -> Option<PathBuf> {
        None
    }
    pub fn save_file(self) -> Option<PathBuf> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_of_the_cores_and_at_least_one() {
        assert_eq!([1, 2, 3, 4, 8, 9].map(half), [1, 1, 1, 2, 4, 4]);
        let all = std::thread::available_parallelism().map_or(1, |n| n.get());
        assert!((1..=all).contains(&half_of_cores()));
        let most = if PHONE { half_of_cores() } else { 4096 };
        assert_eq!(cap(4096), most);
    }
}
