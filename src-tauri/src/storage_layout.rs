//! Keep Starling-owned bytes off the Windows system drive. Legacy absolute paths
//! remain compatibility junctions, preserving receipts and existing native hooks.
#[cfg(windows)]
pub fn prepare() -> Result<(), String> {
    use std::{path::PathBuf,process::Command};
    use std::os::windows::process::CommandExt;
    let local=PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA_UNAVAILABLE")?);
    // Respect explicit off-system-drive isolation used by owner QA launchers.
    // Do not merge an isolated profile into the owner's normal account data.
    if std::env::var_os("AGBRIO_STORAGE_ROOT").is_none() && local.is_absolute()
        && !local.to_string_lossy().to_ascii_lowercase().starts_with("c:") {
        let temporary=local.join("AIWorkRouter/temp");
        std::fs::create_dir_all(&temporary).map_err(|_|"AGBRIO_TEMP_UNAVAILABLE")?;
        std::env::set_var("TEMP",&temporary);std::env::set_var("TMP",&temporary);
        if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none(){std::env::set_var("WEBVIEW2_USER_DATA_FOLDER",local.join("com.geoffrey.aiworkrouter"));}
        return Ok(());
    }
    let sid=crate::local_control::process_owner_sid(unsafe { windows::Win32::System::Threading::GetCurrentProcess() })?;
    let root=std::env::var_os("AGBRIO_STORAGE_ROOT").map(PathBuf::from)
        .unwrap_or_else(||PathBuf::from("D:/apps/AgbrioData").join(sid));
    if !root.is_absolute() || root.to_string_lossy().to_ascii_lowercase().starts_with("c:") {
        return Err("AGBRIO_STORAGE_MUST_BE_OFF_SYSTEM_DRIVE".into());
    }
    let mappings=[("AIWorkRouter","AIWorkRouter"),("com.geoffrey.aiworkrouter","WebView")];
    let ready=mappings.iter().all(|(old,new)| {
        let source=local.join(old);
        std::fs::read_link(&source).ok().zip(std::fs::canonicalize(root.join(new)).ok())
            .is_some_and(|(actual,target)| std::fs::canonicalize(actual).ok().is_some_and(|a|
                a.to_string_lossy().eq_ignore_ascii_case(&target.to_string_lossy())))
    });
    if !ready {
        // First launch creates only empty D folders and compatibility links.
        // Existing real data requires the independently run stopped-Host updater.
        let installed_script=std::env::current_exe().map_err(|_|"AGBRIO_STORAGE_PREPARE_FAILED")?.parent().ok_or("AGBRIO_STORAGE_PREPARE_FAILED")?.join("app-control/storage-layout.ps1");
        #[cfg(debug_assertions)]
        let installed_script=if installed_script.is_file(){installed_script}else{PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tools/agbrio-control/storage-layout.ps1")};
        if std::fs::read(&installed_script).map_err(|_|"AGBRIO_STORAGE_HELPER_MISSING")?.as_slice()!=include_bytes!("../../tools/agbrio-control/storage-layout.ps1"){return Err("AGBRIO_STORAGE_HELPER_CHANGED".into())}
        let standard_shell=PathBuf::from(std::env::var_os("ProgramFiles").ok_or("PROGRAMFILES_UNAVAILABLE")?).join("PowerShell/7/pwsh.exe");
        let shell=if standard_shell.is_file(){standard_shell}else{PathBuf::from("pwsh.exe")};
        let output=Command::new(shell).args(["-NoProfile","-NonInteractive","-File"]).arg(&installed_script)
            .env("AGBRIO_STORAGE_ROOT",&root).creation_flags(0x08000000).output()
            .map_err(|_|"AGBRIO_STORAGE_PREPARE_FAILED")?;
        if !output.status.success() {return Err("AGBRIO_STORAGE_MIGRATION_REQUIRED".into());}
    }
    let temporary=root.join("temp");
    std::fs::create_dir_all(&temporary).map_err(|_|"AGBRIO_TEMP_UNAVAILABLE")?;
    // Set only this process and its children; provider homes/AppData/auth stay native.
    std::env::set_var("TEMP",&temporary);
    std::env::set_var("TMP",&temporary);
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none(){
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER",root.join("WebView"));
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn prepare() -> Result<(), String> { Ok(()) }

#[cfg(all(test,windows))]
mod tests {
    #[test]
    #[ignore = "explicit isolated D-drive storage bootstrap; no provider task"]
    fn isolated_default_storage_bootstrap_preserves_provider_homes() {
        assert_eq!(std::env::var("AGBRIO_STORAGE_ACCEPTANCE").as_deref(),Ok("1"));
        let local=std::env::var_os("LOCALAPPDATA");
        let user=std::env::var_os("USERPROFILE");
        let root=std::path::PathBuf::from(std::env::var_os("AGBRIO_STORAGE_ROOT").unwrap());
        super::prepare().unwrap();super::prepare().unwrap();
        assert_eq!(std::env::var_os("LOCALAPPDATA"),local);
        assert_eq!(std::env::var_os("USERPROFILE"),user);
        assert_eq!(std::path::PathBuf::from(std::env::var_os("TEMP").unwrap()),root.join("temp"));
        assert_eq!(std::path::PathBuf::from(std::env::var_os("TMP").unwrap()),root.join("temp"));
        println!("OFF_SYSTEM_DRIVE_STORAGE_BOOTSTRAP_PASS provider_homes_unchanged=true repeat_ready=true");
    }
}

/// Physical path for native services which deliberately reject reparse ancestors.
/// The compatibility spelling remains available only to old stored references.
pub(crate) fn app_root() -> Result<std::path::PathBuf,String> {
    #[cfg(windows)]
    let legacy=std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA_UNAVAILABLE")?).join("AIWorkRouter");
    #[cfg(not(windows))]
    let legacy=std::path::PathBuf::from(router_core::platform::local_data_base()?).join("AIWorkRouter");
    #[cfg(not(windows))]
    let _=std::fs::create_dir_all(&legacy);
    let actual=std::fs::canonicalize(&legacy).unwrap_or(legacy);
    let text=actual.to_string_lossy();
    Ok(std::path::PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text)))
}
pub(crate) fn protected_roots() -> Vec<std::path::PathBuf> {
    let mut paths=Vec::new();
    if let Ok(root)=app_root(){if let Some(home)=root.parent(){paths.push(home.to_path_buf());}}
    let historical=std::path::PathBuf::from("E:/AgbrioBackups");
    if historical.is_dir(){paths.push(historical);}
    paths
}

/// Translate only the fixed old app-owned prefix, retaining stored identities.
/// Generic project paths still pass the existing strict no-link validator.
pub(crate) fn physical_owned_path(path:&std::path::Path) -> Result<std::path::PathBuf,String> {
    #[cfg(windows)]
    let legacy=std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA_UNAVAILABLE")?).join("AIWorkRouter");
    #[cfg(not(windows))]
    let legacy=std::path::PathBuf::from(router_core::platform::local_data_base()?).join("AIWorkRouter");
    match path.strip_prefix(&legacy) {Ok(suffix)=>Ok(app_root()?.join(suffix)),Err(_)=>Ok(path.to_path_buf())}
}
