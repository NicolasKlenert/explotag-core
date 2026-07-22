use std::path::Component::Prefix;
use std::path::Component::RootDir;
use std::path::Path;

pub trait PathExt {
    fn trim_root(&self) -> &Self;
    // fn split_parent(&self) -> (Option<&Self>, &str);
    // fn is_empty(&self) -> bool;
}

impl PathExt for Path {
    fn trim_root(&self) -> &Self {
        let mut comps = self.components();
        let mut path = comps.as_path();
        while matches!(comps.next(), Some(Prefix(_)) | Some(RootDir)) {
            path = comps.as_path();
        }
        path
    }

    // fn split_parent(&self) -> (Option<&Self>, &str) {
    //     let mut comps = self.components();
    //     let name = comps.next_back().map(|comp| comp.as_str()).unwrap_or("");
    //     let parent = comps.as_path();
    //     // check if there is still a parent
    //     if comps.next().is_none() {
    //         (None, name)
    //     } else {
    //         (Some(parent), name)
    //     }
    // }

    // fn is_empty(&self) -> bool {
    //     self.as_str() == ""
    // }
}

#[test]
#[cfg(unix)]
fn test_trim_root_unix() {
    // root linux
    assert_eq!(
        Path::new(r"/folder1/folder2").split_parent(),
        Some((Some(Path::new(r"/folder1")), "folder2"))
    );
    assert_eq!(
        split_path(Path::new(r"/folder1")),
        Some((None, r"/folder1"))
    );
}

#[test]
#[cfg(windows)]
fn test_trim_root_windows() {
    // windows (see https://www.fileside.app/blog/2023-03-17_windows-file-paths/)
    // drive path (prefix)
    assert_eq!(
        Path::new(r"C:\folder1\folder2").trim_root(),
        Path::new(r"folder1\folder2"),
    );
    assert_eq!(Path::new(r"C:\").trim_root(), Path::new(r""));

    // UNC path
    assert_eq!(
        Path::new(r"\\192.168.1.15\share\folder1\folder2").trim_root(),
        Path::new(r"folder1\folder2"),
    );
    assert_eq!(
        Path::new(r"\\192.168.1.15\share\").trim_root(),
        Path::new(r"")
    );
}

// #[test]
// fn test_split_path() {
//     assert_eq!(
//         Path::new(r"folder1\folder2").split_parent(),
//         (Some(Path::new(r"folder1")), "folder2")
//     );
//     assert_eq!(Path::new(r"folder1").split_parent(), (None, r"folder1"));
//     assert_eq!(Path::new(r"").split_parent(), (None, ""))

//     // TODO: define what should happen with rootdir/prefix
// }
