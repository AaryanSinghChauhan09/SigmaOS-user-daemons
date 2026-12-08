#![forbid(unsafe_code)]
//! SigmaOS-user-daemons — fleet-wide per-user daemon inventory.
//!
//! Enumerates users with running user managers (/run/user/<uid>),
//! linger flags, and per-user unit counts.

use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct UserDaemon {
    pub name: String,
    pub uid: u32,
    pub runtime_dir: String,
    pub manager_running: bool,
    pub linger: bool,
    pub unit_count: usize,
}

/// List users from /etc/passwd (uid >= 1000 or named system users
/// excluded by caller filter).
pub fn parse_passwd(text: &str) -> Vec<(String, u32)> {
    text.lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            if f.len() < 3 {
                return None;
            }
            Some((f[0].to_string(), f[2].parse().unwrap_or(0)))
        })
        .collect()
}

/// Count unit files in a user's unit dirs.
pub fn count_units(dirs: &[std::path::PathBuf]) -> usize {
    let mut names = std::collections::BTreeSet::new();
    for d in dirs {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                names.insert(e.file_name().to_string_lossy().into_owned());
            }
        }
    }
    names.len()
}

/// Build UserDaemon records for all users under `root`.
/// root/etc/passwd, root/run/user/<uid>, root/var/lib/systemd/linger.
pub fn inventory(root: &Path, min_uid: u32) -> Vec<UserDaemon> {
    let pw = std::fs::read_to_string(root.join("etc/passwd"))
        .map(|t| parse_passwd(&t))
        .unwrap_or_default();
    let mut out = Vec::new();
    for (name, uid) in pw {
        if uid < min_uid {
            continue;
        }
        let rt = root.join(format!("run/user/{uid}"));
        let running = rt.join("bus").exists();
        let linger = root.join("var/lib/systemd/linger").join(&name).exists();
        let unit_count = if running {
            count_units(&[
                rt.join(".config/systemd/user"),
                root.join("etc/systemd/user"),
                root.join("usr/lib/systemd/user"),
            ])
        } else {
            0
        };
        out.push(UserDaemon {
            name,
            uid,
            runtime_dir: format!("/run/user/{uid}"),
            manager_running: running,
            linger,
            unit_count,
        });
    }
    out.sort_by_key(|u| u.uid);
    out
}

/// Users with linger enabled but no running manager (idle linger).
pub fn idle_linger(users: &[UserDaemon]) -> Vec<&UserDaemon> {
    users
        .iter()
        .filter(|u| u.linger && !u.manager_running)
        .collect()
}

/// Summary counts.
pub fn summary(users: &[UserDaemon]) -> BTreeMap<&'static str, usize> {
    let mut m = BTreeMap::new();
    *m.entry("total").or_insert(0) += users.len();
    *m.entry("running").or_insert(0) += users.iter().filter(|u| u.manager_running).count();
    *m.entry("linger").or_insert(0) += users.iter().filter(|u| u.linger).count();
    *m.entry("idle_linger").or_insert(0) += idle_linger(users).len();
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwd_parse() {
        let t = "root:x:0:0:root:/root:/bin/bash\nalice:x:1000:1000::/home/a:/bin/bash\n";
        let v = parse_passwd(t);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1], ("alice".to_string(), 1000));
    }

    #[test]
    fn inventory_fixtures() {
        let root = std::env::temp_dir().join(format!("sigmaos-uds-{}", std::process::id()));
        std::fs::create_dir_all(root.join("etc")).unwrap();
        std::fs::create_dir_all(root.join("run/user/1000")).unwrap();
        std::fs::create_dir_all(root.join("var/lib/systemd/linger")).unwrap();
        std::fs::write(
            root.join("etc/passwd"),
            "root:x:0:0::/root:/bin/bash\nalice:x:1000:1000::/home/a:/bin/bash\n",
        )
        .unwrap();
        std::fs::write(root.join("run/user/1000/bus"), "").unwrap();
        std::fs::write(root.join("var/lib/systemd/linger/alice"), "").unwrap();
        let v = inventory(&root, 1000);
        assert_eq!(v.len(), 1);
        assert!(v[0].manager_running);
        assert!(v[0].linger);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn idle_linger_detection() {
        let users = vec![
            UserDaemon {
                name: "a".into(),
                uid: 1,
                runtime_dir: String::new(),
                manager_running: false,
                linger: true,
                unit_count: 0,
            },
            UserDaemon {
                name: "b".into(),
                uid: 2,
                runtime_dir: String::new(),
                manager_running: true,
                linger: true,
                unit_count: 0,
            },
        ];
        let idle = idle_linger(&users);
        assert_eq!(idle.len(), 1);
        assert_eq!(idle[0].name, "a");
    }
}
