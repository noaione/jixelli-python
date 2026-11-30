use crate::config::Config;
use anyhow::Result;
use std::path::Path;
use std::process::Command;

fn sh(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).output().ok()?;
    o.status.success().then(|| {
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    })
}

/// version of a crate as locked in Cargo.lock
fn locked(name: &str) -> Option<String> {
    let lock = include_str!("../../Cargo.lock");
    let at = lock.find(&format!("name = \"{name}\"\nversion = \""))?;
    let mut l = lock[at..].lines().skip(1);
    let ver = l.next()?.split('"').nth(1)?;
    // git deps carry `source = "git+...#<rev>"`; keep the rev for reproducibility
    let rev = l
        .next()
        .filter(|s| s.starts_with("source"))
        .and_then(|s| s.rsplit('#').next())
        .map(|r| r.trim_end_matches('"'));
    Some(rev.map_or(ver.to_string(), |r| format!("{ver} @ {r}")))
}

pub fn write(cfg: &Config, dispatch: usize, per_encode: usize, path: &Path) -> Result<()> {
    let m = serde_json::json!({
        "run": cfg.run.id, "threads_total": cfg.run.threads, "dispatch": dispatch, "threads_per_encode": per_encode, "timing_clean": dispatch == 1, "repeats": cfg.run.repeats, "warmup": cfg.run.warmup,
        "git_sha": sh("git", &["rev-parse", "HEAD"]),
        "git_dirty": sh("git", &["status", "--porcelain"]).map(|s| !s.is_empty()),
        "cpu": sh("sysctl", &["-n", "machdep.cpu.brand_string"]),
        "os": sh("uname", &["-a"]), "rustc": sh("rustc", &["--version"]),
        "libaom_bridge": libaom_bridge::version(),
        "avifenc": sh("avifenc", &["--version"]),
        "avifdec": sh("avifdec", &["--version"]),
        "cjxl": sh("cjxl", &["--version"]), "djxl": sh("djxl", &["--version"]),
        "crates": { "jixel": locked("jixel"), "libaom-bridge": locked("libaom-bridge"), "maroontree": locked("maroontree"), "ravif": locked("ravif"), "rav1e": locked("rav1e"),
                    "ssimu2-lite": locked("ssimu2-lite"), "butteraugli": locked("butteraugli") },
        "cicp": "1/13/6 full range (BT.601 matrix) for all encoders",
    });
    std::fs::write(path, serde_json::to_string_pretty(&m)?)?;
    Ok(())
}
