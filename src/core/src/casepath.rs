//! Paths that are written in a case folder (`run_dir` in the case log, `path` in the registry).
//!
//! A case folder can come from someone else, so a path in it is data: it is judged as text before any file call.
//! A run folder must be `runs/<tool>/<RUN-ID>` inside the case, reached without a link. Evidence may lie anywhere
//! on this computer, but a network or device path is opened only when the examiner asks for it.
//!
//! A file that is exchanged between this check and its use is not detected.
//!
//! Shared by all Rakvor tools: keep this file identical in every repository.

use std::path::{Path, PathBuf};

/// Where a path leads, judged from its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathClass {
    /// On this computer (mapped drives included: the examiner connected them).
    Local,
    /// `\\server\share\...`
    Network,
    /// `\\.\...`, `\\?\Volume{...}`, `NUL`, ...
    Device,
}

const DEVICE_NAMES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

fn is_device_name(name: &str) -> bool {
    let stem = name.split(['.', ':']).next().unwrap_or("").trim_end();
    let stem = stem.to_ascii_uppercase();
    DEVICE_NAMES.contains(&stem.as_str())
        || (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.chars().count() == 4
            && stem.ends_with(|c: char| c.is_ascii_digit() || "\u{b9}\u{b2}\u{b3}".contains(c))
}

/// Classifies `text` without touching the file system. A Windows network path is one on every system: a case can
/// be checked on another computer than the one that wrote it.
pub fn classify(text: &str) -> PathClass {
    let windows = cfg!(windows);
    // Windows resolves `..` in `//?/C:/...` (forward slashes), so it can leave the drive. No tool writes this form.
    let resolved = windows && text.contains('/');
    let t = if windows {
        text.replace('/', "\\")
    } else {
        text.to_string()
    };
    if let Some(rest) = t.strip_prefix(r"\\?\") {
        let b = rest.as_bytes();
        return if b.len() >= 4
            && rest.is_char_boundary(4)
            && rest[..4].eq_ignore_ascii_case(r"UNC\")
        {
            PathClass::Network
        } else if b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == br":\" && !resolved {
            PathClass::Local
        } else {
            PathClass::Device
        };
    }
    if t.starts_with(r"\\.\") || t.starts_with(r"\??\") {
        return PathClass::Device;
    }
    if t.starts_with(r"\\") {
        return PathClass::Network;
    }
    if windows
        && t.rsplit('\\')
            .next()
            .is_some_and(|n| is_device_name(n) && !n.contains('.'))
    {
        return PathClass::Device;
    }
    PathClass::Local
}

/// Like [`classify`], and follows the links on the way (each link is read, its target is not opened while it leads
/// to a network or device path). A path that does not exist is judged by the part that does.
pub fn classify_followed(path: &Path) -> PathClass {
    let mut todo = path.to_path_buf();
    for step in 0..40 {
        // A disk mounted in a folder: the link leads to its volume name.
        let mounted = |p: &Path| step > 0 && p.to_string_lossy().starts_with(r"\\?\Volume{");
        match classify(&todo.to_string_lossy()) {
            PathClass::Local => {}
            _ if mounted(&todo) => {}
            other => return other,
        }
        // The path as Windows opens it: `..` is removed from the text before any link is followed.
        #[cfg(windows)]
        {
            todo = match std::path::absolute(&todo) {
                Ok(p) => p,
                Err(_) => return PathClass::Device,
            };
            match classify(&todo.to_string_lossy()) {
                PathClass::Local => {}
                _ if mounted(&todo) => {}
                other => return other,
            }
        }
        match first_link(&todo) {
            Ok(None) => return PathClass::Local,
            Ok(Some(next)) => todo = next,
            // Where it leads is not known: not opened by itself.
            Err(_) => return PathClass::Device,
        }
    }
    // More links than Windows or Linux follow.
    PathClass::Device
}

/// `path` with its first link replaced by the link's target; None when no part of it is a link. Err when a link, or
/// whether a part is one, cannot be read.
fn first_link(path: &Path) -> std::io::Result<Option<PathBuf>> {
    let mut at = PathBuf::new();
    let mut parts = path.components();
    while let Some(c) = parts.next() {
        let parent = at.clone();
        at.push(c);
        // Not `C:` alone (the current folder of that drive), nor a root.
        if !matches!(c, std::path::Component::Normal(_)) {
            continue;
        }
        let m = match std::fs::symlink_metadata(&at) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return Err(e),
            Err(_) => continue, // a drive prefix, or a part that does not exist
        };
        if m.file_type().is_symlink() {
            let target = std::fs::read_link(&at)?;
            // An object name of the system (`\Device\Mup\server\...`): it would be read as a folder of this drive.
            if cfg!(windows)
                && let text = target.to_string_lossy().to_ascii_lowercase()
                && (text.starts_with(r"\device\") || text.starts_with(r"\global"))
            {
                return Err(std::io::Error::other("a link to a system object"));
            }
            return Ok(Some(parent.join(target).join(parts.as_path())));
        }
    }
    Ok(None)
}

/// Whether `rel` is exactly `runs/<tool>/<RUN-ID>`: relative, forward slashes, no `..`, no `:`.
pub fn safe_run_dir(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts.len() == 3
        && parts[0] == "runs"
        && parts.iter().all(|p| {
            !p.is_empty()
                && *p != "."
                && *p != ".."
                && !p.contains(['\\', ':'])
                && !p.chars().any(char::is_control)
                && !p.ends_with(['.', ' '])
                && !is_device_name(p)
        })
}

/// The folder of a run named in the case log. Err (with the reason) when the text is not a run folder of `tool`
/// and `run_id`, or when a link is on the way; nothing outside the case is touched. An empty `tool` or `run_id` is
/// not compared.
pub fn run_folder(case: &Path, rel: &str, tool: &str, run_id: &str) -> Result<PathBuf, String> {
    if !safe_run_dir(rel) {
        return Err("not a run folder of this case (runs/<tool>/<RUN-ID>), not opened".into());
    }
    let mut parts = rel.split('/').skip(1);
    let (t, r) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if (!tool.is_empty() && t != tool) || (!run_id.is_empty() && r != run_id) {
        return Err("the folder is not the one of this tool and run, not opened".into());
    }
    without_links(case, rel)
}

/// `rel` below `root`, refused when a part of it is a symbolic link or junction, or cannot be looked at. A missing
/// part is no error: the caller reports the missing file.
pub fn without_links(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let mut at = root.to_path_buf();
    for part in rel.split('/') {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!("{part} is a link, not followed"));
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                return Err(format!("{part} cannot be read ({e})"));
            }
            _ => {}
        }
    }
    Ok(at)
}

/// `text` from a case folder, safe to print: control characters and the ones that reorder text are shown as
/// `\u{..}`, so that a name cannot hide or rewrite what is printed after it.
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            c if c.is_control() => c.escape_unicode().to_string(),
            '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{61c}'
            | '\u{feff}' => c.escape_unicode().to_string(),
            c => c.to_string(),
        })
        .collect()
}

/// The entries of `dir`: none when it does not exist. Any other failure is an error, never an empty folder.
pub fn list(dir: &Path) -> std::io::Result<Vec<std::fs::DirEntry>> {
    match std::fs::read_dir(dir) {
        Ok(d) => d.collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn paths_are_classified_as_text() {
        use PathClass::*;
        for (text, class) in [
            (r"C:\evidence\a.jpg", Local),
            (r"\\?\C:\evidence\a.jpg", Local),
            ("evidence/a.jpg", Local),
            ("", Local),
            (r"\\server\share\a.jpg", Network),
            (r"\\?\UNC\server\share\a.jpg", Network),
            (r"\\?\unc\server\share\a.jpg", Network),
            (r"\\.\PhysicalDrive0", Device),
            (r"\\?\GLOBALROOT\Device\x", Device),
            (r"\\?\Volume{0}\a", Device),
            (r"\??\C:\a", Device),
        ] {
            assert_eq!(classify(text), class, "{text}");
        }
        if cfg!(windows) {
            for (text, class) in [
                ("//server/share/a.jpg", Network),
                (r"\/server\share\a.jpg", Network),
                ("//?/UNC/server/share/a.jpg", Network),
                (r"C:\evidence\NUL", Device),
                ("com1.txt", Local), // Windows says: `classify_followed` asks it
                (r"C:\evidence\common.txt", Local),
                (r"C:\evidence\com10", Local),
                ("//?/C:/../UNC/server/share/a.jpg", Device),
                ("//?/C:/x/../../UNC/server/share/a.jpg", Device),
                (r"\\?/C:\a.jpg", Device),
                (r"\\?\C:/a.jpg", Device),
            ] {
                assert_eq!(classify(text), class, "{text}");
            }
        }
    }

    /// Windows opens `C:\\a\\link\\..\\x` as `C:\\a\\x`: what `x` leads to is what counts, not a file beside the link's
    /// target. (A symbolic link to a share needs a privilege here, so the text rule is tested.)
    #[cfg(windows)]
    #[test]
    fn parent_folders_are_removed_before_links_are_followed() {
        assert_eq!(
            classify_followed(Path::new(r"C:\evidence\x\..\..\..\NUL")),
            PathClass::Device
        );
        assert_eq!(
            classify_followed(Path::new(r"\\server\share\..\..\C:\a")),
            PathClass::Network
        );
    }

    #[test]
    fn printed_text_shows_its_control_characters() {
        assert_eq!(
            printable("C-1\u{1b}[8m\na\u{202e}b"),
            r"C-1\u{1b}[8m\u{a}a\u{202e}b"
        );
        assert_eq!(printable("Niño é 案件"), "Niño é 案件");
    }

    #[test]
    fn only_a_run_folder_is_a_run_folder() {
        assert!(safe_run_dir("runs/rv-hashinv/20261110T100000Z-ab12cd"));
        for bad in [
            "",
            "runs",
            "runs/rv-hashinv",
            "runs/rv-hashinv/x/logs",
            "runs//x",
            "runs/../x",
            "runs/rv-hashinv/..",
            "runs/rv-hashinv/.. ",
            "/runs/rv-hashinv/x",
            "other/rv-hashinv/x",
            r"runs\rv-hashinv\x",
            r"\\server\share\x",
            "C:/runs/x",
            "runs/C:/x",
            "runs/rv-hashinv/x:stream",
            "runs/rv-hashinv/NUL",
            "runs/rv-hashinv/a\nb",
        ] {
            assert!(!safe_run_dir(bad), "{bad:?}");
        }
        let case = Path::new("no-such-case");
        let rel = "runs/rv-hashinv/R1";
        assert_eq!(
            run_folder(case, rel, "rv-hashinv", "R1").unwrap(),
            case.join("runs").join("rv-hashinv").join("R1")
        );
        assert!(run_folder(case, rel, "", "").is_ok());
        assert!(run_folder(case, rel, "rv-pdfauth", "R1").is_err());
        assert!(run_folder(case, rel, "rv-hashinv", "R2").is_err());
    }

    /// A link to a folder: a symbolic link, or a junction on Windows (which needs no privilege).
    pub(crate) fn link_dir(target: &Path, link: &Path) {
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .output()
                .unwrap()
                .status
                .success()
        );
        #[cfg(not(windows))]
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    /// A link to a file; false when Windows gives no right to make one (its CI has it).
    pub(crate) fn link_file(target: &Path, link: &Path) -> bool {
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(target, link);
        #[cfg(not(windows))]
        let made = std::os::unix::fs::symlink(target, link);
        if let Err(e) = &made {
            assert!(std::env::var_os("CI").is_none(), "{e}");
            eprintln!("not checked here: no right to create symbolic links ({e})");
        }
        made.is_ok()
    }

    /// Needs the right to create symbolic links (an administrator, or developer mode): the Windows CI has it.
    #[cfg(windows)]
    #[test]
    fn a_link_to_a_share_is_a_network_path() {
        use std::os::windows::fs::symlink_file;
        let d = std::env::temp_dir().join(format!("rv-casepath-net-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("a").join("b")).unwrap();
        let link = d.join("a").join("photo.jpg");
        match symlink_file(r"\\rakvor.invalid\share\photo.jpg", &link) {
            Ok(()) => {
                assert_eq!(classify_followed(&link), PathClass::Network);
                let around = d.join("a").join("b").join("..").join("photo.jpg");
                assert_eq!(classify_followed(&around), PathClass::Network);
                assert!(without_links(&d, "a/photo.jpg").is_err());
            }
            Err(e) => {
                assert!(std::env::var_os("CI").is_none(), "{e}");
                eprintln!("not checked here: no right to create symbolic links ({e})");
            }
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_link_on_the_way_is_refused_and_a_local_one_followed() {
        let d = std::env::temp_dir().join(format!("rv-casepath-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let outside = d.join("outside");
        std::fs::create_dir_all(outside.join("R1")).unwrap();
        let runs = d.join("case").join("runs");
        std::fs::create_dir_all(&runs).unwrap();
        let link = runs.join("rv-hashinv");
        link_dir(&outside, &link);
        let e = run_folder(&d.join("case"), "runs/rv-hashinv/R1", "", "").unwrap_err();
        assert!(e.contains("is a link"), "{e}");
        assert_eq!(classify_followed(&link.join("R1")), PathClass::Local);
        assert_eq!(classify_followed(&d.join("missing/x")), PathClass::Local);
        // `..` after a link is removed as the system does it: on Windows from the text, elsewhere at the target.
        std::fs::create_dir_all(d.join("next")).unwrap();
        link_dir(&d.join("next"), &outside.join("onward"));
        let back = link.join("..").join("onward");
        assert_eq!(classify_followed(&back), PathClass::Local);
        // Listing: a missing folder is empty, a file in its place is an error.
        assert!(list(&d.join("missing")).unwrap().is_empty());
        std::fs::write(d.join("file"), "x").unwrap();
        assert!(list(&d.join("file")).is_err());
        assert!(without_links(&d, "outside/onward/x").is_err());
        assert!(without_links(&d, "outside/R1/x").is_ok());
        // The link itself, not the folder it leads to.
        std::fs::remove_dir(&link)
            .or_else(|_| std::fs::remove_file(&link))
            .unwrap();
        assert!(outside.join("R1").is_dir());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
